//! 输出格式化
//!
//! 支持三种输出格式：表格（Table）、JSON、纯文本（Plain）。
//! 所有可展示的模型通过 `Displayable` trait 实现格式化。

use colored::Colorize;
use comfy_table::{presets::UTF8_FULL_CONDENSED, Cell, ContentArrangement, Table};

use crate::cli::OutputFormat;
use crate::models::*;

/// 可展示 trait
///
/// 所有需要输出到终端的模型都实现此 trait，
/// 提供表格和纯文本两种格式化方式。
pub trait Displayable {
    /// 渲染为表格
    fn to_table(&self) -> Table;
    /// 渲染为纯文本
    fn to_plain(&self) -> String;
}

/// 根据输出格式统一打印
pub fn print_output<T: Displayable + serde::Serialize>(item: &T, format: &OutputFormat) {
    match format {
        OutputFormat::Table => {
            println!("{}", item.to_table());
        }
        OutputFormat::Json => {
            let json = serde_json::to_string_pretty(item).unwrap_or_else(|_| "{}".into());
            println!("{}", json);
        }
        OutputFormat::Plain => {
            print!("{}", item.to_plain());
        }
    }
}

/// 打印成功消息（绿色）
pub fn print_success(msg: &str) {
    println!("{}", msg.green());
}

/// 打印警告消息（黄色）
pub fn print_warning(msg: &str) {
    eprintln!("{} {}", "警告:".yellow().bold(), msg.yellow());
}

/// 打印错误消息（红色）
pub fn print_error(err: &dyn std::error::Error) {
    eprintln!("{} {}", "错误:".red().bold(), err.to_string().red());
}

/// 打印游标分页提示
pub fn print_cursor_hint(next_cursor: &str) {
    println!(
        "{}",
        format!("更多数据: getnote note list --cursor {}", next_cursor).dimmed()
    );
}

/// 打印页码分页提示
pub fn print_page_hint(next_page: u32) {
    println!(
        "{}",
        format!("更多数据: 使用 --page {} 查看下一页", next_page).dimmed()
    );
}

/// 创建一个预配置的表格
fn new_table() -> Table {
    let mut table = Table::new();
    table
        .load_preset(UTF8_FULL_CONDENSED)
        .set_content_arrangement(ContentArrangement::Dynamic)
        .set_width(120);
    table
}

/// 缩短 URL：去掉查询参数，只保留路径
fn shorten_url(url: &str) -> String {
    // 去掉 ? 后面的查询参数
    let base = url.split('?').next().unwrap_or(url);
    if base.len() <= 80 {
        base.to_string()
    } else {
        format!("{}...", &base[..77])
    }
}

/// 截断过长的字符串
fn truncate(s: &str, max_len: usize) -> String {
    if s.chars().count() <= max_len {
        s.to_string()
    } else {
        format!("{}...", s.chars().take(max_len - 3).collect::<String>())
    }
}

// ---- Note 列表 ----

/// 笔记列表的输出包装
#[derive(serde::Serialize)]
pub struct NoteListOutput {
    /// 笔记列表
    pub notes: Vec<NoteListItem>,
    /// 是否有更多
    pub has_more: bool,
    /// 下一页游标
    pub next_cursor: Option<String>,
}

/// 笔记列表项（简化输出）
#[derive(serde::Serialize)]
pub struct NoteListItem {
    pub id: String,
    pub title: String,
    pub note_type: String,
    pub created_at: String,
    pub tags: Vec<String>,
}

impl NoteListItem {
    /// 从 Note 模型转换
    pub fn from_note(note: &Note) -> Self {
        let title = note
            .title
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                note.content
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .unwrap_or("(无标题)")
            })
            .to_string();

        // 只取日期部分 "2026-03-20 12:57:14" → "03-20 12:57"
        let created_at = note
            .created_at
            .as_deref()
            .map(|s| {
                if s.len() >= 16 {
                    &s[5..16] // "03-20 12:57"
                } else {
                    s
                }
            })
            .unwrap_or("-")
            .to_string();

        Self {
            id: note.id.to_string(),
            title,
            note_type: note.note_type.to_string(),
            created_at,
            tags: note.tags.iter().map(|t| t.name.clone()).collect(),
        }
    }
}

