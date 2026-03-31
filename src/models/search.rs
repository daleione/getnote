//! 搜索相关数据模型

use serde::{Deserialize, Serialize};

/// 全局语义搜索请求
#[derive(Debug, Serialize)]
pub struct RecallRequest {
    /// 搜索关键词
    pub query: String,
    /// 返回结果数量（1-10）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_k: Option<u32>,
}

/// 知识库语义搜索请求
#[derive(Debug, Serialize)]
pub struct KnowledgeRecallRequest {
    /// 知识库 ID
    pub topic_id: String,
    /// 搜索关键词
    pub query: String,
    /// 返回结果数量
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_k: Option<u32>,
}

/// 搜索结果条目
///
/// 按相关度从高到低排序返回。
#[derive(Debug, Deserialize, Serialize)]
pub struct SearchResult {
    /// 笔记 ID（仅 NOTE 类型有）
    #[serde(default, deserialize_with = "super::common::deserialize_flexible_option_i64")]
    pub note_id: Option<i64>,
    /// 结果类型（NOTE / FILE / BLOGGER / LIVE / URL / DEDAO）
    #[serde(default)]
    pub note_type: Option<String>,
    /// 标题
    #[serde(default)]
    pub title: Option<String>,
    /// 相关内容片段
    #[serde(default)]
    pub content: Option<String>,
    /// 创建时间
    #[serde(default)]
    pub created_at: Option<String>,
    /// 页码（FILE 类型专用）
    #[serde(default)]
    pub page_no: Option<u32>,
}

/// 搜索结果集
#[derive(Debug, Deserialize)]
pub struct RecallResponse {
    /// 搜索结果列表（按相关度排序）
    pub results: Vec<SearchResult>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_recall_request_serialization() {
        let req = RecallRequest {
            query: "大模型".into(),
            top_k: Some(5),
        };
        let json = serde_json::to_string(&req).unwrap();
        assert!(json.contains("大模型"));
        assert!(json.contains("5"));
    }

    #[test]
    fn test_recall_request_without_top_k() {
        let req = RecallRequest {
            query: "test".into(),
            top_k: None,
        };
        let json = serde_json::to_string(&req).unwrap();
        assert!(!json.contains("top_k"));
    }

    #[test]
    fn test_search_result_deserialization() {
        let json = r#"{
            "note_id": 123,
            "note_type": "NOTE",
            "title": "学习笔记",
            "content": "相关片段...",
            "created_at": "2024-01-01 12:00:00"
        }"#;
        let result: SearchResult = serde_json::from_str(json).unwrap();
        assert_eq!(result.note_id, Some(123));
        assert_eq!(result.note_type.as_deref(), Some("NOTE"));
    }

    #[test]
    fn test_search_result_file_type() {
        let json = r#"{
            "note_type": "FILE",
            "title": "文档.pdf",
            "content": "第3页相关内容",
            "page_no": 3
        }"#;
        let result: SearchResult = serde_json::from_str(json).unwrap();
        assert_eq!(result.page_no, Some(3));
    }

    #[test]
    fn test_recall_response() {
        let json = r#"{"results": [
            {"note_id": 1, "note_type": "NOTE", "title": "笔记1"},
            {"note_id": 2, "note_type": "NOTE", "title": "笔记2"}
        ]}"#;
        let resp: RecallResponse = serde_json::from_str(json).unwrap();
        assert_eq!(resp.results.len(), 2);
    }
}
