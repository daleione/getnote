//! HTTP API 客户端实现
//!
//! 封装 reqwest，自动处理认证头、响应解析、API 错误码映射。

use std::path::Path;

use anyhow::{bail, Result};
use async_trait::async_trait;
use reqwest::Client;
use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::config::Config;
use crate::error::GetNoteError;
use crate::models::*;

use super::GetNoteApi;

/// API 基础 URL
const BASE_URL: &str = "https://openapi.biji.com";


/// HTTP API 客户端
pub struct HttpApiClient {
    /// reqwest HTTP 客户端
    http: Client,
    /// API 基础 URL
    base_url: String,
    /// API Key
    api_key: String,
    /// Client ID
    client_id: String,
}

impl HttpApiClient {
    /// 从配置创建已认证的客户端
    pub fn new(config: &Config) -> Result<Self> {
        let api_key = config.require_api_key()?.to_string();
        let client_id = config.require_client_id()?.to_string();

        Ok(Self {
            http: Client::new(),
            base_url: BASE_URL.to_string(),
            api_key,
            client_id,
        })
    }

    /// 创建未认证的客户端（仅用于 OAuth 授权阶段）
    pub fn unauthenticated() -> Self {
        Self {
            http: Client::new(),
            base_url: BASE_URL.to_string(),
            api_key: String::new(),
            client_id: String::new(),
        }
    }

    /// 发送 GET 请求并解析 ApiResponse
    async fn get<T: DeserializeOwned>(&self, path: &str, query: &[(&str, &str)]) -> Result<T> {
        let url = format!("{}{}", self.base_url, path);
        let mut req = self.http.get(&url);
        req = self.add_auth_headers(req);
        req = req.query(query);

        let response = req.send().await?;
        self.parse_response(response).await
    }

    /// 发送 POST 请求并解析 ApiResponse
    async fn post<T: DeserializeOwned, B: Serialize>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T> {
        let url = format!("{}{}", self.base_url, path);
        let mut req = self.http.post(&url);
        req = self.add_auth_headers(req);
        req = req.json(body);

        let response = req.send().await?;
        self.parse_response(response).await
    }

    /// 发送 POST 请求（忽略返回数据）
    async fn post_empty<B: Serialize>(&self, path: &str, body: &B) -> Result<()> {
        let _: serde_json::Value = self.post(path, body).await?;
        Ok(())
    }

    /// 添加认证头
    fn add_auth_headers(&self, req: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        let mut req = req;
        if !self.api_key.is_empty() {
            req = req.header("Authorization", &self.api_key);
        }
        if !self.client_id.is_empty() {
            req = req.header("X-Client-ID", &self.client_id);
        }
        req
    }

    /// 解析 API 统一响应
    ///
    /// 先将 JSON 解析为 `serde_json::Value`，将所有大整数（超过 JS 安全范围 2^53）
    /// 转为字符串，避免 int64 ID 反序列化为 String 时类型不匹配。
    async fn parse_response<T: DeserializeOwned>(
        &self,
        response: reqwest::Response,
    ) -> Result<T> {
        let status = response.status();
        let text = response.text().await?;

        let api_resp: ApiResponse<T> = serde_json::from_str(&text).map_err(|e| {
            if !status.is_success() {
                GetNoteError::ServerError {
                    code: status.as_u16() as u32,
                    message: format!("HTTP {} - {}", status, text),
                }
            } else {
                GetNoteError::JsonError(e)
            }
        })?;

        if api_resp.success {
            api_resp
                .data
                .ok_or_else(|| anyhow::anyhow!("API 返回成功但无数据"))
        } else if let Some(err) = api_resp.error {
            bail!(GetNoteError::from_api_error(
                err.code,
                err.message,
                err.reason,
            ))
        } else {
            bail!("API 返回失败但无错误信息")
        }
    }
}

#[async_trait]
impl GetNoteApi for HttpApiClient {
    async fn list_notes(&self, since_id: &str) -> Result<CursorPaginated<Note>> {
        self.get(
            "/open/api/v1/resource/note/list",
            &[("since_id", since_id)],
        )
        .await
    }

    async fn get_note_detail(&self, note_id: &str) -> Result<Note> {
        let wrapper: NoteDetailWrapper = self
            .get("/open/api/v1/resource/note/detail", &[("id", note_id)])
            .await?;
        Ok(wrapper.note)
    }