impl Displayable for NoteListOutput {
    fn to_table(&self) -> Table {
        let mut table = new_table();
        table.set_header(vec![
            Cell::new("ID"),
            Cell::new("标题"),
            Cell::new("类型"),
            Cell::new("时间"),
            Cell::new("标签"),
        ]);
        for item in &self.notes {
            table.add_row(vec![
                Cell::new(&item.id),
                Cell::new(truncate(&item.title, 30)),
                Cell::new(&item.note_type),
                Cell::new(&item.created_at),
                Cell::new(truncate(&item.tags.join(", "), 20)),
            ]);
        }
        table
    }

    fn to_plain(&self) -> String {
        self.notes
            .iter()
            .map(|n| format!("{}\t{}\t{}\t{}", n.id, n.title, n.note_type, n.created_at))
            .collect::<Vec<_>>()
            .join("\n")
            + "\n"
    }
}

// ---- Note 详情 ----

/// 笔记详情的输出包装
#[derive(serde::Serialize)]
pub struct NoteDetailOutput {
    pub id: String,
    pub title: String,
    pub note_type: String,
    pub content: String,
    pub created_at: String,
    pub edit_time: String,
    pub tags: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub web_page_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub web_page_excerpt: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audio_duration: Option<u64>,
}

impl NoteDetailOutput {
    /// 从 Note 模型转换
    pub fn from_note(note: &Note, original_images: bool) -> Self {
        let attachments = note
            .attachments
            .iter()
            .filter_map(|a| {
                if original_images {
                    a.original_url.clone().or_else(|| a.url.clone())
                } else {
                    a.url.clone()
                }
            })
            .collect();

        Self {
            id: note.id.to_string(),
            title: note.title.as_deref().unwrap_or("(无标题)").to_string(),
            note_type: note.note_type.to_string(),
            content: note.content.as_deref().unwrap_or("").to_string(),
            created_at: note.created_at.as_deref().unwrap_or("-").to_string(),
            edit_time: note.edit_time.as_deref().unwrap_or("-").to_string(),
            tags: note.tags.iter().map(|t| t.name.clone()).collect(),
            web_page_url: note.web_page.as_ref().and_then(|w| w.url.clone()),
            web_page_excerpt: note.web_page.as_ref().and_then(|w| w.excerpt.clone()),
            attachments,
            audio_duration: note.audio.as_ref().and_then(|a| a.duration),
        }
    }
}

impl Displayable for NoteDetailOutput {
    fn to_table(&self) -> Table {
        // detail 不用表格，直接走 to_plain 的逻辑
        // 这里返回空表格，print_output 对 detail 特殊处理
        Table::new()
    }

    fn to_plain(&self) -> String {
        let mut out = String::new();

        // 标题
        out.push('\n');
        out.push_str(&format!("  {}\n", self.title.bold()));
        out.push('\n');

        // 元信息（每项一行，左对齐标签）
        out.push_str(&format!("  {}  {}\n", "ID".dimmed(), self.id));
        out.push_str(&format!("  {}  {}\n", "类型".dimmed(), self.note_type));
        out.push_str(&format!("  {}  {}\n", "创建".dimmed(), self.created_at));
        if self.edit_time != "-" {
            out.push_str(&format!("  {}  {}\n", "编辑".dimmed(), self.edit_time));
        }

        // 链接
        if let Some(url) = &self.web_page_url {
            out.push_str(&format!("  {}  {}\n", "链接".dimmed(), url));
        }

        // 音频时长
        if let Some(dur) = self.audio_duration {
            let min = dur / 60;
            let sec = dur % 60;
            out.push_str(&format!("  {}  {}:{:02}\n", "时长".dimmed(), min, sec));
        }

        // 标签
        if !self.tags.is_empty() {
            let tags_str: Vec<String> = self
                .tags
                .iter()
                .map(|t| format!("#{}", t).cyan().to_string())
                .collect();
            out.push_str(&format!("  {}  {}\n", "标签".dimmed(), tags_str.join("  ")));
        }

        // 附件（简化 URL）
        if !self.attachments.is_empty() {
            out.push_str(&format!(
                "  {}  {} 个\n",
                "附件".dimmed(),
                self.attachments.len()
            ));
        }

        // 分隔线 + 内容
        out.push('\n');
        out.push_str(&"─".repeat(60));
        out.push('\n');
        out.push('\n');
        out.push_str(&self.content);
        out.push('\n');

        // AI 摘要（链接笔记）
        if let Some(excerpt) = &self.web_page_excerpt {
            out.push('\n');
            out.push_str(&"─".repeat(60));
            out.push('\n');
            out.push_str(&format!("\n  {}\n\n", "AI 摘要".yellow().bold()));
            out.push_str(excerpt);
            out.push('\n');
        }

        // 附件 URL 列表（折叠在最底部）
        if !self.attachments.is_empty() {
            out.push('\n');
            out.push_str(&format!("  {}\n", "附件链接".dimmed()));
            for (i, url) in self.attachments.iter().enumerate() {
                // 截取域名+路径前缀，避免超长签名参数
                let short = shorten_url(url);
                out.push_str(&format!("  {}. {}\n", i + 1, short.dimmed()));
            }
        }

        out
    }
}

