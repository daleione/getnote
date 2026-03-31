//! 通用 API 响应结构
//!
//! 包含 API 统一响应包装、错误体、限流信息、分页结构。

use serde::{Deserialize, Deserializer};

/// 反序列化 i64：同时接受 JSON 数字和字符串形式的数字
///
/// API 返回的 ID 字段有时是数字 `1234`，有时是字符串 `"1234"`，
/// 此函数统一处理两种情况。
pub fn deserialize_flexible_i64<'de, D>(deserializer: D) -> Result<i64, D::Error>
where
    D: Deserializer<'de>,
{
    let v: serde_json::Value = Deserialize::deserialize(deserializer)?;
    match &v {
        serde_json::Value::Number(n) => n
            .as_i64()
            .ok_or_else(|| serde::de::Error::custom("数字超出 i64 范围")),
        serde_json::Value::String(s) => s
            .parse::<i64>()
            .map_err(|_| serde::de::Error::custom(format!("无法将 '{}' 解析为 i64", s))),
        _ => Err(serde::de::Error::custom("期望数字或数字字符串")),
    }
}

/// 反序列化 Option<i64>：同时接受数字和字符串，null 和缺失为 None
pub fn deserialize_flexible_option_i64<'de, D>(deserializer: D) -> Result<Option<i64>, D::Error>
where
    D: Deserializer<'de>,
{
    let v: Option<serde_json::Value> = Deserialize::deserialize(deserializer)?;
    match v {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(serde_json::Value::Number(n)) => Ok(Some(
            n.as_i64()
                .ok_or_else(|| serde::de::Error::custom("数字超出 i64 范围"))?,
        )),
        Some(serde_json::Value::String(s)) if s.is_empty() => Ok(None),
        Some(serde_json::Value::String(s)) => Ok(Some(
            s.parse::<i64>()
                .map_err(|_| serde::de::Error::custom(format!("无法将 '{}' 解析为 i64", s)))?,
        )),
        _ => Err(serde::de::Error::custom("期望数字或数字字符串")),
    }
}

/// API 统一响应包装
///
/// 所有 API 接口返回此结构，通过 `success` 判断成功/失败，
/// 失败时 `error` 字段包含错误码和描述。
#[derive(Debug, Deserialize)]
#[serde(bound(deserialize = "T: serde::de::DeserializeOwned"))]
pub struct ApiResponse<T> {
    /// 是否成功
    pub success: bool,
    /// 成功时的数据
    #[serde(default)]
    pub data: Option<T>,
    /// 失败时的错误信息
    #[serde(default)]
    pub error: Option<ApiErrorBody>,
    /// 请求追踪 ID
    #[serde(default)]
    pub request_id: Option<String>,
}

/// API 错误体
#[derive(Debug, Deserialize)]
pub struct ApiErrorBody {
    /// 错误码（10000/10001/10100/10201/10202/30000/42900/50000）
    pub code: u32,
    /// 错误描述
    pub message: String,
    /// 限流原因（not_member/qps_global/qps_bucket/quota_day/quota_month）
    #[serde(default)]
    pub reason: Option<String>,
    /// 限流时返回的配额详情
    #[serde(default)]
    pub rate_limit: Option<RateLimitInfo>,
}

/// 限流信息（读/写/写笔记三类配额）
#[derive(Debug, Deserialize)]
pub struct RateLimitInfo {
    /// 读取配额
    #[serde(default)]
    pub read: Option<QuotaPair>,
    /// 写入配额
    #[serde(default)]
    pub write: Option<QuotaPair>,
    /// 写笔记配额
    #[serde(default)]
    pub write_note: Option<QuotaPair>,
}

/// 日/月配额对
#[derive(Debug, Deserialize)]
pub struct QuotaPair {
    /// 日配额
    pub daily: QuotaDetail,
    /// 月配额
    pub monthly: QuotaDetail,
}

