//! 笔记相关命令实现

use std::io::Read as _;

use anyhow::Result;

use crate::cli::{NoteCommands, OutputFormat};
use crate::client::GetNoteApi;
use crate::client::oss::detect_mime_type;
use crate::error::GetNoteError;
use crate::export;
use crate::models::*;
use crate::output::*;
use crate::task_poller::TaskPoller;

/// 执行笔记命令
pub async fn execute(
    client: &dyn GetNoteApi,
    cmd: NoteCommands,
    format: &OutputFormat,
) -> Result<()> {
    match cmd {
        NoteCommands::Create {
            content,
            title,
            tags,
            parent_id,
        } => create_text_note(client, title, content, tags, parent_id, format).await,
        NoteCommands::Link {
            url,
            title,
            content,
            tags,
            no_wait,
        } => create_link_note(client, url, title, content, tags, no_wait, format).await,
        NoteCommands::Image {
            files,
            content,
            tags,
            no_wait,
        } => create_image_note(client, files, content, tags, no_wait, format).await,
        NoteCommands::List { cursor, pages } => list_notes(client, &cursor, pages, format).await,
        NoteCommands::Detail {
            id,
            original_images,
        } => show_detail(client, &id, original_images, format).await,
        NoteCommands::Update {
            id,
            title,
            content,
            tags,
        } => update_note(client, &id, title, content, tags, format).await,
        NoteCommands::Delete { id, yes } => delete_note(client, &id, yes).await,
        NoteCommands::Task { task_id, wait } => check_task(client, &task_id, wait, format).await,
        NoteCommands::Export { id, out, template } => {
            export_note(client, &id, out, &template).await
        }
        NoteCommands::Templates => list_templates(),
    }
}

/// 创建纯文本笔记
async fn create_text_note(
    client: &dyn GetNoteApi,
    title: Option<String>,
    content: Option<String>,
    tags: Vec<String>,
    parent_id: Option<String>,
    format: &OutputFormat,
) -> Result<()> {
    // 如果没有 content 参数且 stdin 不是 tty，从 stdin 读取
    let content = match content {
        Some(c) => Some(c),
        None if !atty::is(atty::Stream::Stdin) => {
            let mut buf = String::new();
            std::io::stdin().read_to_string(&mut buf)?;
            if buf.is_empty() {
                None
            } else {
                Some(buf.trim_end().to_string())
            }
        }
        None => None,
    };

    if content.is_none() && title.is_none() {
        return Err(anyhow::anyhow!("请提供笔记内容或标题"));
    }

    let parent = parent_id
        .map(|id| id.parse::<i64>())
        .transpose()
        .map_err(|_| GetNoteError::BadRequest {
            message: "无效的父笔记 ID".into(),
        })?;

    let req = CreateNoteRequest {
        title,
        content,
        note_type: NoteType::PlainText,
        tags,
        parent_id: parent,
        link_url: None,
        image_urls: None,
    };

    let resp = client.create_note(&req).await?;

    if let Some(note_id) = &resp.note_id {
        print_success(&format!("笔记创建成功，ID: {}", note_id));
        // 显示详情（如果是 JSON 格式）
        if matches!(format, OutputFormat::Json) {
            let json = serde_json::to_string_pretty(&resp)?;
            println!("{}", json);
        }
    }

    Ok(())
}

/// 创建链接笔记
async fn create_link_note(
    client: &dyn GetNoteApi,
    url: String,
    title: Option<String>,
    content: Option<String>,
    tags: Vec<String>,
    no_wait: bool,
    format: &OutputFormat,
) -> Result<()> {
    let req = CreateNoteRequest {
        title,
        content,
        note_type: NoteType::Link,
        tags,
        parent_id: None,
        link_url: Some(url),
        image_urls: None,
    };

    let resp = client.create_note(&req).await?;

    if resp.tasks.is_empty() {
        print_success("链接已提交处理");
        return Ok(());
    }

    for task in &resp.tasks {
        if no_wait {
            print_success(&format!(
                "任务已提交，task_id: {}。使用 `getnote note task {} --wait` 查询进度",
                task.task_id, task.task_id
            ));
        } else {
            let poller = TaskPoller::new(client);
            match poller.poll_until_done(&task.task_id).await {
                Ok(note_id) => {
                    print_success(&format!("链接笔记创建成功，ID: {}", note_id));
                    if matches!(format, OutputFormat::Json) {
                        println!(
                            "{}",
                            serde_json::json!({"note_id": note_id, "task_id": task.task_id})
                        );
                    }
                }
                Err(e) => return Err(e),
            }
        }
    }

    Ok(())
}