/// 对 NoteDetailOutput 特殊处理：table 模式也用 plain 输出
pub fn print_detail(item: &NoteDetailOutput, format: &OutputFormat) {
    match format {
        OutputFormat::Json => {
            let json = serde_json::to_string_pretty(item).unwrap_or_else(|_| "{}".into());
            println!("{}", json);
        }
        _ => {
            // table 和 plain 都用直排格式
            print!("{}", item.to_plain());
        }
    }
}

// ---- 搜索结果 ----

/// 搜索结果输出包装
#[derive(serde::Serialize)]
pub struct SearchOutput {
    pub results: Vec<SearchResult>,
}

impl Displayable for SearchOutput {
    fn to_table(&self) -> Table {
        let mut table = new_table();
        table.set_header(vec![
            Cell::new("ID"),
            Cell::new("类型"),
            Cell::new("标题"),
            Cell::new("相关内容"),
            Cell::new("时间"),
        ]);
        for r in &self.results {
            table.add_row(vec![
                Cell::new(&r.note_id.map_or("-".to_string(), |id| id.to_string())),
                Cell::new(r.note_type.as_deref().unwrap_or("-")),
                Cell::new(truncate(r.title.as_deref().unwrap_or("-"), 30)),
                Cell::new(truncate(r.content.as_deref().unwrap_or("-"), 60)),
                Cell::new(r.created_at.as_deref().unwrap_or("-")),
            ]);
        }
        table
    }

    fn to_plain(&self) -> String {
        self.results
            .iter()
            .enumerate()
            .map(|(i, r)| {
                format!(
                    "{}. [{}] {}\n   {}",
                    i + 1,
                    r.note_type.as_deref().unwrap_or("?"),
                    r.title.as_deref().unwrap_or("(无标题)"),
                    r.content.as_deref().unwrap_or(""),
                )
            })
            .collect::<Vec<_>>()
            .join("\n\n")
            + "\n"
    }
}

// ---- 知识库列表 ----

/// 知识库列表输出
#[derive(serde::Serialize)]
pub struct TopicListOutput {
    pub topics: Vec<TopicItem>,
    pub has_more: bool,
}

/// 知识库列表项
#[derive(serde::Serialize)]
pub struct TopicItem {
    pub topic_id: String,
    pub name: String,
    pub description: String,
    pub note_count: u64,
    pub updated_at: String,
}

impl TopicItem {
    /// 从 Topic 模型转换
    pub fn from_topic(topic: &Topic) -> Self {
        Self {
            topic_id: topic.topic_id.clone(),
            name: topic.name.clone(),
            description: topic.description.as_deref().unwrap_or("").to_string(),
            note_count: topic.stats.as_ref().map_or(0, |s| s.note_count),
            updated_at: topic.updated_at.as_deref().unwrap_or("-").to_string(),
        }
    }
}

