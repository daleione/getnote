//! 知识库相关命令实现

use anyhow::Result;

use crate::cli::{KnowledgeCommands, OutputFormat};
use crate::client::GetNoteApi;
use crate::error::GetNoteError;
use crate::models::*;
use crate::output::*;

/// 执行知识库命令
pub async fn execute(
    client: &dyn GetNoteApi,
    cmd: KnowledgeCommands,
    format: &OutputFormat,
) -> Result<()> {
    match cmd {
        KnowledgeCommands::List { page, subscribed } => {
            list_knowledge_bases(client, page, subscribed, format).await
        }
        KnowledgeCommands::Create { name, description } => {
            create_knowledge_base(client, name, description, format).await
        }
        KnowledgeCommands::Notes { topic_id, page } => {
            list_knowledge_notes(client, &topic_id, page, format).await
        }
        KnowledgeCommands::Add {
            topic_id,
            note_ids,
        } => add_notes(client, &topic_id, &note_ids).await,
        KnowledgeCommands::Remove {
            topic_id,
            note_ids,
        } => remove_notes(client, &topic_id, &note_ids).await,
        KnowledgeCommands::Bloggers { topic_id, page } => {
            list_bloggers(client, &topic_id, page, format).await
        }
        KnowledgeCommands::BloggerContents {
            topic_id,
            follow_id,
            page,
        } => list_blogger_contents(client, &topic_id, &follow_id, page, format).await,
        KnowledgeCommands::BloggerDetail { topic_id, post_id } => {
            blogger_detail(client, &topic_id, &post_id, format).await
        }
        KnowledgeCommands::Lives { topic_id, page } => {
            list_lives(client, &topic_id, page, format).await
        }
        KnowledgeCommands::LiveDetail { topic_id, live_id } => {
            live_detail(client, &topic_id, &live_id, format).await
        }
    }
}

/// 列出知识库
async fn list_knowledge_bases(
    client: &dyn GetNoteApi,
    page: u32,
    subscribed: bool,
    format: &OutputFormat,
) -> Result<()> {
    let result = if subscribed {
        client.list_subscribed_knowledge_bases(page).await?
    } else {
        client.list_knowledge_bases(page).await?
    };

    let output = TopicListOutput {
        topics: result.items.iter().map(TopicItem::from_topic).collect(),
        has_more: result.has_more,
    };

    print_output(&output, format);

    if result.has_more {
        print_page_hint(page + 1);
    }

    Ok(())
}

/// 创建知识库
async fn create_knowledge_base(
    client: &dyn GetNoteApi,
    name: String,
    description: Option<String>,
    format: &OutputFormat,
) -> Result<()> {
    let req = CreateTopicRequest {
        name,
        description,
        cover: None,
    };

    let resp = client.create_knowledge_base(&req).await?;
    print_success(&format!("知识库创建成功，ID: {}", resp.topic_id));

    if matches!(format, OutputFormat::Json) {
        println!("{}", serde_json::to_string_pretty(&resp)?);
    }

    Ok(())
}

/// 知识库内笔记列表
async fn list_knowledge_notes(
    client: &dyn GetNoteApi,
    topic_id: &str,
    page: u32,
    format: &OutputFormat,
) -> Result<()> {
    let result = client.list_knowledge_notes(topic_id, page).await?;

    let output = NoteListOutput {
        notes: result.items.iter().map(NoteListItem::from_note).collect(),
        has_more: result.has_more,
        next_cursor: None,
    };

    print_output(&output, format);

    if result.has_more {
        print_page_hint(page + 1);
    }

    Ok(())
}

/// 解析笔记 ID 列表为 i64
fn parse_note_ids(note_ids: &[String]) -> Result<Vec<i64>> {
    note_ids
        .iter()
        .map(|id| {
            id.parse::<i64>().map_err(|_| {
                GetNoteError::BadRequest {
                    message: format!("无效的笔记 ID: {}", id),
                }
                .into()
            })
        })
        .collect()
}

/// 添加笔记到知识库
async fn add_notes(client: &dyn GetNoteApi, topic_id: &str, note_ids: &[String]) -> Result<()> {
    if note_ids.len() > 20 {
        return Err(GetNoteError::BadRequest {
            message: "每次最多添加 20 个笔记".into(),
        }
        .into());
    }

    let ids = parse_note_ids(note_ids)?;
    client.add_notes_to_knowledge(topic_id, &ids).await?;
    print_success(&format!(
        "已将 {} 个笔记添加到知识库 {}",
        note_ids.len(),
        topic_id
    ));
    Ok(())
}

/// 从知识库移除笔记
async fn remove_notes(
    client: &dyn GetNoteApi,
    topic_id: &str,
    note_ids: &[String],
) -> Result<()> {
    let ids = parse_note_ids(note_ids)?;
    client.remove_notes_from_knowledge(topic_id, &ids).await?;
    print_success(&format!(
        "已从知识库 {} 移除 {} 个笔记",
        topic_id,
        note_ids.len()
    ));
    Ok(())
}

/// 博主列表
async fn list_bloggers(
    client: &dyn GetNoteApi,
    topic_id: &str,
    page: u32,
    format: &OutputFormat,
) -> Result<()> {
    let result = client.list_bloggers(topic_id, page).await?;

    let output = BloggerListOutput {
        bloggers: result
            .items
            .iter()
            .map(BloggerItem::from_blogger)
            .collect(),
        has_more: result.has_more,
    };

    print_output(&output, format);

    if result.has_more {
        print_page_hint(page + 1);
    }

    Ok(())
}

/// 博主内容列表
async fn list_blogger_contents(
    client: &dyn GetNoteApi,
    topic_id: &str,
    follow_id: &str,
    page: u32,
    format: &OutputFormat,
) -> Result<()> {
    let result = client
        .list_blogger_contents(topic_id, follow_id, page)
        .await?;

    let output = BloggerContentListOutput {
        contents: result
            .items
            .iter()
            .map(BloggerContentItem::from_content)
            .collect(),
        has_more: result.has_more,
    };

    print_output(&output, format);

    if result.has_more {
        print_page_hint(page + 1);
    }

    Ok(())
}

/// 博主内容详情
async fn blogger_detail(
    client: &dyn GetNoteApi,
    topic_id: &str,
    post_id: &str,
    format: &OutputFormat,
) -> Result<()> {
    let content = client
        .get_blogger_content_detail(topic_id, post_id)
        .await?;
    let output = BloggerContentDetailOutput::from_content(&content);
    print_output(&output, format);
    Ok(())
}

/// 直播列表
async fn list_lives(
    client: &dyn GetNoteApi,
    topic_id: &str,
    page: u32,
    format: &OutputFormat,
) -> Result<()> {
    let result = client.list_lives(topic_id, page).await?;

    let output = LiveListOutput {
        lives: result.items.iter().map(LiveItem::from_live).collect(),
        has_more: result.has_more,
    };

    print_output(&output, format);

    if result.has_more {
        print_page_hint(page + 1);
    }

    Ok(())
}

/// 直播详情
async fn live_detail(
    client: &dyn GetNoteApi,
    topic_id: &str,
    live_id: &str,
    format: &OutputFormat,
) -> Result<()> {
    let live = client.get_live_detail(topic_id, live_id).await?;
    let output = LiveDetailOutput::from_live(&live);
    print_output(&output, format);
    Ok(())
}
