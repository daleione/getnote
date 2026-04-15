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
const FONT_NEWCM_MATH: &[u8] = include_bytes!("../fonts/NewCMMath-Book.otf");

/// 加载内嵌字体
fn load_fonts() -> Vec<Font> {
    let font_data: &[&[u8]] = &[
        FONT_LXGW_REGULAR,
        FONT_LXGW_BOLD,
        FONT_DEJAVU_MONO,
        FONT_NOTO_EMOJI,
        FONT_NEWCM_MATH,
    ];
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

        // 使用 typst.toml 作为完整性标记，避免因上次下载中断留下的空目录而跳过重试
        if path.join("typst.toml").exists() {
            return Ok(path);
        }
        if path.exists() {
            let _ = std::fs::remove_dir_all(&path);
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

/// 内置默认模板
const DEFAULT_TEMPLATE: &str = include_str!("../templates/default.typ");
/// 内置极简模板
const MINIMAL_TEMPLATE: &str = include_str!("../templates/minimal.typ");
/// 内置手机模板
const MOBILE_TEMPLATE: &str = include_str!("../templates/mobile.typ");

/// 列出内置模板名
pub fn list_templates() -> Result<Vec<String>> {
    Ok(vec![
        "default".to_string(),
        "minimal".to_string(),
        "mobile".to_string(),
    ])
}

/// 解析模板：按名称返回内置模板；若是 .typ 文件路径则从当前目录读取。
/// 不再使用任何用户配置目录。
fn resolve_template(template: &str) -> Result<String> {
    let name = template.strip_suffix(".typ").unwrap_or(template);
    match name {
        "default" => return Ok(DEFAULT_TEMPLATE.to_string()),
        "minimal" => return Ok(MINIMAL_TEMPLATE.to_string()),
        "mobile" => return Ok(MOBILE_TEMPLATE.to_string()),
        _ => {}
    }

    let path = Path::new(template);
    if path.exists() {
        return Ok(std::fs::read_to_string(path)?);
    }

    Err(anyhow::anyhow!(
        "模板 '{}' 不存在。内置模板: {:?}，或传入 .typ 文件路径",
        template,
        list_templates().unwrap_or_default()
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

/// 把 LaTeX 风格的数学定界符 `\(...\)` / `\[...\]` 转成 cmarker 识别的
/// `$...$` / `$$...$$`。AI 生成的笔记常用这种写法。
fn normalize_math_delimiters(input: &str) -> String {
    // 匹配的字节都是 ASCII（`\`, `(`, `)`, `[`, `]`），UTF-8 续字节最高位为 1，
    // 不会与之冲突，所以按字节扫描是安全的；非匹配字节原样拷贝以保留多字节字符。
    let bytes = input.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            match bytes[i + 1] {
                b'(' | b')' => { out.push(b'$'); i += 2; continue; }
                b'[' | b']' => { out.extend_from_slice(b"$$"); i += 2; continue; }
                _ => {}
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}

/// 组装笔记的完整 Markdown 内容（含网页笔记的摘要尾部）
fn build_note_markdown(note: &Note) -> String {
    let mut md = note.content.clone().unwrap_or_default();

    if let Some(wp) = &note.web_page {
        if let Some(url) = &wp.url {
            md.push_str(&format!("\n\n---\n\n来源: [{}]({})\n", url, url));
        }
        if let Some(excerpt) = &wp.excerpt {
            md.push_str(&format!("\n\n## AI 摘要\n\n{}\n", excerpt));
        }
    }
    normalize_math_delimiters(&md)
}

/// 生成调用模板的 Typst 文档源码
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

    format!(
        r#"#import "@preview/cmarker:0.1.8"
#import "@preview/mitex:0.2.6": mitex

{template}

#show: note.with(
  title: "{title}",
  date: "{date}",
  tags: {tags},
  note-type: "{note_type}",
  images: {images},
)

#cmarker.render(
  read("note.md"),
  math: mitex,
  scope: (image: (source, alt: none, format: auto) => image(source, alt: alt, format: format)),
)
"#,
        template = template_content,
        title = title.replace('"', "\\\""),
        date = date_str,
        tags = tags_array,
        note_type = note_type,
        images = images_array,
    )
}

/// 编译笔记为 Typst 文档
fn compile_note(note: &Note, template: &str, ctx: &ExportContext) -> Result<PagedDocument> {
    let template_content = resolve_template(template)?;
    let typst_source = note_to_typst(note, &template_content, ctx);

    // 把 markdown 写到资源目录，让 Typst `read("note.md")` 读取。
    // 没有图片资源时，临时建一个目录承载这个文件。
    let (root_path, _tmp_dir) = match ctx.resource_dir.as_ref() {
        Some(dir) => (dir.clone(), None),
        None => {
            let tmp = tempfile::tempdir()?;
            (tmp.path().to_path_buf(), Some(tmp))
        }
    };
    std::fs::write(root_path.join("note.md"), build_note_markdown(note))?;

    let root = root_path.to_string_lossy().to_string();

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