/// 配额详情
#[derive(Debug, Deserialize)]
pub struct QuotaDetail {
    /// 最大限额
    pub limit: u64,
    /// 已使用
    pub used: u64,
    /// 剩余
    pub remaining: u64,
    /// 重置时间（Unix 时间戳）
    pub reset_at: i64,
}

/// 游标分页结果（笔记列表使用）
///
/// 通过 `since_id` 游标翻页，首次传 "0"，后续传 `next_cursor`。
#[derive(Debug, Deserialize)]
pub struct CursorPaginated<T> {
    /// 笔记列表
    #[serde(default)]
    pub notes: Vec<T>,
    /// 是否还有更多数据
    pub has_more: bool,
    /// 下一页游标
    #[serde(default, deserialize_with = "deserialize_flexible_option_i64")]
    pub next_cursor: Option<i64>,
    /// 总数
    #[serde(default)]
    pub total: Option<u64>,
}

/// 页码分页结果（知识库、博主等使用）
///
/// 通过 `page` 参数翻页，从 1 开始。
#[derive(Debug, Deserialize)]
pub struct PagePaginated<T> {
    /// 数据列表（适配不同 API 的字段名）
    #[serde(
        alias = "topics",
        alias = "bloggers",
        alias = "contents",
        alias = "lives",
        alias = "notes"
    )]
    pub items: Vec<T>,
    /// 是否还有更多数据
    pub has_more: bool,
    /// 总数
    #[serde(default)]
    pub total: Option<u64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_api_response_success() {
        let json = r#"{"success": true, "data": {"notes": [], "has_more": false}, "request_id": "abc"}"#;
        let resp: ApiResponse<CursorPaginated<serde_json::Value>> =
            serde_json::from_str(json).unwrap();
        assert!(resp.success);
        assert!(resp.data.is_some());
        assert!(resp.error.is_none());
    }

    #[test]
    fn test_api_response_error() {
        let json = r#"{
            "success": false,
            "error": {"code": 10001, "message": "unauthorized", "reason": "not_member"},
            "request_id": "xyz"
        }"#;
        let resp: ApiResponse<serde_json::Value> = serde_json::from_str(json).unwrap();
        assert!(!resp.success);
        let err = resp.error.unwrap();
        assert_eq!(err.code, 10001);
        assert_eq!(err.reason.as_deref(), Some("not_member"));
    }

    #[test]
    fn test_api_response_with_rate_limit() {
        let json = r#"{
            "success": false,
            "error": {
                "code": 42900,
                "message": "quota exhausted",
                "reason": "quota_day",
                "rate_limit": {
                    "read": {
                        "daily": {"limit": 1000, "used": 1000, "remaining": 0, "reset_at": 1700000000},
                        "monthly": {"limit": 30000, "used": 5000, "remaining": 25000, "reset_at": 1700000000}
                    }
                }
            }
        }"#;
        let resp: ApiResponse<serde_json::Value> = serde_json::from_str(json).unwrap();
        let err = resp.error.unwrap();
        let rl = err.rate_limit.unwrap();
        let read = rl.read.unwrap();
        assert_eq!(read.daily.remaining, 0);
        assert_eq!(read.monthly.remaining, 25000);
    }

    #[test]
    fn test_cursor_paginated() {
        let json = r#"{"notes": [1, 2, 3], "has_more": true, "next_cursor": 100, "total": 50}"#;
        let page: CursorPaginated<i32> = serde_json::from_str(json).unwrap();
        assert_eq!(page.notes.len(), 3);
        assert!(page.has_more);
        assert_eq!(page.next_cursor, Some(100));
        assert_eq!(page.total, Some(50));
    }

    #[test]
    fn test_page_paginated_with_alias() {
        // 测试 topics 别名
        let json = r#"{"topics": [{"id": 1}], "has_more": false}"#;
        let page: PagePaginated<serde_json::Value> = serde_json::from_str(json).unwrap();
        assert_eq!(page.items.len(), 1);
        assert!(!page.has_more);
    }
}
