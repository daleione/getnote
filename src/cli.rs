//! CLI 命令定义
//!
//! 使用 clap derive 宏定义全部命令层级，对标 `gh`、`cargo` 等 CLI 设计。

use clap::{Parser, Subcommand, ValueEnum};

/// GetNote - Get笔记命令行工具
///
/// 个人笔记与知识管理，支持文本/链接/图片笔记、语义搜索、知识库管理。
#[derive(Parser)]
#[command(name = "getnote", version, about, long_about = None)]
#[command(propagate_version = true)]
pub struct Cli {
    /// 输出格式（table / json / plain）
    #[arg(long, global = true, default_value = "table", env = "GETNOTE_OUTPUT")]
    pub output: OutputFormat,

    /// 禁用彩色输出
    #[arg(long, global = true, env = "NO_COLOR")]
    pub no_color: bool,

    #[command(subcommand)]
    pub command: Commands,
}

/// 输出格式
#[derive(Debug, Clone, ValueEnum)]
pub enum OutputFormat {
    /// 表格格式（默认，人类可读）
    Table,
    /// JSON 格式（便于管道处理）
    Json,
    /// 纯文本格式（适合脚本）
    Plain,
}

/// 顶层命令
#[derive(Subcommand)]
pub enum Commands {
    /// 笔记管理：创建、查看、更新、删除
    #[command(alias = "n")]
    Note {
        #[command(subcommand)]
        action: NoteCommands,
    },

    /// 语义搜索笔记
    #[command(alias = "s")]
    Search {
        /// 搜索关键词
        query: String,

        /// 返回结果数量（1-10）
        #[arg(short = 'k', long, default_value = "3")]
        top_k: u32,

        /// 限定在指定知识库内搜索
        #[arg(long)]
        topic_id: Option<String>,
    },

    /// 知识库管理
    #[command(alias = "kb")]
    Knowledge {
        #[command(subcommand)]
        action: KnowledgeCommands,
    },

    /// 标签管理
    #[command(alias = "t")]
    Tag {
        #[command(subcommand)]
        action: TagCommands,
    },

    /// 认证与配置管理
    Auth {
        #[command(subcommand)]
        action: AuthCommands,
    },
}

/// 笔记子命令
#[derive(Subcommand)]
pub enum NoteCommands {
    /// 创建文本笔记
    #[command(alias = "c")]
    Create {
        /// 笔记内容（也可从 stdin 读取）
        content: Option<String>,

        /// 笔记标题
        #[arg(short, long)]
        title: Option<String>,

        /// 标签（可多次指定：--tag 工作 --tag 重要）
        #[arg(short = 'T', long = "tag")]
        tags: Vec<String>,

        /// 父笔记 ID（创建子笔记）
        #[arg(long)]
        parent_id: Option<String>,
    },

    /// 保存链接笔记（异步处理，自动抓取并生成摘要）
    Link {
        /// 链接 URL
        url: String,

        /// 笔记标题
        #[arg(short, long)]
        title: Option<String>,

        /// 描述内容
        #[arg(short, long)]
        content: Option<String>,

        /// 标签
        #[arg(short = 'T', long = "tag")]
        tags: Vec<String>,

        /// 不等待异步任务完成，立即返回 task_id
        #[arg(long)]
        no_wait: bool,
    },

    /// 保存图片笔记（异步处理，OCR + AI 分析）
    Image {
        /// 图片文件路径（支持多个）
        #[arg(required = true)]
        files: Vec<String>,

        /// 描述内容
        #[arg(short, long)]
        content: Option<String>,

        /// 标签
        #[arg(short = 'T', long = "tag")]
        tags: Vec<String>,

        /// 不等待异步任务完成
        #[arg(long)]
        no_wait: bool,
    },

    /// 浏览笔记列表
    #[command(alias = "ls")]
    List {
        /// 分页游标（首次不填或填 0）
        #[arg(long, default_value = "0")]
        cursor: String,

        /// 自动翻页的最大页数
        #[arg(short = 'n', long, default_value = "1")]
        pages: u32,
    },

    /// 查看笔记详情
    #[command(alias = "show")]
    Detail {
        /// 笔记 ID
        id: String,

        /// 返回原图链接（默认返回缩略图）
        #[arg(long)]
        original_images: bool,
    },

    /// 更新笔记（仅支持纯文本笔记）
    Update {
        /// 笔记 ID
        id: String,

        /// 新标题
        #[arg(short, long)]
        title: Option<String>,

        /// 新内容（也可从 stdin 读取）
        #[arg(short, long)]
        content: Option<String>,

        /// 替换标签（可多次指定）
        #[arg(short = 'T', long = "tag")]
        tags: Vec<String>,
    },

