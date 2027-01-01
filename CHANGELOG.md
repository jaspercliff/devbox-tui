# Changelog

本项目遵循 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/) 风格，版本号遵循语义化版本。

## [Unreleased]

### Added
- HTTP：当前请求一键复制为可执行 `curl` 命令（`Space c` / `:curl`），支持从 `curl` 命令导入请求（`Space C` / `:curl -i` / `:curl <命令>`）；`Space i` / `:ai` 可对最新响应或请求错误做 AI 分析。
- AI 输出改为增量流式渲染（OpenCode JSONL 逐事件 / 纯文本逐行），并新增共享的可滚动查看器；Git 解释 / 审查 / PR 生成以及 Todo 子任务拆解、Docker 日志总结、GitHub Issue / PR 摘要均复用该查看器（`y` 复制、`Esc`/`q` 关闭）。
- Todo：子任务弹窗 / 详情弹窗 `Ctrl+G` 或 `:ai` 用 AI 拆解子任务，查看器内 `Enter` 追加到当前待办（跳过重复，可撤销）。

### Security
- Release 资产新增 Ed25519 SSHSIG 签名 `checksums.txt.sig`：`x update` 与 `install.sh` 在 SHA-256 校验前先验证签名（公钥内置，缺少签名默认拒绝，可用 `XDECK_ALLOW_UNSIGNED=1` 显式放行）；release workflow 未配置 `XDECK_SIGNING_KEY` 时拒绝发布，并为构建产物生成 GitHub Artifact Attestation。
- 状态目录权限收紧为 `0700`、状态文件为 `0600`；`write_atomic` 改用唯一临时文件、`fsync` 后 rename，并同步父目录元数据。
- 新增单实例文件锁 `~/.xdeck/.lock`，第二个 TUI 实例会提示并退出，避免并发覆盖状态。

### Changed
- 事件循环每轮排空已积累的 Action 后只渲染一帧，减少突发回传导致的重复绘制。
- Docker 日志与 SSH PTY 输出在后台源头合并/限流，限制待发送缓冲大小，避免慢 UI 下内存无界增长；SSH 小段输出仍及时送达。
- 拆分大型源文件为子模块：`git/module/`、`git/client/`、`git/state/`、`github/client/`、`todo/logic/edit/`、`todo/ui/modals/`。
- CI 增加格式检查、macOS 测试矩阵、`--locked`、MSRV 1.88 检查与依赖审计；`Cargo.toml` 声明 `rust-version = "1.88"`。

### Fixed
- `x update` 替换二进制时先 `fsync` 临时文件再原子替换。
- 修复 GitHub 贡献日历测试硬编码 2026 年导致跨年后失败的问题。

### Tests
- 引入 `insta` 界面快照测试、CLI 端到端集成测试（`--version` / `--help` / 错误参数 / `x api sync`），以及存储原子写入、权限、单实例锁、PTY 输出合并、签名校验的单元测试。

### Documentation
- 更新 `CONTRIBUTING.md`、`docs/development.md`、`docs/architecture.md` 过期的模块列表、键位范围与测试数量。
- 补充签名校验、单实例锁、权限与 CI 检查说明；新增 `CHANGELOG.md`。
