//! 认证相关命令实现
//!
//! 使用 OAuth 2.0 Device Flow 进行用户授权。

use std::time::{Duration, Instant};

use anyhow::Result;
use indicatif::{ProgressBar, ProgressStyle};

use colored::Colorize;

use crate::cli::{AuthCommands, OutputFormat};
use crate::client::GetNoteApi;
use crate::client::http::HttpApiClient;
use crate::config::Config;
use crate::error::GetNoteError;
use crate::models::OAuthToken;
use crate::output::*;

/// 默认 Client ID（Get笔记为 OpenClaw 预注册的应用）
const DEFAULT_CLIENT_ID: &str = "cli_a1b2c3d4e5f6789012345678abcdef90";

/// 执行认证命令
pub async fn execute(cmd: AuthCommands, format: &OutputFormat) -> Result<()> {
    match cmd {
        AuthCommands::Login => login().await,
        AuthCommands::Status => show_status(format),
        AuthCommands::Logout => logout(),
    }
}

/// OAuth Device Flow 登录
///
/// 流程：
/// 1. 向服务端申请设备授权码
/// 2. 显示验证 URL 和用户码，引导用户在浏览器中完成授权
/// 3. 轮询等待用户授权完成
/// 4. 保存 API Key 到本地配置
async fn login() -> Result<()> {
    // 如果已有环境变量配置的 client_id，使用它
    let client_id = std::env::var("GETNOTE_CLIENT_ID").unwrap_or_else(|_| DEFAULT_CLIENT_ID.into());

    let api_client = HttpApiClient::unauthenticated();

    // 步骤 1: 申请设备授权码
    println!("正在申请授权码...");
    let device_code = api_client.request_device_code(&client_id).await?;

    // 步骤 2: 显示授权信息，按回车自动打开浏览器
    println!();
    println!("验证码: {}", device_code.user_code.bold());
    println!();
    println!("按回车打开浏览器完成授权（或手动访问: {}）", device_code.verification_uri);

    // 等待用户按回车
    let _ = std::io::stdin().read_line(&mut String::new());

    // 自动打开浏览器
    let _ = open_browser(&device_code.verification_uri);

    // 步骤 3: 轮询等待授权
    let spinner = ProgressBar::new_spinner();
    spinner.set_style(
        ProgressStyle::with_template("{spinner:.cyan} {msg}")
            .unwrap()
            .tick_chars("⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏"),
    );
    spinner.set_message("等待用户授权...");
    spinner.enable_steady_tick(Duration::from_millis(120));

    let interval = Duration::from_secs(device_code.interval.max(5));
    let timeout = Duration::from_secs(device_code.expires_in);
    let start = Instant::now();

    loop {
        tokio::time::sleep(interval).await;

        if start.elapsed() >= timeout {
            spinner.finish_with_message("授权超时");
            return Err(GetNoteError::OAuthExpired.into());
        }

        let result = api_client.poll_token(&client_id, &device_code.code).await?;

        // 成功响应：{"success": true, "data": {"api_key": "...", ...}}
        let success = result
            .get("success")
            .and_then(|v: &serde_json::Value| v.as_bool())
            .unwrap_or(false);

        if success {
            // 检查 data 中是否有 api_key（真正的授权成功）
            let data = result.get("data");
            let has_api_key = data
                .and_then(|d: &serde_json::Value| d.get("api_key"))
                .is_some();

            if has_api_key {
                let token: OAuthToken = serde_json::from_value(data.unwrap().clone())?;

                let config = Config {
                    api_key: Some(token.api_key.clone()),
                    client_id: Some(token.client_id.clone()),
                    key_id: Some(token.key_id.clone()),
                    expires_at: Some(token.expires_at),
                };
                config.save()?;

                spinner.finish_with_message("授权成功！");
                println!();
                print_success(&format!("已保存到 {}", Config::config_path().display()));
                println!("API Key: {}", mask_api_key(&token.api_key));
                println!("有效期至: {}", config.expires_at_display());
                return Ok(());
            }
        }

        // 未成功时，检查 data.data.msg 或 data.msg（轮询中间状态）
        // API 返回格式可能是：
        //   {"success": false, "data": {"msg": "authorization_pending"}}
        //   或 {"data": {"msg": "rejected"}}
        //   或 {"error": {"code": ..., "message": "..."}}
        let msg: Option<&str> = result
            .get("data")
            .and_then(|d: &serde_json::Value| d.get("msg"))
            .and_then(|m: &serde_json::Value| m.as_str())
            .or_else(|| {
                result
                    .get("error")
                    .and_then(|e: &serde_json::Value| e.get("message"))
                    .and_then(|m: &serde_json::Value| m.as_str())
            })
            .or_else(|| {
                result.get("msg").and_then(|m: &serde_json::Value| m.as_str())
            });

        if let Some(msg) = msg {
            if msg.contains("rejected") || msg.contains("denied") {
                spinner.finish_with_message("用户拒绝授权");
                return Err(GetNoteError::OAuthRejected.into());
            }
            if msg.contains("expired") {
                spinner.finish_with_message("授权码已过期");
                return Err(GetNoteError::OAuthExpired.into());
            }
            if msg.contains("consumed") {
                spinner.finish_with_message("授权码已被使用");
                return Err(anyhow::anyhow!("授权码已被使用，请重新执行 `getnote auth login`").into());
            }
        }

        // authorization_pending 或其他 - 继续轮询
        spinner.set_message(format!(
            "等待用户授权...（已等待 {}s）",
            start.elapsed().as_secs()
        ));
    }
}

/// 显示当前认证状态
fn show_status(format: &OutputFormat) -> Result<()> {
    let config = Config::load()?;

    let output = AuthStatusOutput {
        authenticated: config.is_authenticated(),
        api_key_masked: config
            .api_key
            .as_deref()
            .map(mask_api_key)
            .unwrap_or_else(|| "(未配置)".into()),
        client_id: config
            .client_id
            .as_deref()
            .unwrap_or("(未配置)")
            .to_string(),
        expires_at: config.expires_at_display(),
        expired: config.is_token_expired(),
    };

    print_output(&output, format);
    Ok(())
}

/// 清除本地凭证
fn logout() -> Result<()> {
    Config::clear()?;
    print_success("已清除本地凭证");
    Ok(())
}

/// 打开浏览器访问 URL
fn open_browser(url: &str) -> Result<()> {
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg(url).spawn()?;
    }
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open").arg(url).spawn()?;
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd").args(["/C", "start", url]).spawn()?;
    }
    Ok(())
}