    /// 删除笔记（移入回收站）
    #[command(alias = "rm")]
    Delete {
        /// 笔记 ID
        id: String,

        /// 跳过确认提示
        #[arg(short = 'y', long)]
        yes: bool,
    },

    /// 查询异步任务状态
    Task {
        /// 任务 ID
        task_id: String,

        /// 持续轮询直到完成
        #[arg(short, long)]
        wait: bool,
    },

    /// 导出笔记为 PDF 或 PNG（根据文件后缀自动选择）
    #[command(alias = "pdf")]
    Export {
        /// 笔记 ID
        id: String,

        /// 输出文件路径（支持 .pdf / .png，默认: note_<id>.pdf）
        #[arg(short = 'O', long = "out")]
        out: Option<String>,

        /// 模板名称（默认: default，可用: default, minimal 等）
        #[arg(short = 't', long, default_value = "default")]
        template: String,
    },

    /// 列出可用导出模板
    #[command(alias = "tpl")]
    Templates,
}

/// 知识库子命令
#[derive(Subcommand)]
pub enum KnowledgeCommands {
    /// 我的知识库列表
    #[command(alias = "ls")]
    List {
        /// 页码
        #[arg(short, long, default_value = "1")]
        page: u32,

        /// 显示订阅的知识库（而非我创建的）
        #[arg(long)]
        subscribed: bool,
    },

    /// 创建知识库
    Create {
        /// 知识库名称
        name: String,

        /// 描述
        #[arg(short, long)]
        description: Option<String>,
    },

    /// 知识库内的笔记列表
    Notes {
        /// 知识库 ID
        topic_id: String,

        /// 页码
        #[arg(short, long, default_value = "1")]
        page: u32,
    },

    /// 添加笔记到知识库（最多 20 个）
    Add {
        /// 知识库 ID
        topic_id: String,

        /// 笔记 ID（可多个）
        #[arg(required = true)]
        note_ids: Vec<String>,
    },

    /// 从知识库移除笔记
    Remove {
        /// 知识库 ID
        topic_id: String,

        /// 笔记 ID（可多个）
        #[arg(required = true)]
        note_ids: Vec<String>,
    },

    /// 查看知识库内的博主列表
    Bloggers {
        /// 知识库 ID
        topic_id: String,

        /// 页码
        #[arg(short, long, default_value = "1")]
        page: u32,
    },

    /// 查看博主内容列表
    BloggerContents {
        /// 知识库 ID
        topic_id: String,

        /// 博主订阅 ID（follow_id）
        follow_id: String,

        /// 页码
        #[arg(short, long, default_value = "1")]
        page: u32,
    },

    /// 查看博主内容详情
    BloggerDetail {
        /// 知识库 ID
        topic_id: String,

        /// 内容 ID（post_id_alias）
        post_id: String,
    },

    /// 查看直播列表
    Lives {
        /// 知识库 ID
        topic_id: String,

        /// 页码
        #[arg(short, long, default_value = "1")]
        page: u32,
    },

    /// 查看直播详情
    LiveDetail {
        /// 知识库 ID
        topic_id: String,

        /// 直播 ID
        live_id: String,
    },
}

/// 标签子命令
#[derive(Subcommand)]
pub enum TagCommands {
    /// 为笔记添加标签
    Add {
        /// 笔记 ID
        note_id: String,

        /// 标签名称（可多个）
        #[arg(required = true)]
        tags: Vec<String>,
    },

    /// 删除笔记标签（不可删除系统标签）
    Delete {
        /// 笔记 ID
        note_id: String,

        /// 标签 ID
        tag_id: String,
    },
}

/// 认证子命令
#[derive(Clone, Subcommand)]
pub enum AuthCommands {
    /// 使用 OAuth Device Flow 登录
    Login,

    /// 查看当前认证状态
    Status,

    /// 清除本地凭证
    Logout,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_note_create() {
        let cli = Cli::try_parse_from(["getnote", "note", "create", "hello world"]).unwrap();
        match cli.command {
            Commands::Note {
                action: NoteCommands::Create { content, .. },
            } => {
                assert_eq!(content.as_deref(), Some("hello world"));
            }
            _ => panic!("期望 Note Create 命令"),
        }
    }

