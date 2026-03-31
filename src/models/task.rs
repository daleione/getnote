//! 异步任务相关数据模型
//!
//! 链接笔记和图片笔记创建后需要轮询任务状态。

use serde::{Deserialize, Serialize};

/// 异步任务状态
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    /// 等待处理
    Pending,
    /// 处理中
    Processing,
    /// 处理成功
    Success,
    /// 处理失败
    Failed,
}

impl std::fmt::Display for TaskStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TaskStatus::Pending => write!(f, "等待中"),
            TaskStatus::Processing => write!(f, "处理中"),
            TaskStatus::Success => write!(f, "已完成"),
            TaskStatus::Failed => write!(f, "失败"),
        }
    }
}

/// 任务进度查询请求
#[derive(Debug, Serialize)]
pub struct TaskProgressRequest {
    /// 任务 ID
    pub task_id: String,
}

/// 任务进度响应
#[derive(Debug, Deserialize, Serialize)]
pub struct TaskProgress {
    /// 任务 ID
    #[serde(default)]
    pub task_id: Option<String>,
    /// 当前状态
    pub status: TaskStatus,
    /// 成功时为实际笔记 ID；进行中时为 0
    #[serde(default, deserialize_with = "super::common::deserialize_flexible_option_i64")]
    pub note_id: Option<i64>,
    /// 失败时的错误信息
    #[serde(default)]
    pub error_msg: Option<String>,
}

impl TaskProgress {
    /// 任务是否还在进行中（pending 或 processing）
    pub fn is_in_progress(&self) -> bool {
        matches!(self.status, TaskStatus::Pending | TaskStatus::Processing)
    }

    /// 获取成功后的笔记 ID（排除 0）
    pub fn completed_note_id(&self) -> Option<i64> {
        if self.status == TaskStatus::Success {
            self.note_id.filter(|id| *id != 0)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_task_status_serde() {
        let json = r#""pending""#;
        let status: TaskStatus = serde_json::from_str(json).unwrap();
        assert_eq!(status, TaskStatus::Pending);

        let json = r#""success""#;
        let status: TaskStatus = serde_json::from_str(json).unwrap();
        assert_eq!(status, TaskStatus::Success);
    }

    #[test]
    fn test_task_status_display() {
        assert_eq!(TaskStatus::Pending.to_string(), "等待中");
        assert_eq!(TaskStatus::Processing.to_string(), "处理中");
        assert_eq!(TaskStatus::Success.to_string(), "已完成");
        assert_eq!(TaskStatus::Failed.to_string(), "失败");
    }

    #[test]
    fn test_task_progress_in_progress() {
        let progress = TaskProgress {
            task_id: Some("t1".into()),
            status: TaskStatus::Processing,
            note_id: Some(0),
            error_msg: None,
        };
        assert!(progress.is_in_progress());
        assert!(progress.completed_note_id().is_none());
    }

    #[test]
    fn test_task_progress_success() {
        let progress = TaskProgress {
            task_id: Some("t1".into()),
            status: TaskStatus::Success,
            note_id: Some(123456),
            error_msg: None,
        };
        assert!(!progress.is_in_progress());
        assert_eq!(progress.completed_note_id(), Some(123456));
    }

    #[test]
    fn test_task_progress_failed() {
        let json = r#"{
            "task_id": "t1",
            "status": "failed",
            "note_id": 0,
            "error_msg": "链接无法访问"
        }"#;
        let progress: TaskProgress = serde_json::from_str(json).unwrap();
        assert_eq!(progress.status, TaskStatus::Failed);
        assert_eq!(progress.error_msg.as_deref(), Some("链接无法访问"));
    }
}
