//! PDF 导出模块
//!
//! 将笔记内容（Markdown 格式）通过 Typst 编译为 PDF。
//! 参考 typst-as-library 项目实现 Typst World 接口。

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use std::path::Path;
use typst::LibraryExt;

use anyhow::Result;
use directories::ProjectDirs;
use typst::diag::{eco_format, FileError, FileResult, PackageError, PackageResult};
use typst::foundations::{Bytes, Datetime};
use typst::layout::PagedDocument;
use typst::syntax::package::PackageSpec;
use typst::syntax::{FileId, Source};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::Library;
use typst_pdf::PdfOptions;

use crate::models::Note;

/// 内嵌字体文件（编译时打包进二进制）
const FONT_LXGW_REGULAR: &[u8] = include_bytes!("../fonts/LXGWWenKai-Regular.ttf");
const FONT_LXGW_BOLD: &[u8] = include_bytes!("../fonts/LXGWWenKai-Bold.ttf");
const FONT_DEJAVU_MONO: &[u8] = include_bytes!("../fonts/DejaVuSansMono.ttf");
const FONT_NOTO_EMOJI: &[u8] = include_bytes!("../fonts/NotoColorEmoji-Regular.ttf");

/// 加载内嵌字体
fn load_fonts() -> Vec<Font> {
    let font_data: &[&[u8]] = &[FONT_LXGW_REGULAR, FONT_LXGW_BOLD, FONT_DEJAVU_MONO, FONT_NOTO_EMOJI];
    font_data
        .iter()
        .flat_map(|data| {
            let buffer = Bytes::new(data.to_vec());
            let face_count = ttf_parser::fonts_in_collection(&buffer).unwrap_or(1);
            (0..face_count)
                .filter_map(move |face| Font::new(buffer.clone(), face))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Typst 编译环境
struct TypstWrapperWorld {
    root: PathBuf,
    source: Source,
    library: LazyHash<Library>,
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
    files: Arc<Mutex<HashMap<FileId, FileEntry>>>,
    cache_directory: PathBuf,
    http: ureq::Agent,
    time: time::OffsetDateTime,
}

impl TypstWrapperWorld {
    fn new(root: String, source: String) -> Self {
        let root = PathBuf::from(root);
        let fonts = load_fonts();

        Self {
            library: LazyHash::new(Library::default()),
            book: LazyHash::new(FontBook::from_fonts(&fonts)),
            root,
            fonts,
            source: Source::detached(source),
            time: time::OffsetDateTime::now_utc(),
            cache_directory: std::env::var_os("CACHE_DIRECTORY")
                .map(|os_path| os_path.into())
                .unwrap_or(std::env::temp_dir()),
            http: ureq::Agent::new(),
            files: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    fn file(&self, id: FileId) -> FileResult<FileEntry> {
        let mut files = self.files.lock().map_err(|_| FileError::AccessDenied)?;
        if let Some(entry) = files.get(&id) {
            return Ok(entry.clone());
        }
        let path = if let Some(package) = id.package() {
            let package_dir = self.download_package(package)?;
            id.vpath().resolve(&package_dir)
        } else {
            id.vpath().resolve(&self.root)
        }
        .ok_or(FileError::AccessDenied)?;

        let content = std::fs::read(&path).map_err(|error| FileError::from_io(error, &path))?;
        Ok(files
            .entry(id)
            .or_insert(FileEntry::new(content, None))
            .clone())
    }

    fn download_package(&self, package: &PackageSpec) -> PackageResult<PathBuf> {
        let package_subdir = format!("{}/{}/{}", package.namespace, package.name, package.version);
        let path = self.cache_directory.join(package_subdir);

        if path.exists() {
            return Ok(path);
        }

        eprintln!("downloading {package}");
        let url = format!(
            "https://packages.typst.org/{}/{}-{}.tar.gz",
            package.namespace, package.name, package.version,
        );

        let response = retry(|| {
            let response = self
                .http
                .get(&url)
                .call()
                .map_err(|error| eco_format!("{error}"))?;

            let status = response.status();
            if !(200..300).contains(&status) {
                return Err(eco_format!(
                    "response returned unsuccessful status code {status}",
                ));
            }

            Ok(response)
        })
        .map_err(|error| PackageError::NetworkFailed(Some(error)))?;

        let mut compressed_archive = Vec::new();
        response
            .into_reader()
            .read_to_end(&mut compressed_archive)
            .map_err(|error| PackageError::NetworkFailed(Some(eco_format!("{error}"))))?;
        let raw_archive = zune_inflate::DeflateDecoder::new(&compressed_archive)
            .decode_gzip()
            .map_err(|error| PackageError::MalformedArchive(Some(eco_format!("{error}"))))?;
        let mut archive = tar::Archive::new(raw_archive.as_slice());
        archive.unpack(&path).map_err(|error| {
            _ = std::fs::remove_dir_all(&path);
            PackageError::MalformedArchive(Some(eco_format!("{error}")))
        })?;

        Ok(path)
    }
}

#[derive(Clone, Debug)]
struct FileEntry {
    bytes: Bytes,
    source: Option<Source>,
}

impl FileEntry {
    fn new(bytes: Vec<u8>, source: Option<Source>) -> Self {
        Self {
            bytes: Bytes::new(bytes),
            source,
        }
    }

    fn source(&mut self, id: FileId) -> FileResult<Source> {
        let source = if let Some(source) = &self.source {
            source
        } else {
            let contents = std::str::from_utf8(&self.bytes).map_err(|_| FileError::InvalidUtf8)?;
            let contents = contents.trim_start_matches('\u{feff}');
            let source = Source::new(id, contents.into());
            self.source.insert(source)
        };
        Ok(source.clone())
    }
}

impl typst::World for TypstWrapperWorld {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &self.book
    }

    fn main(&self) -> FileId {
        self.source.id()
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.source.id() {
            Ok(self.source.clone())
        } else {
            self.file(id)?.source(id)
        }
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        self.file(id).map(|file| file.bytes.clone())
    }

    fn font(&self, id: usize) -> Option<Font> {
        self.fonts.get(id).cloned()
    }

    fn today(&self, offset: Option<i64>) -> Option<Datetime> {
        let offset = offset.unwrap_or(0);
        let offset = time::UtcOffset::from_hms(offset.try_into().ok()?, 0, 0).ok()?;
        let time = self.time.checked_to_offset(offset)?;
        Some(Datetime::Date(time.date()))
    }
}

fn retry<T, E>(mut f: impl FnMut() -> Result<T, E>) -> Result<T, E> {
    if let Ok(ok) = f() {
        Ok(ok)
    } else {
        f()
    }
}

/// 将 Markdown 内容转换为 Typst 标记
fn markdown_to_typst(markdown: &str) -> String {
    let mut result = String::new();
    let mut in_code_block = false;
    let mut code_lang = String::new();
    let mut code_content = String::new();

    for line in markdown.lines() {
        // 处理代码块
        if line.starts_with("```") {
            if in_code_block {
                // 结束代码块
                result.push_str(&format!(
                    "#raw(block: true, lang: \"{}\", \"{}\")\n",
                    code_lang,
                    code_content.replace('\\', "\\\\").replace('"', "\\\"")
                ));
                code_content.clear();
                code_lang.clear();
                in_code_block = false;
            } else {
                // 开始代码块
                in_code_block = true;
                code_lang = line.trim_start_matches('`').trim().to_string();
            }
            continue;
        }

        if in_code_block {
            if !code_content.is_empty() {
                code_content.push('\n');
            }
            code_content.push_str(line);
            continue;
        }

        // 空行
        if line.trim().is_empty() {
            result.push('\n');
            continue;
        }

        // 标题
        if let Some(stripped) = line.strip_prefix("##### ") {
            result.push_str(&format!("===== {}\n", escape_typst(stripped)));
            continue;
        }
        if let Some(stripped) = line.strip_prefix("#### ") {
            result.push_str(&format!("==== {}\n", escape_typst(stripped)));
            continue;
        }
        if let Some(stripped) = line.strip_prefix("### ") {
            result.push_str(&format!("=== {}\n", escape_typst(stripped)));
            continue;
        }
        if let Some(stripped) = line.strip_prefix("## ") {
            result.push_str(&format!("== {}\n", escape_typst(stripped)));
            continue;
        }
        if let Some(stripped) = line.strip_prefix("# ") {
            result.push_str(&format!("= {}\n", escape_typst(stripped)));
            continue;
        }

        // 水平线
        if line.trim() == "---" || line.trim() == "***" || line.trim() == "___" {
            result.push_str("#line(length: 100%)\n");
            continue;
        }

        // 无序列表
        if let Some(stripped) = line.strip_prefix("- ") {
            result.push_str(&format!("- {}\n", convert_inline(stripped)));
            continue;
        }
        if let Some(stripped) = line.strip_prefix("* ") {
            result.push_str(&format!("- {}\n", convert_inline(stripped)));
            continue;
        }

        // 有序列表（匹配 "1. ", "2. " 等）
        if let Some(pos) = line.find(". ") {
            let prefix = &line[..pos];
            if prefix.chars().all(|c| c.is_ascii_digit()) {
                let content = &line[pos + 2..];
                result.push_str(&format!("+ {}\n", convert_inline(content)));
                continue;
            }
        }

        // 引用
        if let Some(stripped) = line.strip_prefix("> ") {
            result.push_str(&format!("#quote[{}]\n", convert_inline(stripped)));
            continue;
        }

        // 普通段落
        result.push_str(&convert_inline(line));
        result.push('\n');
    }

    // 如果代码块未关闭
    if in_code_block {
        result.push_str(&format!(
            "#raw(block: true, lang: \"{}\", \"{}\")\n",
            code_lang,
            code_content.replace('\\', "\\\\").replace('"', "\\\"")
        ));
    }

    result
}

/// 转换行内 Markdown 格式为 Typst 格式
fn convert_inline(text: &str) -> String {
    let mut result = String::new();
    let chars: Vec<char> = text.chars().collect();
    let len = chars.len();
    let mut i = 0;

    while i < len {
        // 行内代码
        if chars[i] == '`' {
            if let Some(end) = find_char(&chars, '`', i + 1) {
                let code: String = chars[i + 1..end].iter().collect();
                result.push_str(&format!("`{}`", code));
                i = end + 1;
                continue;
            }
        }

        // 粗体 **text**
        if i + 1 < len && chars[i] == '*' && chars[i + 1] == '*' {
            if let Some(end) = find_double_char(&chars, '*', i + 2) {
                let inner: String = chars[i + 2..end].iter().collect();
                result.push_str(&format!("*{}*", inner));
                i = end + 2;
                continue;
            }
        }

        // 斜体 *text*
        if chars[i] == '*' {
            if let Some(end) = find_char(&chars, '*', i + 1) {
                let inner: String = chars[i + 1..end].iter().collect();
                result.push_str(&format!("_{}_", inner));
                i = end + 1;
                continue;
            }
        }

        // 链接 [text](url)
        if chars[i] == '[' {
            if let Some(bracket_end) = find_char(&chars, ']', i + 1) {
                if bracket_end + 1 < len && chars[bracket_end + 1] == '(' {
                    if let Some(paren_end) = find_char(&chars, ')', bracket_end + 2) {
                        let link_text: String = chars[i + 1..bracket_end].iter().collect();
                        let url: String =
                            chars[bracket_end + 2..paren_end].iter().collect();
                        result.push_str(&format!(
                            "#link(\"{}\")[{}]",
                            url, link_text
                        ));
                        i = paren_end + 1;
                        continue;
                    }
                }
            }
        }

        // 图片 ![alt](url) — typst 中用 #image，但远程图片不支持，输出为链接
        if chars[i] == '!' && i + 1 < len && chars[i + 1] == '[' {
            if let Some(bracket_end) = find_char(&chars, ']', i + 2) {
                if bracket_end + 1 < len && chars[bracket_end + 1] == '(' {
                    if let Some(paren_end) = find_char(&chars, ')', bracket_end + 2) {
                        let alt: String = chars[i + 2..bracket_end].iter().collect();
                        let url: String =
                            chars[bracket_end + 2..paren_end].iter().collect();
                        result.push_str(&format!(
                            "#link(\"{}\")[🖼 {}]",
                            url,
                            if alt.is_empty() { "图片" } else { &alt }
                        ));
                        i = paren_end + 1;
                        continue;
                    }
                }
            }
        }

        // 需要转义的 Typst 特殊字符
        match chars[i] {
            '#' => result.push_str("\\#"),
            '@' => result.push_str("\\@"),
            _ => result.push(chars[i]),
        }
        i += 1;
    }

    result
}

/// 转义 Typst 特殊字符（用于标题等不需要行内解析的场景）
fn escape_typst(text: &str) -> String {
    convert_inline(text)
}

fn find_char(chars: &[char], target: char, start: usize) -> Option<usize> {
    for i in start..chars.len() {
        if chars[i] == target {
            return Some(i);
        }
    }
    None
}

fn find_double_char(chars: &[char], target: char, start: usize) -> Option<usize> {
    for i in start..chars.len().saturating_sub(1) {
        if chars[i] == target && chars[i + 1] == target {
            return Some(i);
        }
    }
    None
}

/// 内置默认模板
const DEFAULT_TEMPLATE: &str = include_str!("../templates/default.typ");
/// 内置极简模板
const MINIMAL_TEMPLATE: &str = include_str!("../templates/minimal.typ");
/// 内置手机模板
const MOBILE_TEMPLATE: &str = include_str!("../templates/mobile.typ");

/// 获取模板目录路径（公开供外部显示）
pub fn templates_dir_path() -> Result<PathBuf> {
    templates_dir()
}

/// 获取模板目录路径
fn templates_dir() -> Result<PathBuf> {
    let dirs = ProjectDirs::from("com", "getnote", "getnote")
        .ok_or_else(|| anyhow::anyhow!("无法获取配置目录"))?;
    Ok(dirs.config_dir().join("templates"))
}

/// 初始化模板目录，写入内置模板（不覆盖已存在的）
pub fn init_templates() -> Result<()> {
    let dir = templates_dir()?;
    std::fs::create_dir_all(&dir)?;

    let builtins: &[(&str, &str)] = &[
        ("default.typ", DEFAULT_TEMPLATE),
        ("minimal.typ", MINIMAL_TEMPLATE),
        ("mobile.typ", MOBILE_TEMPLATE),
    ];
    for (name, content) in builtins {
        let path = dir.join(name);
        if !path.exists() {
            std::fs::write(&path, content)?;
        }
    }
    Ok(())
}

/// 列出可用模板
pub fn list_templates() -> Result<Vec<String>> {
    let dir = templates_dir()?;
    init_templates()?;

    let mut names = Vec::new();
    if dir.exists() {
        for entry in std::fs::read_dir(&dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().is_some_and(|ext| ext == "typ") {
                if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                    names.push(stem.to_string());
                }
            }
        }
    }
    names.sort();
    Ok(names)
}

/// 解析模板路径：先查用户模板目录，再查内置
fn resolve_template(template: &str) -> Result<(PathBuf, String)> {
    init_templates()?;
    let dir = templates_dir()?;

    // 模板名（不带 .typ 后缀）
    let name = template.strip_suffix(".typ").unwrap_or(template);
    let file_name = format!("{}.typ", name);
    let path = dir.join(&file_name);

    if path.exists() {
        let content = std::fs::read_to_string(&path)?;
        return Ok((dir, content));
    }

    // 如果是绝对路径
    let abs_path = Path::new(template);
    if abs_path.exists() {
        let content = std::fs::read_to_string(abs_path)?;
        let parent = abs_path.parent().unwrap_or(Path::new(".")).to_path_buf();
        return Ok((parent, content));
    }

    Err(anyhow::anyhow!(
        "模板 '{}' 不存在。可用模板: {:?}\n模板目录: {}",
        template,
        list_templates().unwrap_or_default(),
        dir.display()
    ))
}

/// 导出上下文：携带图片等资源路径
pub struct ExportContext {
    /// 图片本地路径列表（已下载到临时目录）
    pub image_paths: Vec<PathBuf>,
    /// 资源根目录（图片所在的临时目录）
    pub resource_dir: Option<PathBuf>,
}

impl Default for ExportContext {
    fn default() -> Self {
        Self {
            image_paths: Vec::new(),
            resource_dir: None,
        }
    }
}

/// 根据笔记生成 Typst 文档源码（使用模板）
fn note_to_typst(note: &Note, template_content: &str, ctx: &ExportContext) -> String {
    let title = note.title.as_deref().unwrap_or("未命名笔记");
    let date_str = note.created_at.as_deref().unwrap_or("");
    let note_type = note.note_type.to_string();

    let tags_array = if note.tags.is_empty() {
        "()".to_string()
    } else {
        let items: Vec<String> = note
            .tags
            .iter()
            .map(|t| format!("\"{}\"", t.name.replace('"', "\\\"")))
            .collect();
        format!("({},)", items.join(", "))
    };

    // 图片路径数组（注意尾部逗号，确保单元素也是数组）
    let images_array = if ctx.image_paths.is_empty() {
        "()".to_string()
    } else {
        let items: Vec<String> = ctx
            .image_paths
            .iter()
            .map(|p| format!("\"{}\"", p.file_name().unwrap_or_default().to_string_lossy()))
            .collect();
        format!("({},)", items.join(", "))
    };

    let mut body = match &note.content {
        Some(content) => markdown_to_typst(content),
        None => String::new(),
    };

    // 链接笔记：追加网页摘要
    if let Some(wp) = &note.web_page {
        if let Some(url) = &wp.url {
            body.push_str(&format!(
                "\n#v(1em)\n#line(length: 100%, stroke: 0.5pt + rgb(\"cccccc\"))\n#v(0.5em)\n#text(size: 9pt, fill: rgb(\"888888\"))[来源: #link(\"{}\")[#underline[{}]]]\n",
                url, url
            ));
        }
        if let Some(excerpt) = &wp.excerpt {
            body.push_str(&format!("\n== AI 摘要\n{}\n", markdown_to_typst(excerpt)));
        }
    }

    // 模板内容 + 调用模板函数
    format!(
        "{template}\n\n#show: note.with(\n  title: \"{title}\",\n  date: \"{date}\",\n  tags: {tags},\n  note-type: \"{note_type}\",\n  images: {images},\n)\n\n{body}",
        template = template_content,
        title = title.replace('"', "\\\""),
        date = date_str,
        tags = tags_array,
        note_type = note_type,
        images = images_array,
        body = body,
    )
}

/// 编译笔记为 Typst 文档
fn compile_note(note: &Note, template: &str, ctx: &ExportContext) -> Result<PagedDocument> {
    let (template_dir, template_content) = resolve_template(template)?;
    let typst_source = note_to_typst(note, &template_content, ctx);

    // 资源目录优先（有图片时），否则用模板目录
    let root = ctx
        .resource_dir
        .as_ref()
        .unwrap_or(&template_dir)
        .to_string_lossy()
        .to_string();

    let world = TypstWrapperWorld::new(root, typst_source);

    typst::compile(&world)
        .output
        .map_err(|diagnostics| {
            let messages: Vec<String> = diagnostics
                .iter()
                .map(|d| d.message.to_string())
                .collect();
            anyhow::anyhow!("Typst 编译错误: {}", messages.join("; "))
        })
}

/// 将笔记导出为 PDF
pub fn export_note_to_pdf(
    note: &Note,
    output_path: &str,
    template: &str,
    ctx: &ExportContext,
) -> Result<()> {
    let document = compile_note(note, template, ctx)?;

    let pdf = typst_pdf::pdf(&document, &PdfOptions::default())
        .map_err(|diagnostics| {
            let messages: Vec<String> = diagnostics
                .iter()
                .map(|d| d.message.to_string())
                .collect();
            anyhow::anyhow!("PDF 导出错误: {}", messages.join("; "))
        })?;

    std::fs::write(output_path, pdf)?;
    Ok(())
}

/// 将笔记导出为 PNG 图片（所有页面纵向拼接）
pub fn export_note_to_png(
    note: &Note,
    output_path: &str,
    template: &str,
    ctx: &ExportContext,
) -> Result<()> {
    use typst::layout::Abs;
    use typst::visualize::Color;

    let document = compile_note(note, template, ctx)?;

    let pixmap = typst_render::render_merged(
        &document,
        2.0,
        Abs::pt(8.0),
        Some(Color::WHITE),
    );

    pixmap
        .save_png(output_path)
        .map_err(|e| anyhow::anyhow!("PNG 保存失败: {}", e))?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_markdown_headings() {
        let md = "# Title\n## Sub\n### Sub2";
        let typst = markdown_to_typst(md);
        assert!(typst.contains("= Title"));
        assert!(typst.contains("== Sub"));
        assert!(typst.contains("=== Sub2"));
    }

    #[test]
    fn test_markdown_bold_italic() {
        assert_eq!(convert_inline("**bold**"), "*bold*");
        assert_eq!(convert_inline("*italic*"), "_italic_");
    }

    #[test]
    fn test_markdown_code_block() {
        let md = "```rust\nfn main() {}\n```";
        let typst = markdown_to_typst(md);
        assert!(typst.contains("raw(block: true"));
        assert!(typst.contains("fn main()"));
    }

    #[test]
    fn test_markdown_link() {
        let result = convert_inline("[text](https://example.com)");
        assert!(result.contains("#link(\"https://example.com\")[text]"));
    }

    #[test]
    fn test_markdown_list() {
        let md = "- item1\n- item2";
        let typst = markdown_to_typst(md);
        assert!(typst.contains("- item1"));
        assert!(typst.contains("- item2"));
    }

    #[test]
    fn test_markdown_ordered_list() {
        let md = "1. first\n2. second";
        let typst = markdown_to_typst(md);
        assert!(typst.contains("+ first"));
        assert!(typst.contains("+ second"));
    }

    #[test]
    fn test_escape_special_chars() {
        assert_eq!(convert_inline("#hashtag"), "\\#hashtag");
        assert_eq!(convert_inline("email@test"), "email\\@test");
    }
}
