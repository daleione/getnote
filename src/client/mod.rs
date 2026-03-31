//! API 客户端模块
//!
//! 定义 `GetNoteApi` trait 和 `HttpApiClient` 实现。

pub mod http;
pub mod oss;

use std::path::Path;

use anyhow::Result;
use async_trait::async_trait;

use crate::models::*;

/// GetNote API 客户端 trait
///
/// 所有 API 调用通过此 trait 抽象，便于：
/// 1. 单元测试中使用 mock
/// 2. 未来扩展不同后端
#[async_trait]
pub trait GetNoteApi: Send + Sync {
    // ---- 笔记 ----

    /// 获取笔记列表（游标分页）
    async fn list_notes(&self, since_id: &str) -> Result<CursorPaginated<Note>>;

    /// 获取笔记详情
    async fn get_note_detail(&self, note_id: &str) -> Result<Note>;

    /// 创建笔记
    async fn create_note(&self, req: &CreateNoteRequest) -> Result<CreateNoteResponse>;

    /// 更新笔记（仅 plain_text）
    async fn update_note(&self, req: &UpdateNoteRequest) -> Result<()>;

    /// 删除笔记（移入回收站）
    async fn delete_note(&self, note_id: &str) -> Result<()>;

    // ---- 任务 ----

    /// 查询异步任务进度
    async fn get_task_progress(&self, task_id: &str) -> Result<TaskProgress>;

    // ---- 搜索 ----

    /// 全局语义搜索
    async fn recall(&self, query: &str, top_k: Option<u32>) -> Result<Vec<SearchResult>>;

    /// 知识库语义搜索
    async fn recall_knowledge(
        &self,
        topic_id: &str,
        query: &str,
        top_k: Option<u32>,
    ) -> Result<Vec<SearchResult>>;

    // ---- 知识库 ----

    /// 我的知识库列表
    async fn list_knowledge_bases(&self, page: u32) -> Result<PagePaginated<Topic>>;

    /// 订阅知识库列表
    async fn list_subscribed_knowledge_bases(&self, page: u32) -> Result<PagePaginated<Topic>>;

    /// 创建知识库
    async fn create_knowledge_base(&self, req: &CreateTopicRequest) -> Result<CreateTopicResponse>;

    /// 知识库笔记列表
    async fn list_knowledge_notes(
        &self,
        topic_id: &str,
        page: u32,
    ) -> Result<PagePaginated<Note>>;

    /// 批量添加笔记到知识库
    async fn add_notes_to_knowledge(&self, topic_id: &str, note_ids: &[i64]) -> Result<()>;

    /// 从知识库移除笔记
    async fn remove_notes_from_knowledge(&self, topic_id: &str, note_ids: &[i64]) -> Result<()>;

    /// 知识库博主列表
    async fn list_bloggers(&self, topic_id: &str, page: u32) -> Result<PagePaginated<Blogger>>;

    /// 博主内容列表
    async fn list_blogger_contents(
        &self,
        topic_id: &str,
        follow_id: &str,
        page: u32,
    ) -> Result<PagePaginated<BloggerContent>>;

    /// 博主内容详情
    async fn get_blogger_content_detail(
        &self,
        topic_id: &str,
        post_id: &str,
    ) -> Result<BloggerContent>;

    /// 直播列表
    async fn list_lives(&self, topic_id: &str, page: u32) -> Result<PagePaginated<LiveEvent>>;

    /// 直播详情
    async fn get_live_detail(&self, topic_id: &str, live_id: &str) -> Result<LiveEvent>;

    // ---- 标签 ----

    /// 为笔记添加标签
    async fn add_tags(&self, note_id: &str, tags: &[String]) -> Result<TagsResponse>;

    /// 删除笔记标签
    async fn delete_tag(&self, note_id: &str, tag_id: &str) -> Result<()>;

    // ---- 图片上传 ----

    /// 获取图片上传凭证
    async fn get_upload_tokens(&self, mime_type: &str, count: u32) -> Result<Vec<UploadToken>>;

    /// 上传图片到 OSS
    async fn upload_to_oss(&self, token: &UploadToken, file_path: &Path) -> Result<String>;

    // ---- OAuth ----

    /// 申请 Device Flow 授权码
    async fn request_device_code(&self, client_id: &str) -> Result<DeviceCodeResponse>;

    /// 轮询 OAuth token
    async fn poll_token(&self, client_id: &str, code: &str) -> Result<serde_json::Value>;
}
