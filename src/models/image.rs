//! 图片上传相关数据模型
//!
//! 图片上传到阿里云 OSS，需要先获取上传凭证。

use serde::Deserialize;

/// 上传凭证响应
#[derive(Debug, Deserialize)]
pub struct UploadTokenResponse {
    /// 上传凭证列表
    pub tokens: Vec<UploadToken>,
}

/// 单个 OSS 上传凭证
///
/// 使用此凭证通过 multipart/form-data 上传文件到阿里云 OSS。
#[derive(Debug, Deserialize, Clone)]
pub struct UploadToken {
    /// OSS 上传地址
    pub host: String,
    /// 对象存储 key
    pub object_key: String,
    /// Access ID
    pub accessid: String,
    /// 签名策略
    pub policy: String,
    /// 签名
    pub signature: String,
    /// 回调参数
    pub callback: String,
    /// 上传成功后的访问 URL
    pub access_url: String,
    /// OSS 内容类型
    pub oss_content_type: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_upload_token_response() {
        let json = r#"{
            "tokens": [{
                "host": "https://oss.example.com",
                "object_key": "images/abc.jpg",
                "accessid": "LTAI_xxx",
                "policy": "eyJleHBpcmF0aW9u...",
                "signature": "sig_xxx",
                "callback": "eyJjYWxsYmFja...",
                "access_url": "https://cdn.example.com/images/abc.jpg",
                "oss_content_type": "image/jpeg"
            }]
        }"#;
        let resp: UploadTokenResponse = serde_json::from_str(json).unwrap();
        assert_eq!(resp.tokens.len(), 1);
        assert_eq!(resp.tokens[0].host, "https://oss.example.com");
        assert_eq!(resp.tokens[0].access_url, "https://cdn.example.com/images/abc.jpg");
    }

    #[test]
    fn test_upload_token_clone() {
        let token = UploadToken {
            host: "https://oss.example.com".into(),
            object_key: "key".into(),
            accessid: "id".into(),
            policy: "policy".into(),
            signature: "sig".into(),
            callback: "cb".into(),
            access_url: "url".into(),
            oss_content_type: "image/jpeg".into(),
        };
        let cloned = token.clone();
        assert_eq!(cloned.host, token.host);
    }
}