    #[test]
    fn test_parse_note_create_with_options() {
        let cli = Cli::try_parse_from([
            "getnote",
            "note",
            "create",
            "--title",
            "标题",
            "--tag",
            "工作",
            "--tag",
            "重要",
            "内容",
        ])
        .unwrap();
        match cli.command {
            Commands::Note {
                action:
                    NoteCommands::Create {
                        title, tags, content, ..
                    },
            } => {
                assert_eq!(title.as_deref(), Some("标题"));
                assert_eq!(tags, vec!["工作", "重要"]);
                assert_eq!(content.as_deref(), Some("内容"));
            }
            _ => panic!("期望 Note Create 命令"),
        }
    }

    #[test]
    fn test_parse_note_alias() {
        let cli = Cli::try_parse_from(["getnote", "n", "ls"]).unwrap();
        assert!(matches!(
            cli.command,
            Commands::Note {
                action: NoteCommands::List { .. }
            }
        ));
    }

    #[test]
    fn test_parse_search() {
        let cli = Cli::try_parse_from(["getnote", "search", "大模型", "-k", "5"]).unwrap();
        match cli.command {
            Commands::Search { query, top_k, .. } => {
                assert_eq!(query, "大模型");
                assert_eq!(top_k, 5);
            }
            _ => panic!("期望 Search 命令"),
        }
    }

    #[test]
    fn test_parse_search_alias() {
        let cli = Cli::try_parse_from(["getnote", "s", "关键词"]).unwrap();
        assert!(matches!(cli.command, Commands::Search { .. }));
    }

    #[test]
    fn test_parse_knowledge_alias() {
        let cli = Cli::try_parse_from(["getnote", "kb", "list"]).unwrap();
        assert!(matches!(
            cli.command,
            Commands::Knowledge {
                action: KnowledgeCommands::List { .. }
            }
        ));
    }

    #[test]
    fn test_parse_note_link() {
        let cli =
            Cli::try_parse_from(["getnote", "note", "link", "https://example.com", "--no-wait"])
                .unwrap();
        match cli.command {
            Commands::Note {
                action: NoteCommands::Link { url, no_wait, .. },
            } => {
                assert_eq!(url, "https://example.com");
                assert!(no_wait);
            }
            _ => panic!("期望 Note Link 命令"),
        }
    }

    #[test]
    fn test_parse_note_delete() {
        let cli = Cli::try_parse_from(["getnote", "note", "rm", "123", "-y"]).unwrap();
        match cli.command {
            Commands::Note {
                action: NoteCommands::Delete { id, yes },
            } => {
                assert_eq!(id, "123");
                assert!(yes);
            }
            _ => panic!("期望 Note Delete 命令"),
        }
    }

    #[test]
    fn test_parse_tag_add() {
        let cli =
            Cli::try_parse_from(["getnote", "tag", "add", "123", "工作", "重要"]).unwrap();
        match cli.command {
            Commands::Tag {
                action: TagCommands::Add { note_id, tags },
            } => {
                assert_eq!(note_id, "123");
                assert_eq!(tags, vec!["工作", "重要"]);
            }
            _ => panic!("期望 Tag Add 命令"),
        }
    }

    #[test]
    fn test_parse_auth_login() {
        let cli = Cli::try_parse_from(["getnote", "auth", "login"]).unwrap();
        assert!(matches!(
            cli.command,
            Commands::Auth {
                action: AuthCommands::Login
            }
        ));
    }

    #[test]
    fn test_parse_output_format() {
        let cli =
            Cli::try_parse_from(["getnote", "--output", "json", "note", "list"]).unwrap();
        assert!(matches!(cli.output, OutputFormat::Json));
    }

    #[test]
    fn test_parse_kb_add() {
        let cli =
            Cli::try_parse_from(["getnote", "kb", "add", "topic1", "note1", "note2"]).unwrap();
        match cli.command {
            Commands::Knowledge {
                action:
                    KnowledgeCommands::Add {
                        topic_id, note_ids, ..
                    },
            } => {
                assert_eq!(topic_id, "topic1");
                assert_eq!(note_ids, vec!["note1", "note2"]);
            }
            _ => panic!("期望 Knowledge Add 命令"),
        }
    }

    #[test]
    fn test_parse_note_image() {
        let cli = Cli::try_parse_from([
            "getnote",
            "note",
            "image",
            "a.jpg",
            "b.png",
            "--content",
            "描述",
        ])
        .unwrap();
        match cli.command {
            Commands::Note {
                action: NoteCommands::Image { files, content, .. },
            } => {
                assert_eq!(files, vec!["a.jpg", "b.png"]);
                assert_eq!(content.as_deref(), Some("描述"));
            }
            _ => panic!("期望 Note Image 命令"),
        }
    }
}
