//! OAuth 认证相关数据模型
//!
//! 实现 OAuth 2.0 Device Flow 授权。

use serde::{Deserialize, Serialize};

/// Device Flow 授权码请求
#[derive(Debug, Serialize)]
pub struct DeviceCodeRequest {
    /// 客户端 ID
    pub client_id: String,
}

/// Device Flow 授权码响应
#[derive(Debug, Deserialize)]
pub struct DeviceCodeResponse {
    /// 设备码（用于后续轮询 token）
    pub code: String,
    /// 用户访问的验证 URL
    pub verification_uri: String,
    /// 用户输入的验证码
    pub user_code: String,
    /// 授权码有效期（秒）
    pub expires_in: u64,
    /// 轮询间隔（秒）
    pub interval: u64,
}

/// Token 轮询请求
#[derive(Debug, Serialize)]
pub struct TokenPollRequest {
    /// 授权类型（固定 "urn:ietf:params:oauth:grant-type:device_code"）
    pub grant_type: String,
    /// 客户端 ID
    pub client_id: String,
    /// 设备码
    pub code: String,
}

impl TokenPollRequest {
    /// 创建 Device Flow 的 token 轮询请求
    pub fn new(client_id: &str, code: &str) -> Self {
        Self {
            grant_type: "device_code".to_string(),
            client_id: client_id.to_string(),
            code: code.to_string(),
        }
    }
}

/// OAuth Token（授权成功时返回）
#[derive(Debug, Deserialize, Serialize)]
pub struct OAuthToken {
    /// 客户端 ID
    pub client_id: String,
    /// API Key（格式: gk_live_xxx）
    pub api_key: String,
    /// Key ID
    pub key_id: String,
    /// 过期时间（Unix 时间戳）
    pub expires_at: i64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_device_code_response() {
        let json = r#"{
            "code": "dev_abc123",
            "verification_uri": "https://www.biji.com/device",
            "user_code": "ABCD-EFGH",
            "expires_in": 600,
            "interval": 5
        }"#;
        let resp: DeviceCodeResponse = serde_json::from_str(json).unwrap();
        assert_eq!(resp.code, "dev_abc123");
        assert_eq!(resp.user_code, "ABCD-EFGH");
        assert_eq!(resp.expires_in, 600);
    }

    #[test]
    fn test_token_poll_request() {
        let req = TokenPollRequest::new("cli_123", "dev_abc");
        let json = serde_json::to_string(&req).unwrap();
        assert!(json.contains(r#""grant_type":"device_code""#));
        assert!(json.contains("cli_123"));
        assert!(json.contains("dev_abc"));
    }

    #[test]
    fn test_oauth_token() {
        let json = r#"{
            "client_id": "cli_123",
            "api_key": "gk_live_abcdef",
            "key_id": "key_001",
            "expires_at": 1700000000
        }"#;
        let token: OAuthToken = serde_json::from_str(json).unwrap();
        assert_eq!(token.api_key, "gk_live_abcdef");
        assert_eq!(token.expires_at, 1700000000);
    }
}
