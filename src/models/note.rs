//! 笔记相关数据模型
//!
//! 包含笔记主体、笔记类型、网页信息、音频信息、附件等结构，
//! 以及创建/更新/删除笔记的请求和响应类型。

use serde::{Deserialize, Serialize};

use super::tag::Tag;

/// 笔记类型枚举
///
/// - `PlainText`: 纯文本笔记（同步创建）
/// - `Link`: 链接笔记（异步，自动抓取并生成摘要）
/// - `ImgText`: 图片笔记（异步，OCR + AI 分析）
/// - 其余为音频类型（只读）
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum NoteType {
    /// 纯文本笔记
    #[default]
    PlainText,
    /// 链接笔记
    Link,
    /// 图片笔记
    ImgText,
    /// 音频笔记
    Audio,
    /// 会议笔记
    Meeting,
    /// 本地音频
    LocalAudio,
    /// 速记
    InternalRecord,
    /// 课堂笔记
    ClassAudio,
    /// 录音笔记
    RecorderAudio,
    /// 闪记
    RecorderFlashAudio,
}

impl std::fmt::Display for NoteType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NoteType::PlainText => write!(f, "纯文本"),
            NoteType::Link => write!(f, "链接"),
            NoteType::ImgText => write!(f, "图片"),
            NoteType::Audio => write!(f, "音频"),
            NoteType::Meeting => write!(f, "会议"),
            NoteType::LocalAudio => write!(f, "本地音频"),
            NoteType::InternalRecord => write!(f, "速记"),
            NoteType::ClassAudio => write!(f, "课堂"),
            NoteType::RecorderAudio => write!(f, "录音"),
            NoteType::RecorderFlashAudio => write!(f, "闪记"),
        }
    }
}

/// 笔记主体结构
#[derive(Debug, Default, Deserialize)]
pub struct Note {
    /// 笔记 ID
    #[serde(default, deserialize_with = "super::common::deserialize_flexible_i64")]
    pub id: i64,
    /// 笔记 ID（API 冗余字段）
    #[serde(default, deserialize_with = "super::common::deserialize_flexible_option_i64")]
    pub note_id: Option<i64>,
    /// 标题
    #[serde(default)]
    pub title: Option<String>,
    /// 内容（Markdown 格式）
    #[serde(default)]
    pub content: Option<String>,
    /// 笔记类型
    pub note_type: NoteType,
    /// 标签列表
    #[serde(default)]
    pub tags: Vec<Tag>,
    /// 创建时间（YYYY-MM-DD HH:MM:SS）
    #[serde(default)]
    pub created_at: Option<String>,
    /// 最后编辑时间
    #[serde(default)]
    pub edit_time: Option<String>,
    /// 链接笔记的网页信息（仅详情接口返回）
    #[serde(default)]
    pub web_page: Option<WebPage>,
    /// 附件列表（仅详情接口返回）
    #[serde(default)]
    pub attachments: Vec<Attachment>,
    /// 音频信息（仅详情接口返回）
    #[serde(default)]
    pub audio: Option<AudioInfo>,
    /// 子笔记 ID 列表
    #[serde(default)]
    pub children_ids: Vec<i64>,
    /// 父笔记 ID（0 表示无父笔记）
    #[serde(default, deserialize_with = "super::common::deserialize_flexible_option_i64")]
    pub parent_id: Option<i64>,
}

/// 笔记详情包装（API 返回 `data.note` 结构）
#[derive(Debug, Deserialize)]
pub struct NoteDetailWrapper {
    /// 笔记详情
    pub note: Note,
}

/// 网页信息（链接笔记专用）
#[derive(Debug, Deserialize)]
pub struct WebPage {
    /// 原始链接 URL
    #[serde(default)]
    pub url: Option<String>,
    /// 抓取的全文内容
    #[serde(default)]
    pub content: Option<String>,
    /// AI 生成的摘要
    #[serde(default)]
    pub excerpt: Option<String>,
}

/// 音频信息
#[derive(Debug, Deserialize)]
pub struct AudioInfo {
    /// 全文转写内容
    #[serde(default)]
    pub original: Option<String>,
    /// 播放链接（有时效）
    #[serde(default)]
    pub play_url: Option<String>,
    /// 时长（秒）
    #[serde(default)]
    pub duration: Option<u64>,
}

/// 附件
#[derive(Debug, Deserialize)]
pub struct Attachment {
    /// 附件类型（audio / image / link / pdf）
    #[serde(default, rename = "type")]
    pub attachment_type: Option<String>,
    /// 缩略图 URL
    #[serde(default)]
    pub url: Option<String>,
    /// 原图 URL
    #[serde(default)]
    pub original_url: Option<String>,
}

/// 创建笔记请求
#[derive(Debug, Serialize)]
pub struct CreateNoteRequest {
    /// 标题
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// 内容
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    /// 笔记类型
    pub note_type: NoteType,
    /// 标签列表
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// 父笔记 ID（创建子笔记时使用）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<i64>,
    /// 链接 URL（link 类型）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link_url: Option<String>,
    /// 图片 URL 列表（img_text 类型）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_urls: Option<Vec<String>>,
}

