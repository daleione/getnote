//! 结构化错误类型定义
//!
//! 使用 thiserror 派生，每个变体都有清晰的用户可读中文描述，
//! 让用户一眼就能看出问题所在并知道如何修复。

use thiserror::Error;

/// GetNote CLI 全局错误类型
#[derive(Debug, Error)]
pub enum GetNoteError {
    // ---- 认证相关 ----
    /// API Key 未配置
    #[error("未配置 API Key，请先执行 `getnote auth login` 完成授权")]
    NotAuthenticated,

    /// API Key 已过期
    #[error("API Key 已过期（过期时间: {expires_at}），请执行 `getnote auth login` 重新授权")]
    TokenExpired {
        /// 过期时间的可读字符串
        expires_at: String,
    },

    /// 服务端鉴权失败（错误码 10001）
    #[error("鉴权失败: {message}。请检查 API Key 或执行 `getnote auth login` 重新授权")]
    Unauthorized {
        /// 服务端返回的错误信息
        message: String,
    },

    // ---- API 业务错误 ----
    /// 请求参数错误（错误码 10000）
    #[error("请求参数错误: {message}")]
    BadRequest {
        /// 服务端返回的错误信息
        message: String,
    },

    /// 资源不存在（错误码 10100）
    #[error("资源不存在: {message}。请检查 ID 是否正确")]
    NotFound {
        /// 服务端返回的错误信息
        message: String,
    },