impl Displayable for TopicListOutput {
    fn to_table(&self) -> Table {
        let mut table = new_table();
        table.set_header(vec![
            Cell::new("知识库ID"),
            Cell::new("名称"),
            Cell::new("描述"),
            Cell::new("笔记数"),
            Cell::new("更新时间"),
        ]);
        for t in &self.topics {
            table.add_row(vec![
                Cell::new(&t.topic_id),
                Cell::new(&t.name),
                Cell::new(truncate(&t.description, 30)),
                Cell::new(t.note_count.to_string()),
                Cell::new(&t.updated_at),
            ]);
        }
        table
    }

    fn to_plain(&self) -> String {
        self.topics
            .iter()
            .map(|t| format!("{}\t{}\t{}笔记", t.topic_id, t.name, t.note_count))
            .collect::<Vec<_>>()
            .join("\n")
            + "\n"
    }
}

// ---- 博主列表 ----

/// 博主列表输出
#[derive(serde::Serialize)]
pub struct BloggerListOutput {
    pub bloggers: Vec<BloggerItem>,
    pub has_more: bool,
}

/// 博主列表项
#[derive(serde::Serialize)]
pub struct BloggerItem {
    pub follow_id: String,
    pub name: String,
    pub platform: String,
    pub follow_time: String,
}

impl BloggerItem {
    pub fn from_blogger(b: &Blogger) -> Self {
        Self {
            follow_id: b.follow_id.to_string(),
            name: b.account_name.as_deref().unwrap_or("(未知)").to_string(),
            platform: b.platform.as_deref().unwrap_or("-").to_string(),
            follow_time: b.follow_time.as_deref().unwrap_or("-").to_string(),
        }
    }
}

impl Displayable for BloggerListOutput {
    fn to_table(&self) -> Table {
        let mut table = new_table();
        table.set_header(vec![
            Cell::new("订阅ID"),
            Cell::new("名称"),
            Cell::new("平台"),
            Cell::new("关注时间"),
        ]);
        for b in &self.bloggers {
            table.add_row(vec![
                Cell::new(&b.follow_id),
                Cell::new(&b.name),
                Cell::new(&b.platform),
                Cell::new(&b.follow_time),
            ]);
        }
        table
    }

    fn to_plain(&self) -> String {
        self.bloggers
            .iter()
            .map(|b| format!("{}\t{}\t{}", b.follow_id, b.name, b.platform))
            .collect::<Vec<_>>()
            .join("\n")
            + "\n"
    }
}

// ---- 博主内容列表 ----

/// 博主内容列表输出
#[derive(serde::Serialize)]
pub struct BloggerContentListOutput {
    pub contents: Vec<BloggerContentItem>,
    pub has_more: bool,
}

/// 博主内容列表项
#[derive(serde::Serialize)]
pub struct BloggerContentItem {
    pub post_id: String,
    pub title: String,
    pub post_type: String,
    pub publish_time: String,
}

impl BloggerContentItem {
    pub fn from_content(c: &BloggerContent) -> Self {
        Self {
            post_id: c.post_id_alias.clone(),
            title: c
                .post_title
                .as_deref()
                .or(c.post_name.as_deref())
                .unwrap_or("(无标题)")
                .to_string(),
            post_type: c.post_type.as_deref().unwrap_or("-").to_string(),
            publish_time: c.post_publish_time.as_deref().unwrap_or("-").to_string(),
        }
    }
}

impl Displayable for BloggerContentListOutput {
    fn to_table(&self) -> Table {
        let mut table = new_table();
        table.set_header(vec![
            Cell::new("内容ID"),
            Cell::new("标题"),
            Cell::new("类型"),
            Cell::new("发布时间"),
        ]);
        for c in &self.contents {
            table.add_row(vec![
                Cell::new(&c.post_id),
                Cell::new(truncate(&c.title, 40)),
                Cell::new(&c.post_type),
                Cell::new(&c.publish_time),
            ]);
        }
        table
    }

    fn to_plain(&self) -> String {
        self.contents
            .iter()
            .map(|c| format!("{}\t{}\t{}", c.post_id, c.title, c.post_type))
            .collect::<Vec<_>>()
            .join("\n")
            + "\n"
    }
}

// ---- 博主内容详情 ----

/// 博主内容详情输出
#[derive(serde::Serialize)]
pub struct BloggerContentDetailOutput {
    pub post_id: String,
    pub title: String,
    pub post_type: String,
    pub summary: String,
    pub url: String,
    pub publish_time: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub full_text: Option<String>,
}

