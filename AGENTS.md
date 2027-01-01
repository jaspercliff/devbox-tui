# AGENTS.md

`xdeck`：Rust（edition 2024，stable 1.88+）TUI 工作台，ratatui 0.29 + crossterm 0.28 + tokio 1（current_thread）。保持轻量：release 单文件约 2.5 MB、常驻内存约 9 MB。

## 架构约束
- 单向 Action-Event：`src/main.rs` 用 `tokio::select!` 监听 250ms tick、终端事件与 `Action` 通道；各模块实现 `src/modules/mod.rs` 的 `Module` trait，只消费自己的 `Action` 并经 `tx` 回传。
- 网络、Docker API、Git CLI、端口扫描一律 `tokio::spawn` 到后台，禁止阻塞 UI 渲染线程。
- 鼠标命中区在 `render` 中通过 `click::add` 注册（后注册优先），点击行为放 `handle_click`。
- 状态持久化统一调用 `src/storage.rs::write_atomic`（temp + rename）。
- 新增交互同步更新 `docs/modules/*.md`、`docs/keybindings.md` 与应用内帮助。

## 编码约定
- 外部失败返回 `Result`（`anyhow`），生产路径避免无依据 `unwrap`；不为绕过借用检查无差别 `clone`。
- 字符串与魔法值提取为常量（模块惯例放 `constants.rs`）；新增依赖先核查现有实现。
- 提交信息遵循 Conventional Commits，一个 PR 只做一件事；禁止提交 `target/`、本地配置或凭据，新增行为需有测试或说明为何不适用。

## 验证（提交前）
```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
```
CI（`.github/workflows/ci.yml`）运行 Clippy 与测试；以上命令来自项目配置，本次未执行。

结构说明见 `CONTRIBUTING.md`、`docs/architecture.md`、`docs/development.md`。
