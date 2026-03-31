//! 阿里云 OSS 图片上传
//!
//! 通过 multipart/form-data 将图片文件上传到 OSS。

use std::path::Path;

use anyhow::Result;
use reqwest::Client;

use crate::error::GetNoteError;
use crate::models::UploadToken;

/// 支持的图片 MIME 类型
const SUPPORTED_MIME_TYPES: &[(&str, &str)] = &[
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("png", "image/png"),
    ("gif", "image/gif"),
    ("webp", "image/webp"),
];

/// 检测图片文件的 MIME 类型
///
/// 优先使用 `infer` 库检测文件头，回退到扩展名判断。
/// 仅支持 jpg、png、gif、webp 四种格式。
pub fn detect_mime_type(file_path: &Path) -> Result<String> {
    // 尝试通过文件头检测
    if let Ok(kind) = infer::get_from_path(file_path) {
        if let Some(kind) = kind {
            let mime = kind.mime_type();
            if SUPPORTED_MIME_TYPES.iter().any(|(_, m)| *m == mime) {
                return Ok(mime.to_string());
            }
        }
    }

    // 回退到扩展名
    let ext = file_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    for (supported_ext, mime) in SUPPORTED_MIME_TYPES {
        if ext == *supported_ext {
            return Ok(mime.to_string());
        }
    }

    Err(GetNoteError::UnsupportedImageFormat { format: ext }.into())
}

/// 上传图片文件到 OSS
///
/// 使用上传凭证构造 multipart/form-data 请求，直接上传到阿里云 OSS。
/// 返回图片的访问 URL。
pub async fn upload_to_oss(http: &Client, token: &UploadToken, file_path: &Path) -> Result<String> {
    let file_bytes = tokio::fs::read(file_path).await.map_err(|e| {
        GetNoteError::IoError {
            path: file_path.display().to_string(),
            source: e,
        }
    })?;

    let file_name = file_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("image")
        .to_string();

    let form = reqwest::multipart::Form::new()
        .text("key", token.object_key.clone())
        .text("OSSAccessKeyId", token.accessid.clone())
        .text("policy", token.policy.clone())
        .text("signature", token.signature.clone())
        .text("callback", token.callback.clone())
        .text("Content-Type", token.oss_content_type.clone())
        .part(
            "file",
            reqwest::multipart::Part::bytes(file_bytes)
                .file_name(file_name)
                .mime_str(&token.oss_content_type)?,
        );

    let resp = http.post(&token.host).multipart(form).send().await?;

    if resp.status().is_success() {
        Ok(token.access_url.clone())
    } else {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        Err(GetNoteError::OssUploadFailed {
            message: format!("OSS 返回 HTTP {}：{}", status, body),
        }
        .into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn test_detect_mime_type_by_extension() {
        let path = PathBuf::from("test.jpg");
        let mime = detect_mime_type(&path).unwrap();
        assert_eq!(mime, "image/jpeg");

        let path = PathBuf::from("test.png");
        let mime = detect_mime_type(&path).unwrap();
        assert_eq!(mime, "image/png");

        let path = PathBuf::from("test.gif");
        let mime = detect_mime_type(&path).unwrap();
        assert_eq!(mime, "image/gif");

        let path = PathBuf::from("test.webp");
        let mime = detect_mime_type(&path).unwrap();
        assert_eq!(mime, "image/webp");
    }

    #[test]
    fn test_detect_mime_type_unsupported() {
        let path = PathBuf::from("test.bmp");
        let result = detect_mime_type(&path);
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(err.to_string().contains("bmp"));
    }

    #[test]
    fn test_detect_mime_type_jpeg_alias() {
        let path = PathBuf::from("test.jpeg");
        let mime = detect_mime_type(&path).unwrap();
        assert_eq!(mime, "image/jpeg");
    }
}