/// 创建笔记响应
#[derive(Debug, Deserialize, serde::Serialize)]
pub struct CreateNoteResponse {
    /// 笔记 ID（plain_text 同步返回）
    #[serde(default)]
    pub note_id: Option<String>,
    /// 创建数量
    #[serde(default)]
    pub created_count: Option<u32>,
    /// 异步任务列表（link / img_text 类型返回）
    #[serde(default)]
    pub tasks: Vec<TaskInfo>,
    /// 提示信息
    #[serde(default)]
    pub message: Option<String>,
}

/// 异步任务简要信息（创建异步笔记时返回）
#[derive(Debug, Deserialize, serde::Serialize)]
pub struct TaskInfo {
    /// 任务 ID
    pub task_id: String,
    /// 关联的原始 URL
    #[serde(default)]
    pub url: Option<String>,
}

/// 更新笔记请求（仅支持 plain_text 类型）
#[derive(Debug, Serialize)]
pub struct UpdateNoteRequest {
    /// 笔记 ID
    pub note_id: i64,
    /// 新标题
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// 新内容
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    /// 替换标签
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<String>>,
}

/// 删除笔记请求
#[derive(Debug, Serialize)]
pub struct DeleteNoteRequest {
    /// 笔记 ID
    pub note_id: i64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_note_type_serde() {
        let json = r#""plain_text""#;
        let nt: NoteType = serde_json::from_str(json).unwrap();
        assert_eq!(nt, NoteType::PlainText);

        let json = r#""link""#;
        let nt: NoteType = serde_json::from_str(json).unwrap();
        assert_eq!(nt, NoteType::Link);

        let json = r#""img_text""#;
        let nt: NoteType = serde_json::from_str(json).unwrap();
        assert_eq!(nt, NoteType::ImgText);
    }

    #[test]
    fn test_note_type_display() {
        assert_eq!(NoteType::PlainText.to_string(), "纯文本");
        assert_eq!(NoteType::Link.to_string(), "链接");
        assert_eq!(NoteType::ImgText.to_string(), "图片");
    }

    #[test]
    fn test_deserialize_id_as_i64() {
        let json = r#"{"id": 1896830231705320746, "note_type": "plain_text"}"#;
        let note: Note = serde_json::from_str(json).unwrap();
        assert_eq!(note.id, 1896830231705320746);
    }

    #[test]
    fn test_deserialize_id_default_zero() {
        let json = r#"{"note_type": "plain_text"}"#;
        let note: Note = serde_json::from_str(json).unwrap();
        assert_eq!(note.id, 0);
    }

    #[test]
    fn test_deserialize_optional_id_zero() {
        let json = r#"{"id": 123, "note_type": "plain_text", "parent_id": 0}"#;
        let note: Note = serde_json::from_str(json).unwrap();
        assert_eq!(note.parent_id, Some(0));
    }

    #[test]
    fn test_deserialize_optional_id_with_value() {
        let json = r#"{"id": 123, "note_type": "plain_text", "parent_id": 456}"#;
        let note: Note = serde_json::from_str(json).unwrap();
        assert_eq!(note.parent_id, Some(456));
    }

    #[test]
    fn test_note_full_deserialization() {
        let json = r#"{
            "id": 100,
            "note_id": 100,
            "title": "测试笔记",
            "content": "这是内容",
            "note_type": "plain_text",
            "tags": [{"id": 1, "name": "工作", "type": "manual"}],
            "created_at": "2024-01-01 12:00:00",
            "edit_time": "2024-01-02 12:00:00",
            "children_ids": [201, 202]
        }"#;
        let note: Note = serde_json::from_str(json).unwrap();
        assert_eq!(note.title.as_deref(), Some("测试笔记"));
        assert_eq!(note.tags.len(), 1);
        assert_eq!(note.children_ids.len(), 2);
    }

    #[test]
    fn test_note_detail_with_web_page() {
        let json = r#"{
            "note": {
                "id": 100,
                "note_type": "link",
                "web_page": {
                    "url": "https://example.com",
                    "content": "全文内容",
                    "excerpt": "AI 摘要"
                }
            }
        }"#;
        let wrapper: NoteDetailWrapper = serde_json::from_str(json).unwrap();
        let wp = wrapper.note.web_page.unwrap();
        assert_eq!(wp.url.as_deref(), Some("https://example.com"));
        assert_eq!(wp.excerpt.as_deref(), Some("AI 摘要"));
    }

    #[test]
    fn test_create_note_request_serialization() {
        let req = CreateNoteRequest {
            title: Some("标题".into()),
            content: Some("内容".into()),
            note_type: NoteType::PlainText,
            tags: vec!["工作".into()],
            parent_id: None,
            link_url: None,
            image_urls: None,
        };
        let json = serde_json::to_string(&req).unwrap();
        assert!(json.contains("plain_text"));
        assert!(!json.contains("parent_id")); // None 时跳过
        assert!(!json.contains("link_url"));
    }

    #[test]
    fn test_create_note_response_with_tasks() {
        let json = r#"{
            "tasks": [{"task_id": "task_001", "url": "https://example.com"}],
            "message": "链接已提交处理"
        }"#;
        let resp: CreateNoteResponse = serde_json::from_str(json).unwrap();
        assert_eq!(resp.tasks.len(), 1);
        assert_eq!(resp.tasks[0].task_id, "task_001");
    }
}
