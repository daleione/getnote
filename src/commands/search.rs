//! 搜索命令实现

use anyhow::Result;

use crate::cli::OutputFormat;
use crate::client::GetNoteApi;
use crate::output::*;

/// 执行语义搜索
///
/// - 未指定 `topic_id` 时执行全局搜索
/// - 指定 `topic_id` 时在知识库内搜索
pub async fn execute(
    client: &dyn GetNoteApi,
    query: &str,
    top_k: u32,
    topic_id: Option<&str>,
    format: &OutputFormat,
) -> Result<()> {
    let results = if let Some(tid) = topic_id {
        client.recall_knowledge(tid, query, Some(top_k)).await?
    } else {
        client.recall(query, Some(top_k)).await?
    };

    if results.is_empty() {
        print_warning("未找到相关结果");
        return Ok(());
    }

    let output = SearchOutput { results };
    print_output(&output, format);
    Ok(())
}