/// 创建图片笔记
async fn create_image_note(
    client: &dyn GetNoteApi,
    files: Vec<String>,
    content: Option<String>,
    tags: Vec<String>,
    no_wait: bool,
    format: &OutputFormat,
) -> Result<()> {
    let mut image_urls = Vec::new();

    // 上传每个图片文件
    for file_path_str in &files {
        let file_path = std::path::Path::new(file_path_str);
        if !file_path.exists() {
            return Err(GetNoteError::IoError {
                path: file_path_str.clone(),
                source: std::io::Error::new(std::io::ErrorKind::NotFound, "文件不存在"),
            }
            .into());
        }

        let mime_type = detect_mime_type(file_path)?;
        let tokens = client.get_upload_tokens(&mime_type, 1).await?;
        let token = tokens.into_iter().next().ok_or_else(|| {
            GetNoteError::OssUploadFailed {
                message: "未获取到上传凭证".into(),
            }
        })?;

        print_success(&format!("正在上传 {}...", file_path_str));
        let url = client.upload_to_oss(&token, file_path).await?;
        image_urls.push(url);
    }

    let req = CreateNoteRequest {
        title: None,
        content,
        note_type: NoteType::ImgText,
        tags,
        parent_id: None,
        link_url: None,
        image_urls: Some(image_urls),
    };

    let resp = client.create_note(&req).await?;

    if resp.tasks.is_empty() {
        print_success("图片笔记已提交处理");
        return Ok(());
    }

    for task in &resp.tasks {
        if no_wait {
            print_success(&format!(
                "任务已提交，task_id: {}。使用 `getnote note task {} --wait` 查询进度",
                task.task_id, task.task_id
            ));
        } else {
            let poller = TaskPoller::new(client);
            match poller.poll_until_done(&task.task_id).await {
                Ok(note_id) => {
                    print_success(&format!("图片笔记创建成功，ID: {}", note_id));
                    if matches!(format, OutputFormat::Json) {
                        println!(
                            "{}",
                            serde_json::json!({"note_id": note_id, "task_id": task.task_id})
                        );
                    }
                }
                Err(e) => return Err(e),
            }
        }
    }

    Ok(())
}

/// 列出笔记
async fn list_notes(
    client: &dyn GetNoteApi,
    cursor: &str,
    pages: u32,
    format: &OutputFormat,
) -> Result<()> {
    let mut all_notes = Vec::new();
    let mut current_cursor = cursor.to_string();
    let mut has_more = false;

    for _ in 0..pages {
        let result = client.list_notes(&current_cursor).await?;
        all_notes.extend(result.notes);
        has_more = result.has_more;

        if !has_more {
            break;
        }
        if let Some(next) = result.next_cursor {
            current_cursor = next.to_string();
        } else {
            break;
        }
    }

    let output = NoteListOutput {
        notes: all_notes.iter().map(NoteListItem::from_note).collect(),
        has_more,
        next_cursor: if has_more {
            Some(current_cursor.clone())
        } else {
            None
        },
    };

    print_output(&output, format);

    if has_more {
        print_cursor_hint(&current_cursor);
    }

    Ok(())
}

/// 查看笔记详情
async fn show_detail(
    client: &dyn GetNoteApi,
    id: &str,
    original_images: bool,
    format: &OutputFormat,
) -> Result<()> {
    let note = client.get_note_detail(id).await?;
    let output = NoteDetailOutput::from_note(&note, original_images);
    print_detail(&output, format);
    Ok(())
}

/// 更新笔记
async fn update_note(
    client: &dyn GetNoteApi,
    id: &str,
    title: Option<String>,
    content: Option<String>,
    tags: Vec<String>,
    _format: &OutputFormat,
) -> Result<()> {
    // 如果没有 content 参数且 stdin 不是 tty，从 stdin 读取
    let content = match content {
        Some(c) => Some(c),
        None if !atty::is(atty::Stream::Stdin) => {
            let mut buf = String::new();
            std::io::stdin().read_to_string(&mut buf)?;
            if buf.is_empty() {
                None
            } else {
                Some(buf.trim_end().to_string())
            }
        }
        None => None,
    };

    if title.is_none() && content.is_none() && tags.is_empty() {
        return Err(anyhow::anyhow!(
            "请至少指定 --title、--content 或 --tag 之一"
        ));
    }

    let note_id: i64 = id.parse().map_err(|_| GetNoteError::BadRequest {
        message: format!("无效的笔记 ID: {}", id),
    })?;

    let req = UpdateNoteRequest {
        note_id,
        title,
        content,
        tags: if tags.is_empty() { None } else { Some(tags) },
    };

    client.update_note(&req).await?;
    print_success(&format!("笔记 {} 更新成功", id));
    Ok(())
}