    async fn create_note(&self, req: &CreateNoteRequest) -> Result<CreateNoteResponse> {
        self.post("/open/api/v1/resource/note/save", req).await
    }

    async fn update_note(&self, req: &UpdateNoteRequest) -> Result<()> {
        self.post_empty("/open/api/v1/resource/note/update", req)
            .await
    }

    async fn delete_note(&self, note_id: &str) -> Result<()> {
        let id: i64 = note_id.parse().map_err(|_| GetNoteError::BadRequest {
            message: format!("无效的笔记 ID: {}", note_id),
        })?;
        self.post_empty(
            "/open/api/v1/resource/note/delete",
            &DeleteNoteRequest { note_id: id },
        )
        .await
    }

    async fn get_task_progress(&self, task_id: &str) -> Result<TaskProgress> {
        self.post(
            "/open/api/v1/resource/note/task/progress",
            &TaskProgressRequest {
                task_id: task_id.to_string(),
            },
        )
        .await
    }

    async fn recall(&self, query: &str, top_k: Option<u32>) -> Result<Vec<SearchResult>> {
        let resp: RecallResponse = self
            .post(
                "/open/api/v1/resource/recall",
                &RecallRequest {
                    query: query.to_string(),
                    top_k,
                },
            )
            .await?;
        Ok(resp.results)
    }

    async fn recall_knowledge(
        &self,
        topic_id: &str,
        query: &str,
        top_k: Option<u32>,
    ) -> Result<Vec<SearchResult>> {
        let resp: RecallResponse = self
            .post(
                "/open/api/v1/resource/recall/knowledge",
                &KnowledgeRecallRequest {
                    topic_id: topic_id.to_string(),
                    query: query.to_string(),
                    top_k,
                },
            )
            .await?;
        Ok(resp.results)
    }

    async fn list_knowledge_bases(&self, page: u32) -> Result<PagePaginated<Topic>> {
        self.get(
            "/open/api/v1/resource/knowledge/list",
            &[("page", &page.to_string())],
        )
        .await
    }

    async fn list_subscribed_knowledge_bases(&self, page: u32) -> Result<PagePaginated<Topic>> {
        self.get(
            "/open/api/v1/resource/knowledge/subscribe/list",
            &[("page", &page.to_string())],
        )
        .await
    }

    async fn create_knowledge_base(&self, req: &CreateTopicRequest) -> Result<CreateTopicResponse> {
        self.post("/open/api/v1/resource/knowledge/create", req)
            .await
    }

    async fn list_knowledge_notes(
        &self,
        topic_id: &str,
        page: u32,
    ) -> Result<PagePaginated<Note>> {
        self.get(
            "/open/api/v1/resource/knowledge/notes",
            &[("topic_id", topic_id), ("page", &page.to_string())],
        )
        .await
    }

    async fn add_notes_to_knowledge(&self, topic_id: &str, note_ids: &[i64]) -> Result<()> {
        self.post_empty(
            "/open/api/v1/resource/knowledge/note/batch-add",
            &BatchAddNotesRequest {
                topic_id: topic_id.to_string(),
                note_ids: note_ids.to_vec(),
            },
        )
        .await
    }

    async fn remove_notes_from_knowledge(&self, topic_id: &str, note_ids: &[i64]) -> Result<()> {
        self.post_empty(
            "/open/api/v1/resource/knowledge/note/remove",
            &RemoveNotesRequest {
                topic_id: topic_id.to_string(),
                note_ids: note_ids.to_vec(),
            },
        )
        .await
    }

    async fn list_bloggers(&self, topic_id: &str, page: u32) -> Result<PagePaginated<Blogger>> {
        self.get(
            "/open/api/v1/resource/knowledge/bloggers",
            &[("topic_id", topic_id), ("page", &page.to_string())],
        )
        .await
    }

    async fn list_blogger_contents(
        &self,
        topic_id: &str,
        follow_id: &str,
        page: u32,
    ) -> Result<PagePaginated<BloggerContent>> {
        self.get(
            "/open/api/v1/resource/knowledge/blogger/contents",
            &[
                ("topic_id", topic_id),
                ("follow_id", follow_id),
                ("page", &page.to_string()),
            ],
        )
        .await
    }

