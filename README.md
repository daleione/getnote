# GetNote CLI

Get笔记命令行工具 — 在终端管理你的笔记、知识库和语义搜索。

基于 [Get笔记开放平台](https://openapi.biji.com) API 构建，使用 Rust 编写。

## 安装

```bash
# 从源码构建
git clone https://github.com/daleione/getnote.git
cd getnote
cargo install --path .
```

需要 Rust 1.85+（edition 2024）。

## 快速开始

```bash
# 1. 登录授权
getnote auth login

# 2. 创建一条笔记
getnote note create "第一条命令行笔记"

# 3. 查看笔记列表
getnote note list

# 4. 搜索笔记
getnote search "关键词"
```

## 命令一览

| 命令 | 别名 | 说明 |
|------|------|------|
| `getnote note create` | `n c` | 创建纯文本笔记 |
| `getnote note link` | `n link` | 保存链接（自动抓取 + AI 摘要） |
| `getnote note image` | `n image` | 保存图片（OCR + AI 分析） |
| `getnote note list` | `n ls` | 浏览笔记列表 |
| `getnote note detail` | `n show` | 查看笔记详情 |
| `getnote note update` | | 更新笔记内容 |
| `getnote note delete` | `n rm` | 删除笔记 |
| `getnote search` | `s` | 语义搜索 |
| `getnote knowledge list` | `kb ls` | 知识库列表 |
| `getnote knowledge create` | `kb create` | 创建知识库 |
| `getnote tag add` | `t add` | 添加标签 |
| `getnote tag delete` | `t delete` | 删除标签 |
| `getnote auth login` | | OAuth 登录 |
| `getnote auth status` | | 查看认证状态 |
| `getnote auth logout` | | 清除本地凭证 |

## 使用示例

### 笔记管理

```bash
# 创建笔记
getnote note create "今天学到了 Rust 的 trait object"
getnote note create --title "周会纪要" --tag 工作 --tag 重要 "内容..."

# 从 stdin 创建（支持管道）
echo "快速想法" | getnote note create
cat article.md | getnote note create --title "文章草稿"

# 保存链接（异步处理，自动等待完成）
getnote note link https://example.com/article
getnote note link https://example.com/article --no-wait  # 不等待

# 保存图片
getnote note image ./photo.jpg ./chart.png --content "设计图"

# 列表 & 翻页
getnote note list
getnote note list -n 3                    # 自动获取 3 页
getnote note list --cursor 189013336729   # 从指定游标翻页

# 查看详情
getnote note detail 1896830231705320746
getnote note show 1896830231705320746 --original-images

# 更新（仅纯文本笔记）
getnote note update 123456 --title "新标题" --content "新内容"

# 删除
getnote note rm 123456 -y                 # 跳过确认
```

### 语义搜索

```bash
getnote search "大模型 API"
getnote search "产品设计" -k 5            # 返回 5 条结果
getnote search "RAG" --topic-id abc123    # 在知识库内搜索
```

### 知识库

```bash
getnote kb list
getnote kb list --subscribed              # 订阅的知识库
getnote kb create "AI 学习" --description "AI 相关笔记"
getnote kb notes abc123                   # 知识库内的笔记
getnote kb add abc123 note1 note2         # 添加笔记到知识库
getnote kb remove abc123 note1            # 移除笔记
getnote kb bloggers abc123               # 博主列表
getnote kb lives abc123                  # 直播列表
```

### 标签

```bash
getnote tag add 123456 工作 重要 待办
getnote tag delete 123456 tag_789
```

## 输出格式

支持三种输出格式，通过 `--output` 或环境变量 `GETNOTE_OUTPUT` 控制：

```bash
getnote note list                         # 默认表格
getnote note list --output json           # JSON（适合管道处理）
getnote note list --output plain          # 纯文本（适合脚本）
getnote --no-color note list              # 禁用彩色

# 环境变量
export GETNOTE_OUTPUT=json
getnote note list                         # 始终输出 JSON
```

JSON 格式配合 `jq` 使用：

```bash
getnote note list --output json | jq '.notes[].title'
getnote search "关键词" --output json | jq '.results'
```

## 配置

### 认证方式

**推荐：OAuth Device Flow 登录**

```bash
getnote auth login
# 按提示在浏览器中完成授权，凭证自动保存
```

凭证保存在 `~/.config/getnote/config.json`（XDG 规范）。

**环境变量（优先级更高）**

```bash
export GETNOTE_API_KEY="gk_live_xxx"
export GETNOTE_CLIENT_ID="cli_xxx"
```

### 查看认证状态

```bash
getnote auth status
getnote auth status --output json
```

## 项目结构

```
src/
├── main.rs            # 入口
├── cli.rs             # 命令定义（clap derive）
├── config.rs          # 配置管理（XDG + 环境变量）
├── error.rs           # 结构化错误（thiserror）
├── output.rs          # 输出格式化（table / json / plain）
├── task_poller.rs     # 异步任务轮询（indicatif）
├── client/
│   ├── mod.rs         # GetNoteApi trait
│   ├── http.rs        # HTTP 实现（reqwest）
│   └── oss.rs         # 图片上传（阿里云 OSS）
├── models/            # 数据模型（serde）
│   ├── note.rs        # 笔记
│   ├── tag.rs         # 标签
│   ├── knowledge.rs   # 知识库 / 博主 / 直播
│   ├── search.rs      # 搜索
│   ├── task.rs        # 异步任务
│   ├── auth.rs        # OAuth
│   ├── image.rs       # 图片上传凭证
│   └── common.rs      # 通用响应 / 分页
└── commands/          # 命令实现
    ├── note.rs
    ├── search.rs
    ├── knowledge.rs
    ├── tag.rs
    └── auth.rs
```

## 开发

```bash
# 构建
cargo build

# 运行测试
cargo test

# 运行
cargo run -- note list
```

## License

MIT
