//! 异步任务轮询器
//!
//! 链接笔记和图片笔记创建后返回 task_id，需要轮询直到完成。
//! 使用 indicatif spinner 显示进度。

use std::time::{Duration, Instant};

use anyhow::Result;
use indicatif::{ProgressBar, ProgressStyle};

use crate::client::GetNoteApi;
use crate::error::GetNoteError;
use crate::models::TaskStatus;

/// 轮询配置
pub struct TaskPollerConfig {
    /// 轮询间隔（默认 15 秒）
    pub interval: Duration,
    /// 超时时间（默认 10 分钟）
    pub timeout: Duration,
}

impl Default for TaskPollerConfig {
    fn default() -> Self {
        Self {
            interval: Duration::from_secs(15),
            timeout: Duration::from_secs(600),
        }
    }
}

/// 异步任务轮询器
pub struct TaskPoller<'a> {
    client: &'a dyn GetNoteApi,
    config: TaskPollerConfig,
}

impl<'a> TaskPoller<'a> {
    /// 使用默认配置创建轮询器
    pub fn new(client: &'a dyn GetNoteApi) -> Self {
        Self {
            client,
            config: TaskPollerConfig::default(),
        }
    }

    /// 使用自定义配置创建轮询器
    pub fn with_config(client: &'a dyn GetNoteApi, config: TaskPollerConfig) -> Self {
        Self { client, config }
    }

    /// 轮询任务直到完成或超时
    ///
    /// 显示 spinner 进度条。
    /// - 成功时返回笔记 ID
    /// - 失败时返回 `TaskFailed` 错误
    /// - 超时时返回 `TaskTimeout` 错误
    pub async fn poll_until_done(&self, task_id: &str) -> Result<String> {
        let spinner = ProgressBar::new_spinner();
        spinner.set_style(
            ProgressStyle::with_template("{spinner:.cyan} {msg}")
                .unwrap()
                .tick_chars("⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏"),
        );
        spinner.set_message(format!("正在处理任务 {}...", task_id));
        spinner.enable_steady_tick(Duration::from_millis(120));

        let start = Instant::now();

        loop {
            let progress = self.client.get_task_progress(task_id).await?;

            match progress.status {
                TaskStatus::Success => {
                    spinner.finish_with_message(format!("任务 {} 已完成", task_id));
                    if let Some(note_id) = progress.completed_note_id() {
                        return Ok(note_id.to_string());
                    }
                    return Ok(progress.note_id.unwrap_or(0).to_string());
                }
                TaskStatus::Failed => {
                    spinner.finish_with_message(format!("任务 {} 失败", task_id));
                    return Err(GetNoteError::TaskFailed {
                        task_id: task_id.to_string(),
                        error_msg: progress.error_msg.unwrap_or_else(|| "未知错误".into()),
                    }
                    .into());
                }
                TaskStatus::Pending | TaskStatus::Processing => {
                    let elapsed = start.elapsed();
                    if elapsed >= self.config.timeout {
                        spinner.finish_with_message(format!("任务 {} 超时", task_id));
                        return Err(GetNoteError::TaskTimeout {
                            task_id: task_id.to_string(),
                            elapsed_secs: elapsed.as_secs(),
                        }
                        .into());
                    }
                    spinner.set_message(format!(
                        "正在处理任务 {}...（{}，已等待 {}s）",
                        task_id,
                        progress.status,
                        elapsed.as_secs()
                    ));
                    tokio::time::sleep(self.config.interval).await;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = TaskPollerConfig::default();
        assert_eq!(config.interval, Duration::from_secs(15));
        assert_eq!(config.timeout, Duration::from_secs(600));
    }
}
