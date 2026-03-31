//! 知识库相关数据模型
//!
//! 包含知识库、博主、博主内容、直播事件等结构。

use serde::{Deserialize, Serialize};

/// 知识库
#[derive(Debug, Deserialize)]
pub struct Topic {
    /// 知识库 ID
    pub topic_id: String,
    /// 名称
    pub name: String,
    /// 描述
    #[serde(default)]
    pub description: Option<String>,
    /// 封面图 URL
    #[serde(default)]
    pub cover: Option<String>,
    /// 创建时间
    #[serde(default)]
    pub created_at: Option<String>,
    /// 更新时间
    #[serde(default)]
    pub updated_at: Option<String>,
    /// 统计信息
    #[serde(default)]
    pub stats: Option<TopicStats>,
}

/// 知识库统计信息
#[derive(Debug, Deserialize)]
pub struct TopicStats {
    /// 笔记数量
    #[serde(default)]
    pub note_count: u64,
    /// 文件数量
    #[serde(default)]
    pub file_count: u64,
    /// 博主数量
    #[serde(default)]
    pub blogger_count: u64,
    /// 直播数量
    #[serde(default)]
    pub live_count: u64,
}

/// 创建知识库请求
#[derive(Debug, Serialize)]
pub struct CreateTopicRequest {
    /// 名称
    pub name: String,
    /// 描述
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// 封面图 URL
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cover: Option<String>,
}

/// 创建知识库响应
#[derive(Debug, Deserialize, serde::Serialize)]
pub struct CreateTopicResponse {
    /// 知识库 ID
    pub topic_id: String,
}

/// 批量添加笔记到知识库请求
#[derive(Debug, Serialize)]
pub struct BatchAddNotesRequest {
    /// 知识库 ID
    pub topic_id: String,
    /// 笔记 ID 列表（最多 20 个）
    pub note_ids: Vec<i64>,
}

/// 从知识库移除笔记请求
#[derive(Debug, Serialize)]
pub struct RemoveNotesRequest {
    /// 知识库 ID
    pub topic_id: String,
    /// 笔记 ID 列表
    pub note_ids: Vec<i64>,
}

/// 博主订阅信息
#[derive(Debug, Deserialize)]
pub struct Blogger {
    /// 订阅 ID
    #[serde(deserialize_with = "super::common::deserialize_flexible_i64")]
    pub follow_id: i64,
    /// 博主名称
    #[serde(default)]
    pub account_name: Option<String>,
    /// 头像 URL
    #[serde(default)]
    pub account_icon: Option<String>,
    /// 平台（如 DEDAO）
    #[serde(default)]
    pub platform: Option<String>,
    /// 个人主页链接
    #[serde(default)]
    pub account_url: Option<String>,
    /// 关注时间
    #[serde(default)]
    pub follow_time: Option<String>,
}

/// 博主内容
#[derive(Debug, Deserialize)]
pub struct BloggerContent {
    /// 内容 ID
    pub post_id_alias: String,
    /// 原始标题
    #[serde(default)]
    pub post_name: Option<String>,
    /// 内容类型（video / audio / article / live）
    #[serde(default)]
    pub post_type: Option<String>,
    /// 封面图
    #[serde(default)]
    pub post_cover: Option<String>,
    /// AI 生成标题
    #[serde(default)]
    pub post_title: Option<String>,
    /// AI 摘要（Markdown 格式）
    #[serde(default)]
    pub post_summary: Option<String>,
    /// 原始链接
    #[serde(default)]
    pub post_url: Option<String>,
    /// 全文内容（仅详情接口返回）
    #[serde(default)]
    pub post_media_text: Option<String>,
    /// 创建时间
    #[serde(default)]
    pub post_create_time: Option<String>,
    /// 发布时间
    #[serde(default)]
    pub post_publish_time: Option<String>,
}

/// 直播事件
#[derive(Debug, Deserialize)]
pub struct LiveEvent {
    /// 直播 ID
    #[serde(deserialize_with = "super::common::deserialize_flexible_i64")]
    pub live_id: i64,
    /// 关联的订阅 ID
    #[serde(default, deserialize_with = "super::common::deserialize_flexible_option_i64")]
    pub follow_id: Option<i64>,
    /// 直播名称
    #[serde(default)]
    pub name: Option<String>,
    /// 封面图
    #[serde(default)]
    pub cover: Option<String>,
    /// 副标题
    #[serde(default)]
    pub sub_title: Option<String>,
    /// 直播链接
    #[serde(default)]
    pub link: Option<String>,
    /// 平台
    #[serde(default)]
    pub platform: Option<String>,
    /// 状态（如 FINISHED）
    #[serde(default)]
    pub status: Option<String>,
    /// 关注时间
    #[serde(default)]
    pub follow_time: Option<String>,
    /// AI 总结（仅详情返回）
    #[serde(default)]
    pub post_summary: Option<String>,
    /// 全文转写（仅详情返回）
    #[serde(default)]
    pub post_media_text: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_topic_deserialization() {
        let json = r#"{
            "topic_id": "abc123",
            "name": "AI 学习",
            "description": "关于 AI 的知识",
            "stats": {
                "note_count": 10,
                "file_count": 5,
                "blogger_count": 3,
                "live_count": 2
            }
        }"#;
        let topic: Topic = serde_json::from_str(json).unwrap();
        assert_eq!(topic.topic_id, "abc123");
        let stats = topic.stats.unwrap();
        assert_eq!(stats.note_count, 10);
    }

    #[test]
    fn test_create_topic_request() {
        let req = CreateTopicRequest {
            name: "测试知识库".into(),
            description: Some("描述".into()),
            cover: None,
        };
        let json = serde_json::to_string(&req).unwrap();
        assert!(json.contains("测试知识库"));
        assert!(!json.contains("cover"));
    }

    #[test]
    fn test_blogger_deserialization() {
        let json = r#"{
            "follow_id": 123456,
            "account_name": "得到大师课",
            "platform": "DEDAO"
        }"#;
        let blogger: Blogger = serde_json::from_str(json).unwrap();
        assert_eq!(blogger.follow_id, 123456);
        assert_eq!(blogger.account_name.as_deref(), Some("得到大师课"));
    }

    #[test]
    fn test_blogger_content_deserialization() {
        let json = r#"{
            "post_id_alias": "post_001",
            "post_name": "原始标题",
            "post_type": "article",
            "post_summary": "AI 摘要",
            "post_url": "https://example.com/article"
        }"#;
        let content: BloggerContent = serde_json::from_str(json).unwrap();
        assert_eq!(content.post_id_alias, "post_001");
        assert_eq!(content.post_type.as_deref(), Some("article"));
    }

    #[test]
    fn test_live_event_deserialization() {
        let json = r#"{
            "live_id": 789,
            "name": "AI 直播课",
            "status": "FINISHED",
            "platform": "DEDAO"
        }"#;
        let live: LiveEvent = serde_json::from_str(json).unwrap();
        assert_eq!(live.live_id, 789);
        assert_eq!(live.status.as_deref(), Some("FINISHED"));
    }

    #[test]
    fn test_batch_add_notes_request() {
        let req = BatchAddNotesRequest {
            topic_id: "abc".into(),
            note_ids: vec![1, 2, 3],
        };
        let json = serde_json::to_string(&req).unwrap();
        assert!(json.contains("[1,2,3]"));
    }
}
