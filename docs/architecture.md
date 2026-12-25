# 架构说明（Architecture）

`devbox-tui` 采用 **Rust + Ratatui + Tokio** 的单向异步消息架构（TEA / Action-Event 模式），所有网络、Docker API、Git CLI 与端口扫描均在后台异步任务执行，确保 UI 主渲染线程零阻塞。

## 1. 核心事件循环

入口位于 [src/main.rs](file:///Users/jasper/code/temp/x/src/main.rs)，通过 `tokio::select!` 并发监听三类事件：

1. **Tick 定时器**（默认 `250ms`，可在 `config.json` 配置）：驱动 Toast 过期、Todo 提醒检查、自动归档与会话定时持久化。
2. **终端输入流**（`crossterm::event::EventStream`）：处理 `Event::Key`（仅响应 `Press`）与 `Event::Mouse`（单击/双击/拖拽）。
3. **后台 `Action` 通道**（`mpsc::UnboundedReceiver<Action>`）：接收各异步任务回传的状态更新，并在执行 `docker exec -it` 时挂起/恢复终端。

## 2. 目录结构

```text
src/
├── main.rs            # CLI 参数解析、事件循环、ExecShell 终端挂起/恢复
├── app.rs             # 全局 App Shell：Bufferline、Lualine、:命令模式、Help、Toast
├── action.rs          # 全局 Action 枚举与各模块子 Action
├── telescope.rs       # Ctrl+P 全局模糊搜索浮窗
├── click.rs           # 每帧注册的鼠标点击区域与双击检测（ClickTracker）
├── config.rs          # ~/.devbox-tui/config.json 加载与环境变量覆盖
├── session.rs         # ~/.devbox-tui/session.json 会话状态保存与恢复
├── storage.rs         # 原子写入工具（temp file + rename）
├── theme.rs           # TokyoNight Dark/Light 主题与 VimMode 状态色
├── tui.rs             # Raw mode / AlternateScreen / Panic Hook 管理
└── modules/
    ├── mod.rs         # Module trait 定义
    ├── todo/          # Todo 列表、看板、提醒与归档
    ├── docker/        # Bollard Docker 容器/Compose/镜像/网络/卷/Stats/Exec
    ├── http/          # Reqwest 客户端、Collections 目录树、多环境、导入导出
    ├── git/           # 异步 git CLI、Diff 分页高亮、Stash、冲突解决
    └── utils/         # JSON、Base64、LCS Diff、JWT、KillPort
```

## 3. 模块抽象（`Module` Trait）

每个工作区均实现 [src/modules/mod.rs](file:///Users/jasper/code/temp/x/src/modules/mod.rs) 中的 `Module` trait：

- `handle_key` / `handle_mouse` / `handle_click`：处理键盘与命中区域点击。
- `update`：消费属于自己的 `Action`，触发后台 `tokio::spawn`。
- `render`：绘制界面并在渲染过程中向 `click::add` 注册本帧的可点击区域（后注册的上层浮窗自动优先命中）。
- `vim_mode` / `status_context` / `handle_command`：向底部 Lualine 汇报当前模式与上下文，并支持 `:` 命令行扩展。
