#![allow(dead_code)]
//! GetNote CLI - Get笔记命令行工具
//!
//! 个人笔记与知识管理，支持文本/链接/图片笔记、语义搜索、知识库管理。
//!
//! # 使用示例
//!
//! ```bash
//! # 认证
//! getnote auth login
//!
//! # 创建笔记
//! getnote note create "学习 Rust"
//!
//! # 语义搜索
//! getnote search "大模型 API" -k 5
//!
//! # 知识库管理
//! getnote kb list
//! ```

mod cli;
mod client;
mod commands;
mod config;
mod error;
mod export;
mod models;
mod output;
mod task_poller;

use anyhow::Result;
use clap::Parser;

use cli::{Cli, Commands};
use client::http::HttpApiClient;
use config::Config;
use error::GetNoteError;

#[tokio::main]
async fn main() {
    let cli = Cli::parse();

    // 控制彩色输出
    if cli.no_color {
        colored::control::set_override(false);
    }

    let result = run(cli).await;

    if let Err(e) = result {
        if let Some(gn_err) = e.downcast_ref::<GetNoteError>() {
            output::print_error(gn_err);
            std::process::exit(gn_err.exit_code());
        }
        output::print_error(&*e);
        std::process::exit(1);
    }
}

/// 主执行逻辑
async fn run(cli: Cli) -> Result<()> {
    // auth 命令不需要认证
    if let Commands::Auth { ref action } = cli.command {
        return commands::auth::execute(action.clone(), &cli.output).await;
    }

    // 其他命令需要已认证的配置
    let config = Config::load()?;

    if !config.is_authenticated() {
        return Err(GetNoteError::NotAuthenticated.into());
    }

    if config.is_token_expired() {
        output::print_warning("API Key 已过期或即将过期，建议执行 `getnote auth login` 刷新");
    }

    let client = HttpApiClient::new(&config)?;

    match cli.command {
        Commands::Note { action } => {
            commands::note::execute(&client, action, &cli.output).await
        }
        Commands::Search {
            query,
            top_k,
            topic_id,
        } => {
            commands::search::execute(&client, &query, top_k, topic_id.as_deref(), &cli.output)
                .await
        }
        Commands::Knowledge { action } => {
            commands::knowledge::execute(&client, action, &cli.output).await
        }
        Commands::Tag { action } => {
            commands::tag::execute(&client, action, &cli.output).await
        }
        Commands::Auth { action } => {
            commands::auth::execute(action, &cli.output).await
        }
    }
}