/// 删除笔记
async fn delete_note(client: &dyn GetNoteApi, id: &str, yes: bool) -> Result<()> {
    if !yes {
        eprint!("确认删除笔记 {}？（y/N）", id);
        let mut input = String::new();
        std::io::stdin().read_line(&mut input)?;
        if !input.trim().eq_ignore_ascii_case("y") {
            println!("已取消");
            return Ok(());
        }
    }

    client.delete_note(id).await?;
    print_success(&format!("笔记 {} 已移入回收站", id));
    Ok(())
}

/// 查询异步任务状态
async fn check_task(
    client: &dyn GetNoteApi,
    task_id: &str,
    wait: bool,
    format: &OutputFormat,
) -> Result<()> {
    if wait {
        let poller = TaskPoller::new(client);
        let note_id = poller.poll_until_done(task_id).await?;
        print_success(&format!("任务完成，笔记 ID: {}", note_id));
        return Ok(());
    }

    let progress = client.get_task_progress(task_id).await?;
    let output = TaskOutput::from_progress(&progress);
    print_output(&output, format);
    Ok(())
}

/// 导出笔记为 PDF 或 PNG
async fn export_note(
    client: &dyn GetNoteApi,
    id: &str,
    output: Option<String>,
    template: &str,
) -> Result<()> {
    let note = client.get_note_detail(id).await?;
    let output_path = output.unwrap_or_else(|| format!("note_{}.pdf", id));

    let is_png = output_path.ends_with(".png");
    let format_name = if is_png { "PNG" } else { "PDF" };

    print_success(&format!(
        "正在导出笔记 {} 为 {}（模板: {}）...",
        id, format_name, template
    ));

    // 下载附件图片到临时目录
    let ctx = download_note_images(&note).await?;

    if is_png {
        export::export_note_to_png(&note, &output_path, template, &ctx)?;
    } else {
        export::export_note_to_pdf(&note, &output_path, template, &ctx)?;
    }

    print_success(&format!("{} 已导出: {}", format_name, output_path));
    Ok(())
}

/// 下载笔记附件图片到临时目录，构建 ExportContext
async fn download_note_images(note: &crate::models::Note) -> Result<export::ExportContext> {
    let image_urls: Vec<&str> = note
        .attachments
        .iter()
        .filter(|a| {
            a.attachment_type.as_deref().unwrap_or("image") != "audio"
        })
        .filter_map(|a| {
            a.original_url
                .as_deref()
                .or(a.url.as_deref())
        })
        .collect();

    if image_urls.is_empty() {
        return Ok(export::ExportContext::default());
    }

    let tmp_dir = tempfile::tempdir()?;
    let mut image_paths = Vec::new();
    let http = reqwest::Client::new();

    for (i, url) in image_urls.iter().enumerate() {
        let ext = url
            .split('?')
            .next()
            .and_then(|p| p.rsplit('.').next())
            .unwrap_or("jpg");
        let filename = format!("img_{}.{}", i, ext);
        let file_path = tmp_dir.path().join(&filename);

        match http.get(*url).send().await {
            Ok(resp) if resp.status().is_success() => {
                let bytes = resp.bytes().await?;
                std::fs::write(&file_path, &bytes)?;
                image_paths.push(file_path);
                print_success(&format!("已下载图片 {}/{}", i + 1, image_urls.len()));
            }
            Ok(resp) => {
                eprintln!("警告: 图片下载失败 (HTTP {}): {}", resp.status(), url);
            }
            Err(e) => {
                eprintln!("警告: 图片下载失败: {}", e);
            }
        }
    }

    // 保留临时目录（防止被 drop 时删除）
    let resource_dir = tmp_dir.keep();

    Ok(export::ExportContext {
        image_paths,
        resource_dir: Some(resource_dir),
    })
}

/// 列出可用模板
fn list_templates() -> Result<()> {
    let templates = export::list_templates()?;
    print_success("可用模板:");
    for name in &templates {
        println!("  - {}", name);
    }
    if let Ok(dir) = export::templates_dir_path() {
        println!("\n模板目录: {}", dir.display());
        println!("提示: 将 .typ 文件放入该目录即可添加自定义模板");
    }
    Ok(())
}