impl BloggerContentDetailOutput {
    pub fn from_content(c: &BloggerContent) -> Self {
        Self {
            post_id: c.post_id_alias.clone(),
            title: c
                .post_title
                .as_deref()
                .or(c.post_name.as_deref())
                .unwrap_or("(无标题)")
                .to_string(),
            post_type: c.post_type.as_deref().unwrap_or("-").to_string(),
            summary: c.post_summary.as_deref().unwrap_or("").to_string(),
            url: c.post_url.as_deref().unwrap_or("-").to_string(),
            publish_time: c.post_publish_time.as_deref().unwrap_or("-").to_string(),
            full_text: c.post_media_text.clone(),
        }
    }
}

impl Displayable for BloggerContentDetailOutput {
    fn to_table(&self) -> Table {
        let mut table = new_table();
        table.set_header(vec![Cell::new("字段"), Cell::new("值")]);
        table.add_row(vec!["内容ID", &self.post_id]);
        table.add_row(vec!["标题", &self.title]);
        table.add_row(vec!["类型", &self.post_type]);
        table.add_row(vec!["链接", &self.url]);
        table.add_row(vec!["发布时间", &self.publish_time]);
        table.add_row(vec!["摘要", &truncate(&self.summary, 300)]);
        if let Some(text) = &self.full_text {
            table.add_row(vec!["全文", &truncate(text, 500)]);
        }
        table
    }

    fn to_plain(&self) -> String {
        let mut s = format!(
            "标题: {}\n类型: {}\n链接: {}\n发布: {}\n---\n{}\n",
            self.title, self.post_type, self.url, self.publish_time, self.summary
        );
        if let Some(text) = &self.full_text {
            s.push_str(&format!("\n--- 全文 ---\n{}\n", text));
        }
        s
    }
}

// ---- 直播列表 ----

/// 直播列表输出
#[derive(serde::Serialize)]
pub struct LiveListOutput {
    pub lives: Vec<LiveItem>,
    pub has_more: bool,
}

/// 直播列表项
#[derive(serde::Serialize)]
pub struct LiveItem {
    pub live_id: String,
    pub name: String,
    pub platform: String,
    pub status: String,
    pub follow_time: String,
}

impl LiveItem {
    pub fn from_live(l: &LiveEvent) -> Self {
        Self {
            live_id: l.live_id.to_string(),
            name: l.name.as_deref().unwrap_or("(未知)").to_string(),
            platform: l.platform.as_deref().unwrap_or("-").to_string(),
            status: l.status.as_deref().unwrap_or("-").to_string(),
            follow_time: l.follow_time.as_deref().unwrap_or("-").to_string(),
        }
    }
}

impl Displayable for LiveListOutput {
    fn to_table(&self) -> Table {
        let mut table = new_table();
        table.set_header(vec![
            Cell::new("直播ID"),
            Cell::new("名称"),
            Cell::new("平台"),
            Cell::new("状态"),
            Cell::new("时间"),
        ]);
        for l in &self.lives {
            table.add_row(vec![
                Cell::new(&l.live_id),
                Cell::new(truncate(&l.name, 30)),
                Cell::new(&l.platform),
                Cell::new(&l.status),
                Cell::new(&l.follow_time),
            ]);
        }
        table
    }

    fn to_plain(&self) -> String {
        self.lives
            .iter()
            .map(|l| format!("{}\t{}\t{}", l.live_id, l.name, l.status))
            .collect::<Vec<_>>()
            .join("\n")
            + "\n"
    }
}

// ---- 直播详情 ----

/// 直播详情输出
#[derive(serde::Serialize)]
pub struct LiveDetailOutput {
    pub live_id: String,
    pub name: String,
    pub platform: String,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub full_text: Option<String>,
}

impl LiveDetailOutput {
    pub fn from_live(l: &LiveEvent) -> Self {
        Self {
            live_id: l.live_id.to_string(),
            name: l.name.as_deref().unwrap_or("(未知)").to_string(),
            platform: l.platform.as_deref().unwrap_or("-").to_string(),
            status: l.status.as_deref().unwrap_or("-").to_string(),
            link: l.link.clone(),
            summary: l.post_summary.clone(),
            full_text: l.post_media_text.clone(),
        }
    }
}

