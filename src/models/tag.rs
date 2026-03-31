//! 标签相关数据模型

use serde::{Deserialize, Serialize};

/// 标签类型
///
/// - `Ai`: AI 自动生成的标签
/// - `Manual`: 用户手动添加的标签
/// - `System`: 系统标签（不可删除）
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum TagType {
    /// AI 生成
    Ai,
    /// 用户手动添加
    Manual,
    /// 系统标签
    System,
}

impl std::fmt::Display for TagType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TagType::Ai => write!(f, "AI"),
            TagType::Manual => write!(f, "手动"),
            TagType::System => write!(f, "系统"),
        }
    }
}

/// 标签
#[derive(Debug, Clone, Deserialize)]
pub struct Tag {
    /// 标签 ID
    #[serde(deserialize_with = "super::common::deserialize_flexible_i64")]
    pub id: i64,
    /// 标签名称
    pub name: String,
    /// 标签类型
    #[serde(rename = "type")]
    pub tag_type: TagType,
}

/// 添加标签请求
#[derive(Debug, Serialize)]
pub struct AddTagsRequest {
    /// 笔记 ID
    pub note_id: i64,
    /// 要添加的标签名称列表
    pub tags: Vec<String>,
}

/// 删除标签请求
#[derive(Debug, Serialize)]
pub struct DeleteTagRequest {
    /// 笔记 ID
    pub note_id: i64,
    /// 要删除的标签 ID
    pub tag_id: String,
}

/// 标签操作响应
#[derive(Debug, Deserialize)]
pub struct TagsResponse {
    /// 笔记 ID
    #[serde(default, deserialize_with = "super::common::deserialize_flexible_option_i64")]
    pub note_id: Option<i64>,
    /// 当前笔记的所有标签
    #[serde(default)]
    pub tags: Vec<Tag>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tag_type_serde() {
        let json = r#""ai""#;
        let tt: TagType = serde_json::from_str(json).unwrap();
        assert_eq!(tt, TagType::Ai);

        let json = r#""manual""#;
        let tt: TagType = serde_json::from_str(json).unwrap();
        assert_eq!(tt, TagType::Manual);

        let json = r#""system""#;
        let tt: TagType = serde_json::from_str(json).unwrap();
        assert_eq!(tt, TagType::System);
    }

    #[test]
    fn test_tag_deserialization() {
        let json = r#"{"id": 1, "name": "工作", "type": "manual"}"#;
        let tag: Tag = serde_json::from_str(json).unwrap();
        assert_eq!(tag.id, 1);
        assert_eq!(tag.name, "工作");
        assert_eq!(tag.tag_type, TagType::Manual);
    }

    #[test]
    fn test_add_tags_request_serialization() {
        let req = AddTagsRequest {
            note_id: 123,
            tags: vec!["工作".into(), "重要".into()],
        };
        let json = serde_json::to_string(&req).unwrap();
        assert!(json.contains("123"));
        assert!(json.contains("工作"));
    }

    #[test]
    fn test_tags_response() {
        let json = r#"{
            "note_id": 123,
            "tags": [
                {"id": 1, "name": "AI标签", "type": "ai"},
                {"id": 2, "name": "手动标签", "type": "manual"}
            ]
        }"#;
        let resp: TagsResponse = serde_json::from_str(json).unwrap();
        assert_eq!(resp.tags.len(), 2);
        assert_eq!(resp.tags[0].tag_type, TagType::Ai);
    }

    #[test]
    fn test_tag_type_display() {
        assert_eq!(TagType::Ai.to_string(), "AI");
        assert_eq!(TagType::Manual.to_string(), "手动");
        assert_eq!(TagType::System.to_string(), "系统");
    }
}
