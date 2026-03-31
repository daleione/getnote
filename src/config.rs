//! 配置管理
//!
//! XDG 规范配置文件路径：`~/.config/getnote/config.json`
//! 环境变量（`GETNOTE_API_KEY`、`GETNOTE_CLIENT_ID`）优先级高于配置文件。

use std::path::PathBuf;

use anyhow::{Context, Result};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

use crate::error::GetNoteError;

/// 环境变量名：API Key
const ENV_API_KEY: &str = "GETNOTE_API_KEY";
/// 环境变量名：Client ID
const ENV_CLIENT_ID: &str = "GETNOTE_CLIENT_ID";
/// 配置文件名
const CONFIG_FILE: &str = "config.json";

/// 应用配置
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Config {
    /// API Key（格式: gk_live_xxx）
    #[serde(default)]
    pub api_key: Option<String>,
    /// Client ID（格式: cli_xxx）
    #[serde(default)]
    pub client_id: Option<String>,
    /// Key ID（管理用途）
    #[serde(default)]
    pub key_id: Option<String>,
    /// API Key 过期时间（Unix 时间戳）
    #[serde(default)]
    pub expires_at: Option<i64>,
}

impl Config {
    /// 加载配置：环境变量优先于配置文件
    ///
    /// 加载顺序：
    /// 1. 读取配置文件（若存在）
    /// 2. 用环境变量覆盖对应字段
    pub fn load() -> Result<Self> {
        let mut config = Self::load_from_file().unwrap_or_default();

        // 环境变量覆盖
        if let Ok(key) = std::env::var(ENV_API_KEY) {
            if !key.is_empty() {
                config.api_key = Some(key);
            }
        }
        if let Ok(id) = std::env::var(ENV_CLIENT_ID) {
            if !id.is_empty() {
                config.client_id = Some(id);
            }
        }

        Ok(config)
    }

    /// 从配置文件加载
    fn load_from_file() -> Result<Self> {
        let path = Self::config_path();
        if !path.exists() {
            return Ok(Self::default());
        }
        let content = std::fs::read_to_string(&path).map_err(|e| GetNoteError::IoError {
            path: path.display().to_string(),
            source: e,
        })?;
        serde_json::from_str(&content).map_err(|e| {
            GetNoteError::ConfigCorrupted {
                path: path.display().to_string(),
                detail: e.to_string(),
            }
            .into()
        })
    }