    /// 非会员限制（错误码 10201）
    #[error(
        "需要 Get笔记会员才能使用此功能。开通会员: https://www.biji.com/checkout?product_alias=6AydVpYeKl"
    )]
    NotMember,

    /// QPS 限流（错误码 10202）
    #[error("请求频率超限（{reason}），请稍后再试")]
    QpsLimited {
        /// 限流原因：qps_global / qps_bucket
        reason: String,
    },

    /// 配额限流（错误码 42900）
    #[error("API 配额已用尽（{reason}）。{detail}")]
    QuotaExhausted {
        /// 限流原因：quota_day / quota_month
        reason: String,
        /// 配额详情
        detail: String,
    },

    /// 服务端错误（错误码 30000 / 50000）
    #[error("服务端错误（{code}）: {message}，请稍后重试")]
    ServerError {
        /// 错误码
        code: u32,
        /// 错误信息
        message: String,
    },

    // ---- 网络/IO ----
    /// HTTP 请求失败
    #[error("网络请求失败: {0}")]
    HttpError(#[from] reqwest::Error),

    /// JSON 解析失败
    #[error("响应解析失败: {0}")]
    JsonError(#[from] serde_json::Error),

    /// 文件 IO 错误
    #[error("文件操作失败 ({path}): {source}")]
    IoError {
        /// 出错的文件路径
        path: String,
        /// 底层 IO 错误
        source: std::io::Error,
    },

    // ---- 配置相关 ----
    /// 配置文件损坏
    #[error("配置文件损坏 ({path}): {detail}。可删除后重新执行 `getnote auth login`")]
    ConfigCorrupted {
        /// 配置文件路径
        path: String,
        /// 损坏详情
        detail: String,
    },

    // ---- 业务逻辑 ----
    /// 异步任务超时
    #[error("任务 {task_id} 处理超时（已等待 {elapsed_secs} 秒）。可稍后使用 `getnote note task {task_id}` 查询状态")]
    TaskTimeout {
        /// 任务 ID
        task_id: String,
        /// 已等待的秒数
        elapsed_secs: u64,
    },

    /// 异步任务处理失败
    #[error("任务 {task_id} 处理失败: {error_msg}")]
    TaskFailed {
        /// 任务 ID
        task_id: String,
        /// 失败原因
        error_msg: String,
    },

    /// 不支持的图片格式
    #[error("不支持的图片格式 '{format}'，支持: jpg, png, gif, webp")]
    UnsupportedImageFormat {
        /// 检测到的格式
        format: String,
    },

    /// OSS 图片上传失败
    #[error("图片上传失败: {message}")]
    OssUploadFailed {
        /// 失败原因
        message: String,
    },

    /// OAuth 授权被用户拒绝
    #[error("用户拒绝了授权请求")]
    OAuthRejected,

    /// OAuth 授权码过期
    #[error("授权码已过期，请重新执行 `getnote auth login`")]
    OAuthExpired,

    /// 笔记类型不支持该操作
    #[error("'{note_type}' 类型笔记不支持{operation}操作")]
    UnsupportedNoteOperation {
        /// 笔记类型
        note_type: String,
        /// 操作名称
        operation: String,
    },
}

impl GetNoteError {
    /// 将 API 错误码映射为具体的 `GetNoteError` 变体
    pub fn from_api_error(code: u32, message: String, reason: Option<String>) -> Self {
        let reason_str = reason.unwrap_or_default();
        match code {
            10000 => GetNoteError::BadRequest { message },
            10001 => GetNoteError::Unauthorized { message },
            10100 => GetNoteError::NotFound { message },
            10201 => GetNoteError::NotMember,
            10202 => GetNoteError::QpsLimited {
                reason: if reason_str.is_empty() {
                    "qps".to_string()
                } else {
                    reason_str
                },
            },
            42900 => GetNoteError::QuotaExhausted {
                reason: reason_str.clone(),
                detail: match reason_str.as_str() {
                    "quota_day" => "今日配额已用完，明天会重置".to_string(),
                    "quota_month" => "本月配额已用完，下月会重置".to_string(),
                    _ => "请查看配额详情".to_string(),
                },
            },
            30000 | 50000 => GetNoteError::ServerError { code, message },
            _ => GetNoteError::ServerError { code, message },
        }
    }

    /// 返回建议的 CLI 退出码
    pub fn exit_code(&self) -> i32 {
        match self {
            // 通用错误
            GetNoteError::HttpError(_)
            | GetNoteError::JsonError(_)
            | GetNoteError::IoError { .. } => 1,
            // 用户输入错误
            GetNoteError::BadRequest { .. }
            | GetNoteError::UnsupportedNoteOperation { .. }
            | GetNoteError::UnsupportedImageFormat { .. } => 2,
            // 资源不存在
            GetNoteError::NotFound { .. } => 3,
            // 认证问题
            GetNoteError::NotAuthenticated
            | GetNoteError::TokenExpired { .. }
            | GetNoteError::Unauthorized { .. }
            | GetNoteError::OAuthRejected
            | GetNoteError::OAuthExpired => 4,
            // 服务限制
            GetNoteError::NotMember
            | GetNoteError::QpsLimited { .. }
            | GetNoteError::QuotaExhausted { .. } => 5,
            // 任务错误
            GetNoteError::TaskTimeout { .. } | GetNoteError::TaskFailed { .. } => 6,
            // 配置错误
            GetNoteError::ConfigCorrupted { .. } => 7,
            // OSS 上传
            GetNoteError::OssUploadFailed { .. } => 8,
            // 服务端错误
            GetNoteError::ServerError { .. } => 10,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_from_api_error_bad_request() {
        let err = GetNoteError::from_api_error(10000, "invalid param".into(), None);
        assert!(matches!(err, GetNoteError::BadRequest { .. }));
        assert_eq!(err.exit_code(), 2);
    }

    #[test]
    fn test_from_api_error_unauthorized() {
        let err = GetNoteError::from_api_error(10001, "unauthorized".into(), None);
        assert!(matches!(err, GetNoteError::Unauthorized { .. }));
        assert_eq!(err.exit_code(), 4);
    }

    #[test]
    fn test_from_api_error_not_found() {
        let err = GetNoteError::from_api_error(10100, "note not found".into(), None);
        assert!(matches!(err, GetNoteError::NotFound { .. }));
        assert_eq!(err.exit_code(), 3);
    }

    #[test]
    fn test_from_api_error_not_member() {
        let err = GetNoteError::from_api_error(10201, "not member".into(), Some("not_member".into()));
        assert!(matches!(err, GetNoteError::NotMember));
        assert_eq!(err.exit_code(), 5);
    }

    #[test]
    fn test_from_api_error_qps_limited() {
        let err =
            GetNoteError::from_api_error(10202, "rate limited".into(), Some("qps_global".into()));
        assert!(matches!(err, GetNoteError::QpsLimited { .. }));
        assert_eq!(err.exit_code(), 5);
    }

    #[test]
    fn test_from_api_error_quota_day() {
        let err = GetNoteError::from_api_error(
            42900,
            "quota exhausted".into(),
            Some("quota_day".into()),
        );
        match &err {
            GetNoteError::QuotaExhausted { reason, detail } => {
                assert_eq!(reason, "quota_day");
                assert!(detail.contains("今日"));
            }
            _ => panic!("期望 QuotaExhausted"),
        }
    }

    #[test]
    fn test_from_api_error_quota_month() {
        let err = GetNoteError::from_api_error(
            42900,
            "quota exhausted".into(),
            Some("quota_month".into()),
        );
        match &err {
            GetNoteError::QuotaExhausted { reason, detail } => {
                assert_eq!(reason, "quota_month");
                assert!(detail.contains("本月"));
            }
            _ => panic!("期望 QuotaExhausted"),
        }
    }

    #[test]
    fn test_from_api_error_server_error() {
        let err = GetNoteError::from_api_error(50000, "internal error".into(), None);
        assert!(matches!(err, GetNoteError::ServerError { code: 50000, .. }));
        assert_eq!(err.exit_code(), 10);
    }

    #[test]
    fn test_from_api_error_unknown_code() {
        let err = GetNoteError::from_api_error(99999, "unknown".into(), None);
        assert!(matches!(err, GetNoteError::ServerError { code: 99999, .. }));
    }

    #[test]
    fn test_error_display_messages() {
        let err = GetNoteError::NotAuthenticated;
        let msg = err.to_string();
        assert!(msg.contains("getnote auth login"));

        let err = GetNoteError::NotMember;
        let msg = err.to_string();
        assert!(msg.contains("biji.com"));

        let err = GetNoteError::UnsupportedImageFormat {
            format: "bmp".into(),
        };
        let msg = err.to_string();
        assert!(msg.contains("bmp"));
        assert!(msg.contains("jpg"));
    }

    #[test]
    fn test_exit_codes_are_distinct_per_category() {
        assert_eq!(GetNoteError::NotAuthenticated.exit_code(), 4);
        assert_eq!(
            GetNoteError::BadRequest {
                message: "".into()
            }
            .exit_code(),
            2
        );
        assert_eq!(
            GetNoteError::NotFound {
                message: "".into()
            }
            .exit_code(),
            3
        );
        assert_eq!(GetNoteError::NotMember.exit_code(), 5);
        assert_eq!(
            GetNoteError::TaskTimeout {
                task_id: "".into(),
                elapsed_secs: 0
            }
            .exit_code(),
            6
        );
        assert_eq!(
            GetNoteError::ServerError {
                code: 50000,
                message: "".into()
            }
            .exit_code(),
            10
        );
    }
}
