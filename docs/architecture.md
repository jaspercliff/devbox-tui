# 架构说明（Architecture）

`xdeck` 采用 **Rust + Ratatui + Tokio** 的单向异步消息架构（TEA / Action-Event 模式），所有网络、Docker API、Git CLI、GitHub CLI（`gh`）与端口扫描均在后台异步任务执行，确保 UI 主渲染线程零阻塞。

## 1. 核心事件循环

进入事件循环前，[src/main.rs](../src/main.rs) 先识别交互式 rebase 使用的隐藏编辑器模式（`--git-editor sequence|message`），再由 [src/cli.rs](../src/cli.rs) 解析顶层命令（模块直达、`update`、`api`，见 [命令行](cli.md)）。启动 TUI 前会通过 [src/storage.rs](../src/storage.rs) 对 `~/.xdeck` 获取单实例文件锁，第二个实例会直接提示并退出；随后初始化主题、panic hook 与终端，并派生一次后台版本检查任务。

事件循环通过 `tokio::select!` 并发监听三类事件：

1. **Tick 定时器**（默认 `250ms`，可在 `config.json` 配置）：驱动 Toast 过期、Todo 提醒检查、自动归档与会话定时持久化。
2. **终端输入流**（`crossterm::event::EventStream`）：处理 `Event::Key`（仅响应 `Press`）与 `Event::Mouse`（单击/双击/拖拽）。
3. **后台 `Action` 通道**（`mpsc::UnboundedReceiver<Action>`）：接收各异步任务回传的状态更新，并在执行 `docker exec -it` 或打开外部编辑器时挂起/恢复终端；SSH 交互式会话改为在 TUI 内部通过 `portable-pty` 常驻运行，不再挂起终端。每轮循环会一次性排空队列里已积累的 Action 后只渲染一帧，避免日志/终端输出突发时逐条重绘。

高频输出在源头做合并与限流：Docker 日志每 50ms 或满 200 行批量发送（`LogLines` / `ComposeLogLines`），SSH PTY 输出经有界队列与 8ms 合并窗口转发（待发送缓冲上限 64KB），既保证小段输出及时送达，又避免慢 UI 导致内存无界增长。

## 2. 目录结构

```text
src/
├── main.rs            # 入口、事件循环、ExecShell / OpenCode 终端挂起/恢复
├── cli.rs             # 顶层 CLI 参数解析（模块直达 / update / api / 隐藏 Git 编辑器）
├── app.rs             # 全局 App Shell：Bufferline、Lualine、:命令模式、Help、Toast
├── action.rs          # 全局 Action 枚举与各模块子 Action
├── telescope.rs       # Ctrl+P 全局模糊搜索浮窗（收集跨模块候选并跳转）
├── click.rs           # 每帧注册的鼠标点击区域与双击检测（ClickTracker）
├── config.rs          # ~/.xdeck/config.json 加载、全局 keymap 覆盖与环境变量覆盖
├── session.rs         # ~/.xdeck/session.json 会话状态保存与恢复
├── storage.rs         # 原子写入（唯一临时文件 + fsync + 0600）、状态目录 0700、单实例锁
├── theme.rs           # TokyoNight Dark/Light 主题与 VimMode 状态色
├── tui.rs             # Raw mode / AlternateScreen / Panic Hook 管理
├── update.rs          # 启动版本检查、`x update` 下载、SHA-256 与 Ed25519 签名校验
├── external_edit.rs   # 多行草稿外部编辑：临时文件暂存、文件变更轮询、文本规范化（供 HTTP / Utils / Git / GitHub 复用）
├── ocgen/             # `x api sync`：OpenAPI 解析、源码索引与 OpenCollection 生成
└── modules/
    ├── mod.rs         # Module trait 定义
    ├── ai/            # AI CLI 子进程封装（命令模板可配置，默认 `opencode run --format json`）、prompt 构造与输出清洗
    ├── todo/          # Todo 列表、看板、提醒与归档、Git 联动（归档下方独立仓库集合分组 / 分支名生成 / AI 分支名）
    ├── docker/        # Bollard 容器/镜像/网络/卷/Stats/Exec、Compose 项目、文件浏览器（tar）、context/远程后端
    ├── http/          # Reqwest 客户端、OpenCollection YAML 工作区（含父目录聚合）、目录树、多环境
    ├── git/           # 异步 git CLI、两栏/三栏 Diff 对比、目录分组、分页高亮、行级暂存、blame、图形 log、交互式 rebase、多仓库/worktree、Stash、冲突解决
    ├── github/        # 异步 `gh` CLI 封装、Pulls / Issues / Actions 列表与详情、贡献热力图（GraphQL）、确认/输入/日志弹窗、子视图与过滤
    ├── utils/         # JSON、Base64、LCS Diff、JWT、KillPort
    └── ssh/           # ~/.ssh/config 主机发现、主机集合、内嵌 PTY 终端、远程命令、本地端口转发、双栏文件传输
```

## 3. 模块抽象（`Module` Trait）

每个工作区均实现 [src/modules/mod.rs](../src/modules/mod.rs) 中的 `Module` trait：

- `handle_key` / `handle_mouse` / `handle_click`：处理键盘与命中区域点击。
- `update`：消费属于自己的 `Action`，触发后台 `tokio::spawn`。
- `render`：绘制界面并在渲染过程中向 `click::add` 注册本帧的可点击区域（后注册的上层浮窗自动优先命中）。
- `vim_mode` / `status_context` / `handle_command`：向底部 Lualine 汇报当前模式与上下文，并支持 `:` 命令行扩展。