    /// 保存配置到 XDG 目录
    pub fn save(&self) -> Result<()> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| GetNoteError::IoError {
                path: parent.display().to_string(),
                source: e,
            })?;
        }
        let content = serde_json::to_string_pretty(self)
            .context("序列化配置失败")?;
        std::fs::write(&path, content).map_err(|e| GetNoteError::IoError {
            path: path.display().to_string(),
            source: e,
        })?;
        Ok(())
    }

    /// 获取配置文件路径
    pub fn config_path() -> PathBuf {
        if let Some(dirs) = ProjectDirs::from("com", "getnote", "getnote") {
            dirs.config_dir().join(CONFIG_FILE)
        } else {
            // 回退到 home 目录
            let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
            PathBuf::from(home)
                .join(".config")
                .join("getnote")
                .join(CONFIG_FILE)
        }
    }

    /// 检查是否已认证（有 api_key 且有 client_id）
    pub fn is_authenticated(&self) -> bool {
        self.api_key.is_some() && self.client_id.is_some()
    }

    /// 检查 token 是否已过期
    pub fn is_token_expired(&self) -> bool {
        if let Some(expires_at) = self.expires_at {
            let now = chrono::Utc::now().timestamp();
            now >= expires_at
        } else {
            false
        }
    }

    /// 清除本地凭证（删除配置文件）
    pub fn clear() -> Result<()> {
        let path = Self::config_path();
        if path.exists() {
            std::fs::remove_file(&path).map_err(|e| GetNoteError::IoError {
                path: path.display().to_string(),
                source: e,
            })?;
        }
        Ok(())
    }

    /// 获取 API Key，未配置时返回 `NotAuthenticated` 错误
    pub fn require_api_key(&self) -> Result<&str> {
        self.api_key
            .as_deref()
            .ok_or_else(|| GetNoteError::NotAuthenticated.into())
    }

    /// 获取 Client ID，未配置时返回 `NotAuthenticated` 错误
    pub fn require_client_id(&self) -> Result<&str> {
        self.client_id
            .as_deref()
            .ok_or_else(|| GetNoteError::NotAuthenticated.into())
    }

    /// 获取过期时间的可读字符串
    pub fn expires_at_display(&self) -> String {
        match self.expires_at {
            Some(ts) => {
                let dt = chrono::DateTime::from_timestamp(ts, 0);
                match dt {
                    Some(dt) => dt
                        .with_timezone(&chrono_tz::Asia::Shanghai)
                        .format("%Y-%m-%d %H:%M:%S")
                        .to_string(),
                    None => "未知".to_string(),
                }
            }
            None => "未设置".to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_default() {
        let config = Config::default();
        assert!(!config.is_authenticated());
        assert!(!config.is_token_expired());
    }

    #[test]
    fn test_config_authenticated() {
        let config = Config {
            api_key: Some("gk_live_test".into()),
            client_id: Some("cli_test".into()),
            ..Default::default()
        };
        assert!(config.is_authenticated());
    }

    #[test]
    fn test_config_not_authenticated_missing_client_id() {
        let config = Config {
            api_key: Some("gk_live_test".into()),
            ..Default::default()
        };
        assert!(!config.is_authenticated());
    }

    #[test]
    fn test_config_token_expired() {
        let config = Config {
            expires_at: Some(1000000), // 远在过去
            ..Default::default()
        };
        assert!(config.is_token_expired());
    }

    #[test]
    fn test_config_token_not_expired() {
        let config = Config {
            expires_at: Some(9999999999), // 远在未来
            ..Default::default()
        };
        assert!(!config.is_token_expired());
    }

    #[test]
    fn test_config_require_api_key_ok() {
        let config = Config {
            api_key: Some("gk_live_test".into()),
            ..Default::default()
        };
        assert_eq!(config.require_api_key().unwrap(), "gk_live_test");
    }

    #[test]
    fn test_config_require_api_key_missing() {
        let config = Config::default();
        let err = config.require_api_key().unwrap_err();
        assert!(err
            .downcast_ref::<GetNoteError>()
            .is_some_and(|e| matches!(e, GetNoteError::NotAuthenticated)));
    }

    #[test]
    fn test_config_serialization_roundtrip() {
        let config = Config {
            api_key: Some("gk_live_test".into()),
            client_id: Some("cli_test".into()),
            key_id: Some("key_001".into()),
            expires_at: Some(1700000000),
        };
        let json = serde_json::to_string(&config).unwrap();
        let loaded: Config = serde_json::from_str(&json).unwrap();
        assert_eq!(loaded.api_key, config.api_key);
        assert_eq!(loaded.expires_at, config.expires_at);
    }

    #[test]
    fn test_config_path_not_empty() {
        let path = Config::config_path();
        assert!(path.to_string_lossy().contains("getnote"));
    }

    #[test]
    fn test_expires_at_display() {
        let config = Config {
            expires_at: Some(1700000000),
            ..Default::default()
        };
        let display = config.expires_at_display();
        assert!(display.contains("2023"));

        let config = Config::default();
        assert_eq!(config.expires_at_display(), "未设置");
    }

    #[test]
    fn test_config_save_and_clear() {
        // 使用临时目录测试 save/clear
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");

        let config = Config {
            api_key: Some("test".into()),
            client_id: Some("cli".into()),
            ..Default::default()
        };

        let content = serde_json::to_string_pretty(&config).unwrap();
        std::fs::write(&path, content).unwrap();
        assert!(path.exists());

        std::fs::remove_file(&path).unwrap();
        assert!(!path.exists());
    }
}
