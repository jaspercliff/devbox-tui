# 参与贡献（Contributing）

感谢你愿意参与 `xdeck`！无论是提交 Bug、改进文档、提出新想法，还是直接写代码，都非常欢迎。

## 目录

- [行为准则](#行为准则)
- [报告问题](#报告问题)
- [提出功能建议](#提出功能建议)
- [提交代码](#提交代码)
- [开发环境](#开发环境)
- [代码结构](#代码结构)
- [提交规范](#提交规范)
- [Pull Request 检查清单](#pull-request-检查清单)

## 行为准则

请保持友善、尊重与建设性。讨论聚焦在问题和代码本身，不进行人身攻击、歧视或骚扰。维护者有权移除不符合这些要求的内容。

## 报告问题

在 [GitHub Issues](https://github.com/jaspercliff/xdeck/issues) 提交 Bug 时，请尽量包含：

- 操作系统与终端（例如 macOS 15 / iTerm2、Ubuntu 24.04 / kitty）
- 终端尺寸（如有界面错位）
- 复现步骤：按了哪些键、在哪个模块（`1`–`7`）
- 实际结果与期望结果
- 相关日志、错误信息或截图
- 涉及 Docker / Git / HTTP 时，说明对应的本机环境（Docker daemon 版本、请求目录格式等）

提交前请先搜索已有 Issue，避免重复。

## 提出功能建议

欢迎通过 Issue 描述你的使用场景和期望行为，而不仅仅是「加一个功能」。说明它解决什么问题、在现有七个模块（Todo / Docker / HTTP / Git / GitHub / Utils / SSH）中处于什么位置，会更容易被采纳。

## 提交代码

1. Fork 仓库并克隆到本地：

   ```bash
   git clone https://github.com/<你的用户名>/xdeck.git
   cd xdeck
   ```

2. 从 `main` 创建分支，分支名建议使用 `feat/...`、`fix/...`、`docs/...` 前缀：

   ```bash
   git checkout -b feat/my-feature
   ```

3. 完成修改，补充或更新测试与文档。
4. 本地通过格式检查、Clippy 与测试（见[开发环境](#开发环境)）。
5. 推送分支并向上游 `main` 发起 Pull Request。

## 开发环境

需要 Rust stable 工具链（edition 2024，建议 Rust 1.88+）以及本机可用的 `git`；Docker 模块需要可访问的 Docker daemon。

```bash
cargo fmt --all -- --check      # 格式检查（CI 同样执行）
cargo clippy --all-targets -- -D warnings   # 与 CI 一致，警告视为错误
cargo test --all-targets        # 单元测试
cargo build --release           # release 构建（约 2.5 MB）
cargo run --release             # 本地运行
```

CI（`.github/workflows/ci.yml`）会在每个 push / PR 上执行格式检查、Clippy（`-D warnings`）、全部测试（Ubuntu + macOS）、MSRV 1.88 检查与依赖漏洞审计，请确保本地同样通过。

更多使用说明与模块细节见 [README.md](README.md) 与 [docs/](docs/README.md)（含 [键位与命令手册](docs/keybindings.md)、[HTTP 进阶指南](docs/http-guide.md)、[架构说明](docs/architecture.md)）。

## 代码结构

```text
src/
├── main.rs        入口与事件循环（tokio current_thread 单线程运行时）
├── cli.rs         顶层 CLI 参数解析（模块直达 / update / api / 隐藏 Git 编辑器）与帮助文本
├── app.rs         标签页、全局键位、状态栏、帮助、Toast、会话读写
├── action.rs      全局与各模块 Action 枚举
├── click.rs       鼠标点击 / 双击命中区域跟踪
├── telescope.rs   Ctrl+P 全局模糊搜索浮窗
├── config.rs      配置加载（~/.xdeck/config.json）与环境变量覆盖
├── session.rs     会话恢复数据结构与持久化
├── storage.rs     数据路径与原子写入
├── theme.rs       TokyoNight 配色与公共样式
├── tui.rs         终端初始化 / 恢复、panic hook
├── update.rs      启动版本检查、`x update` 与 SHA-256 校验
└── modules/
    ├── todo/      集合侧栏 + 三列状态看板 + 归档 + 提醒 / 导出
    ├── docker/    容器 / 镜像 / 网络 / 卷 / Compose 项目 / Prune / 文件浏览器 / 后端连接
    ├── http/      请求构建、OpenCollection YAML 工作区（含父目录聚合）、环境、历史
    ├── git/       六视图、行级暂存 / blame、交互式 rebase、worktree / 多仓库、Stash / 冲突
    └── utils/     JSON / Base64 / Diff / JWT / KillPort
```

约定：

- 每个模块实现 `src/modules/mod.rs` 中的 `Module` trait（`handle_key` / `handle_mouse` / `handle_click` 等）。
- 网络、Docker API、Git CLI 与端口扫描放在后台异步任务中执行，通过 `Action` 通道回传，保持 UI 渲染线程不阻塞。
- 持久化数据统一使用 `storage.rs` 的原子写入工具。
- 新增交互请同步更新对应的 `docs/modules/*.md`、`docs/keybindings.md` 以及上下文帮助内容。

## 提交规范

Commit message 尽量采用 Conventional Commits 风格，保持简洁清晰：

```text
feat: 添加 xxx 功能
fix: 修复 xxx 问题
docs: 更新 xxx 文档
refactor: 重构 xxx
test: 补充 xxx 测试
chore: 调整构建 / CI / 依赖
```

一个 PR 尽量只做一件事，避免把无关改动混在一起。涉及界面变更时，建议附上截图。

## Pull Request 检查清单

- [ ] 已在本地通过 `cargo clippy --all-targets -- -D warnings` 和 `cargo test --all-targets`
- [ ] 新增行为有对应测试或说明为何不适用
- [ ] 更新了相关文档（README / docs / 帮助浮窗）
- [ ] 没有提交 `target/`、本地配置文件或无关改动
- [ ] PR 描述说明了改动目的、实现方式与验证方式

再次感谢你的参与！
