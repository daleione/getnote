//! 标签相关命令实现

use anyhow::Result;

use crate::cli::{OutputFormat, TagCommands};
use crate::client::GetNoteApi;
use crate::output::*;

/// 执行标签命令
pub async fn execute(
    client: &dyn GetNoteApi,
    cmd: TagCommands,
    format: &OutputFormat,
) -> Result<()> {
    match cmd {
        TagCommands::Add { note_id, tags } => add_tags(client, &note_id, tags, format).await,
        TagCommands::Delete { note_id, tag_id } => delete_tag(client, &note_id, &tag_id).await,
    }
}

/// 为笔记添加标签
async fn add_tags(
    client: &dyn GetNoteApi,
    note_id: &str,
    tags: Vec<String>,
    format: &OutputFormat,
) -> Result<()> {
    let resp = client.add_tags(note_id, &tags).await?;
    print_success(&format!(
        "已为笔记 {} 添加 {} 个标签",
        note_id,
        tags.len()
    ));

    let output = TagsOutput::from_response(&resp);
    print_output(&output, format);
    Ok(())
}

/// 删除笔记标签
async fn delete_tag(client: &dyn GetNoteApi, note_id: &str, tag_id: &str) -> Result<()> {
    client.delete_tag(note_id, tag_id).await?;
    print_success(&format!("已删除笔记 {} 的标签 {}", note_id, tag_id));
    Ok(())
}
