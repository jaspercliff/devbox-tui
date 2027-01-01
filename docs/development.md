# 开发

## 构建与测试

```bash
cargo test --all-targets  # 单元测试 + 快照测试 + CLI 集成测试（1 个需本机 Docker 的测试默认 ignored）
cargo build               # debug 构建
cargo build --release     # release 构建（opt-level=z + LTO + strip，约 2.5 MB）
cargo run --release
```

发布与打包相关文件：`.github/workflows/release.yml`、`packaging/`、`install.sh`，流程说明见 [发布与分发](distribution.md)。

提交前建议与 CI 保持一致：

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
```

## 目录结构

```text
src/
  main.rs          入口、事件循环（tokio current_thread、批量消费 Action）、ExecShell 挂起 / 恢复
  cli.rs           顶层 CLI 参数解析（模块直达 / update / api / 隐藏 Git 编辑器）与帮助文本
  app.rs           标签页、全局键位、状态栏、帮助、Toast、会话读写
  action.rs        全局与各模块 Action 枚举
  click.rs         鼠标点击 / 双击命中区域跟踪
  telescope.rs     Ctrl+P 全局模糊搜索浮窗（跨 Tab / HTTP 请求与历史 / Docker / Git / Todo / Utils / SSH 主机）
  config.rs        配置加载（~/.xdeck/config.json，含全局 keymap 覆盖）与 XDECK_* 环境变量覆盖
  session.rs       会话恢复数据结构与持久化
  storage.rs       原子写入（唯一临时文件 + fsync + 0600）、状态目录 0700 与单实例锁
  theme.rs         TokyoNight 配色与圆角面板 / 胶囊等公共样式
  tui.rs           终端初始化 / 恢复、panic hook
  update.rs        启动版本检查、`x update` 下载、SHA-256 与 Ed25519 签名校验
  external_edit.rs 外部编辑器暂存与轮询
  ocgen/           `x api sync`：OpenAPI 解析、源码索引与 OpenCollection 生成
  snapshot_tests.rs  insta 界面快照测试
  modules/
    mod.rs         Module trait
    ai/            AI CLI 子进程封装与 prompt 构造
    todo/          集合侧栏（用户集合 / 归档 / 归档下方独立 Git 仓库分组）+ 三列状态看板 + 归档 + 提醒 / 导出 + Git 联动（logic/、ui/modals/ 已拆分）
    docker/        容器 / 镜像 / 网络 / 卷 / Compose 项目 / Prune / 文件浏览器 / 后端连接 / 运行表单
    http/          请求构建、OpenCollection YAML 工作区（含父目录聚合）、环境、历史
    git/           六视图、两栏/三栏 Diff 对比、目录分组、行级暂存 / blame、交互式 rebase、worktree / 多仓库、Stash / 冲突（module/、client/、state/ 已拆分）
    github/        异步 gh CLI 客户端、Summary（首页贡献热力图）/ Pulls / Issues / Actions 视图、详情面板与确认 / 输入 / 日志弹窗
    utils/         JSON / Base64 / Diff / JWT / KillPort
    ssh/           ~/.ssh/config 主机发现、内嵌 PTY 终端（有界合并输出）、端口转发、双栏文件传输
```

## 测试分层

- 单元测试与模块渲染测试位于 `src/` 各模块 `tests` 子模块。
- `src/snapshot_tests.rs` 使用 `insta` 对核心界面做快照回归；更新快照用 `INSTA_UPDATE=always cargo test snapshot_`。
- `tests/cli_integration.rs` 通过真实二进制覆盖 `--version` / `--help` / 错误参数与 `x api sync` 端到端流程。
- 涉及外部命令的模块测试使用临时目录与测试替身，避免依赖本机 Docker / `gh` 状态。

CI 还包含 MSRV（Rust 1.88）检查与 `cargo audit` 依赖漏洞审计。

架构与事件循环细节见 [架构说明](architecture.md)，贡献流程与代码约定见 [CONTRIBUTING.md](../CONTRIBUTING.md)。