impl Displayable for LiveDetailOutput {
    fn to_table(&self) -> Table {
        let mut table = new_table();
        table.set_header(vec![Cell::new("字段"), Cell::new("值")]);
        table.add_row(vec!["直播ID", &self.live_id]);
        table.add_row(vec!["名称", &self.name]);
        table.add_row(vec!["平台", &self.platform]);
        table.add_row(vec!["状态", &self.status]);
        if let Some(link) = &self.link {
            table.add_row(vec!["链接", link]);
        }
        if let Some(summary) = &self.summary {
            table.add_row(vec!["摘要", &truncate(summary, 300)]);
        }
        if let Some(text) = &self.full_text {
            table.add_row(vec!["全文", &truncate(text, 500)]);
        }
        table
    }

    fn to_plain(&self) -> String {
        let mut s = format!(
            "名称: {}\n平台: {}\n状态: {}\n",
            self.name, self.platform, self.status
        );
        if let Some(summary) = &self.summary {
            s.push_str(&format!("---\n{}\n", summary));
        }
        if let Some(text) = &self.full_text {
            s.push_str(&format!("\n--- 全文 ---\n{}\n", text));
        }
        s
    }
}

// ---- 标签操作结果 ----

/// 标签操作结果输出
#[derive(serde::Serialize)]
pub struct TagsOutput {
    pub note_id: String,
    pub tags: Vec<TagItem>,
}

/// 标签项
#[derive(serde::Serialize)]
pub struct TagItem {
    pub id: String,
    pub name: String,
    pub tag_type: String,
}

impl TagsOutput {
    pub fn from_response(resp: &TagsResponse) -> Self {
        Self {
            note_id: resp.note_id.map_or("-".to_string(), |id| id.to_string()),
            tags: resp
                .tags
                .iter()
                .map(|t| TagItem {
                    id: t.id.to_string(),
                    name: t.name.clone(),
                    tag_type: t.tag_type.to_string(),
                })
                .collect(),
        }
    }
}

impl Displayable for TagsOutput {
    fn to_table(&self) -> Table {
        let mut table = new_table();
        table.set_header(vec![
            Cell::new("标签ID"),
            Cell::new("名称"),
            Cell::new("类型"),
        ]);
        for t in &self.tags {
            table.add_row(vec![
                Cell::new(&t.id),
                Cell::new(&t.name),
                Cell::new(&t.tag_type),
            ]);
        }
        table
    }

    fn to_plain(&self) -> String {
        self.tags
            .iter()
            .map(|t| format!("{}\t{}\t{}", t.id, t.name, t.tag_type))
            .collect::<Vec<_>>()
            .join("\n")
            + "\n"
    }
}

// ---- 任务状态 ----

/// 任务状态输出
#[derive(serde::Serialize)]
pub struct TaskOutput {
    pub task_id: String,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_msg: Option<String>,
}

impl TaskOutput {
    pub fn from_progress(p: &TaskProgress) -> Self {
        Self {
            task_id: p.task_id.as_deref().unwrap_or("-").to_string(),
            status: p.status.to_string(),
            note_id: p.completed_note_id().map(|s| s.to_string()),
            error_msg: p.error_msg.clone(),
        }
    }
}

impl Displayable for TaskOutput {
    fn to_table(&self) -> Table {
        let mut table = new_table();
        table.set_header(vec![Cell::new("字段"), Cell::new("值")]);
        table.add_row(vec!["任务ID", &self.task_id]);
        table.add_row(vec!["状态", &self.status]);
        if let Some(nid) = &self.note_id {
            table.add_row(vec!["笔记ID", nid]);
        }
        if let Some(err) = &self.error_msg {
            table.add_row(vec!["错误", err]);
        }
        table
    }

    fn to_plain(&self) -> String {
        let mut s = format!("任务: {} 状态: {}", self.task_id, self.status);
        if let Some(nid) = &self.note_id {
            s.push_str(&format!(" 笔记ID: {}", nid));
        }
        if let Some(err) = &self.error_msg {
            s.push_str(&format!(" 错误: {}", err));
        }
        s + "\n"
    }
}