    async fn get_blogger_content_detail(
        &self,
        topic_id: &str,
        post_id: &str,
    ) -> Result<BloggerContent> {
        self.get(
            "/open/api/v1/resource/knowledge/blogger/content/detail",
            &[("topic_id", topic_id), ("post_id", post_id)],
        )
        .await
    }

    async fn list_lives(&self, topic_id: &str, page: u32) -> Result<PagePaginated<LiveEvent>> {
        self.get(
            "/open/api/v1/resource/knowledge/lives",
            &[("topic_id", topic_id), ("page", &page.to_string())],
        )
        .await
    }

    async fn get_live_detail(&self, topic_id: &str, live_id: &str) -> Result<LiveEvent> {
        self.get(
            "/open/api/v1/resource/knowledge/live/detail",
            &[("topic_id", topic_id), ("live_id", live_id)],
        )
        .await
    }

    async fn add_tags(&self, note_id: &str, tags: &[String]) -> Result<TagsResponse> {
        let id: i64 = note_id.parse().map_err(|_| GetNoteError::BadRequest {
            message: format!("无效的笔记 ID: {}", note_id),
        })?;
        self.post(
            "/open/api/v1/resource/note/tags/add",
            &AddTagsRequest {
                note_id: id,
                tags: tags.to_vec(),
            },
        )
        .await
    }

    async fn delete_tag(&self, note_id: &str, tag_id: &str) -> Result<()> {
        let id: i64 = note_id.parse().map_err(|_| GetNoteError::BadRequest {
            message: format!("无效的笔记 ID: {}", note_id),
        })?;
        self.post_empty(
            "/open/api/v1/resource/note/tags/delete",
            &DeleteTagRequest {
                note_id: id,
                tag_id: tag_id.to_string(),
            },
        )
        .await
    }

    async fn get_upload_tokens(&self, mime_type: &str, count: u32) -> Result<Vec<UploadToken>> {
        let resp: UploadTokenResponse = self
            .get(
                "/open/api/v1/resource/image/upload_token",
                &[
                    ("mime_type", mime_type),
                    ("count", &count.to_string()),
                ],
            )
            .await?;
        Ok(resp.tokens)
    }

    async fn upload_to_oss(&self, token: &UploadToken, file_path: &Path) -> Result<String> {
        crate::client::oss::upload_to_oss(&self.http, token, file_path).await
    }

    async fn request_device_code(&self, client_id: &str) -> Result<DeviceCodeResponse> {
        let url = format!("{}/open/api/v1/oauth/device/code", self.base_url);
        let resp = self
            .http
            .post(&url)
            .json(&DeviceCodeRequest {
                client_id: client_id.to_string(),
            })
            .send()
            .await?;
        let text = resp.text().await?;
        let api_resp: ApiResponse<DeviceCodeResponse> = serde_json::from_str(&text)?;
        if api_resp.success {
            api_resp
                .data
                .ok_or_else(|| anyhow::anyhow!("OAuth 返回成功但无数据"))
        } else if let Some(err) = api_resp.error {
            bail!(GetNoteError::from_api_error(err.code, err.message, err.reason))
        } else {
            bail!("OAuth 返回失败但无错误信息")
        }
    }

    async fn poll_token(&self, client_id: &str, code: &str) -> Result<serde_json::Value> {
        let url = format!("{}/open/api/v1/oauth/token", self.base_url);
        let req = TokenPollRequest::new(client_id, code);
        let resp = self.http.post(&url).json(&req).send().await?;
        let value: serde_json::Value = resp.json().await?;
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_unauthenticated_client() {
        let client = HttpApiClient::unauthenticated();
        assert!(client.api_key.is_empty());
        assert!(client.client_id.is_empty());
    }

    #[test]
    fn test_new_client_from_config() {
        let config = Config {
            api_key: Some("gk_live_test".into()),
            client_id: Some("cli_test".into()),
            ..Default::default()
        };
        let client = HttpApiClient::new(&config).unwrap();
        assert_eq!(client.api_key, "gk_live_test");
        assert_eq!(client.client_id, "cli_test");
    }

    #[test]
    fn test_new_client_missing_key() {
        let config = Config::default();
        let result = HttpApiClient::new(&config);
        assert!(result.is_err());
    }
}