// ---- 认证状态 ----

/// 认证状态输出
#[derive(serde::Serialize)]
pub struct AuthStatusOutput {
    pub authenticated: bool,
    pub api_key_masked: String,
    pub client_id: String,
    pub expires_at: String,
    pub expired: bool,
}

impl Displayable for AuthStatusOutput {
    fn to_table(&self) -> Table {
        let mut table = new_table();
        table.set_header(vec![Cell::new("字段"), Cell::new("值")]);
        table.add_row(vec![
            "认证状态",
            if self.authenticated {
                "已认证"
            } else {
                "未认证"
            },
        ]);
        table.add_row(vec!["API Key", &self.api_key_masked]);
        table.add_row(vec!["Client ID", &self.client_id]);
        table.add_row(vec!["过期时间", &self.expires_at]);
        if self.expired {
            table.add_row(vec!["", "⚠ 已过期，请重新登录"]);
        }
        table
    }

    fn to_plain(&self) -> String {
        format!(
            "认证: {}\nAPI Key: {}\nClient ID: {}\n过期: {}{}\n",
            if self.authenticated { "是" } else { "否" },
            self.api_key_masked,
            self.client_id,
            self.expires_at,
            if self.expired { " (已过期)" } else { "" }
        )
    }
}

/// 对 API Key 进行脱敏处理（只显示前8位和后4位）
pub fn mask_api_key(key: &str) -> String {
    if key.len() <= 12 {
        return "****".to_string();
    }
    format!("{}...{}", &key[..8], &key[key.len() - 4..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_truncate() {
        assert_eq!(truncate("短文本", 10), "短文本");
        assert_eq!(truncate("这是一段很长很长很长的文本", 10), "这是一段很长很...");
    }

    #[test]
    fn test_mask_api_key() {
        assert_eq!(mask_api_key("gk_live_abcdefghijklmnop"), "gk_live_...mnop");
        assert_eq!(mask_api_key("short"), "****");
    }

    #[test]
    fn test_note_list_output_table() {
        let output = NoteListOutput {
            notes: vec![NoteListItem {
                id: "123".into(),
                title: "测试".into(),
                note_type: "纯文本".into(),
                created_at: "2024-01-01".into(),
                tags: vec!["工作".into()],
            }],
            has_more: false,
            next_cursor: None,
        };
        let table = output.to_table();
        let rendered = table.to_string();
        assert!(rendered.contains("123"));
        assert!(rendered.contains("测试"));
    }

    #[test]
    fn test_note_list_output_plain() {
        let output = NoteListOutput {
            notes: vec![NoteListItem {
                id: "123".into(),
                title: "测试".into(),
                note_type: "纯文本".into(),
                created_at: "2024-01-01".into(),
                tags: vec![],
            }],
            has_more: false,
            next_cursor: None,
        };
        let plain = output.to_plain();
        assert!(plain.contains("123"));
        assert!(plain.contains("测试"));
    }

    #[test]
    fn test_search_output_table() {
        let output = SearchOutput {
            results: vec![SearchResult {
                note_id: Some(1),
                note_type: Some("NOTE".into()),
                title: Some("搜索结果".into()),
                content: Some("相关片段".into()),
                created_at: Some("2024-01-01".into()),
                page_no: None,
            }],
        };
        let table = output.to_table();
        assert!(table.to_string().contains("搜索结果"));
    }

    #[test]
    fn test_auth_status_output() {
        let output = AuthStatusOutput {
            authenticated: true,
            api_key_masked: "gk_live_...abcd".into(),
            client_id: "cli_test".into(),
            expires_at: "2025-01-01".into(),
            expired: false,
        };
        let plain = output.to_plain();
        assert!(plain.contains("是"));
        assert!(plain.contains("gk_live_...abcd"));
    }

    #[test]
    fn test_task_output() {
        let progress = TaskProgress {
            task_id: Some("t1".into()),
            status: TaskStatus::Success,
            note_id: Some(456),
            error_msg: None,
        };
        let output = TaskOutput::from_progress(&progress);
        assert_eq!(output.note_id.as_deref(), Some("456"));
        let plain = output.to_plain();
        assert!(plain.contains("已完成"));
    }
}
