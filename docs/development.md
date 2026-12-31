# 开发

## 构建与测试

```bash
cargo test --all-targets  # 单元测试（217 个通过，1 个需本机 Docker 的测试默认 ignored）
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
  main.rs          入口、事件循环（tokio current_thread）、ExecShell 挂起 / 恢复
  cli.rs           顶层 CLI 参数解析（模块直达 / update / api / 隐藏 Git 编辑器）与帮助文本
  app.rs           标签页、全局键位、状态栏、帮助、Toast、会话读写
  action.rs        全局与各模块 Action 枚举
  click.rs         鼠标点击 / 双击命中区域跟踪
  telescope.rs     Ctrl+P 全局模糊搜索浮窗（跨 Tab / HTTP 请求与历史 / Docker / Git / Todo / Utils）
  config.rs        配置加载（~/.xdeck/config.json，含全局 keymap 覆盖）与 XDECK_* 环境变量覆盖
  session.rs       会话恢复数据结构与持久化
  storage.rs       ~/.xdeck 路径与原子写入
  theme.rs         TokyoNight 配色与圆角面板 / 胶囊等公共样式
  tui.rs           终端初始化 / 恢复、panic hook
  update.rs        启动版本检查、`x update` 下载与 SHA-256 校验
  modules/
    mod.rs         Module trait
    todo/          集合侧栏（用户集合 / 归档 / 归档下方独立 Git 仓库分组）+ 三列状态看板 + 归档 + 提醒 / 导出 + Git 联动（git_bridge.rs 纯命名规则、constants.rs 常量、logic/branch.rs 仓库集合与分支生成）
    docker/        容器 / 镜像 / 网络 / 卷 / Compose 项目 / Prune / 文件浏览器 / 后端连接 / 运行表单
    http/          请求构建、OpenCollection YAML 工作区（含父目录聚合）、环境、历史
    git/           六视图、两栏/三栏 Diff 对比、目录分组、行级暂存 / blame、交互式 rebase、worktree / 多仓库、Stash / 冲突
    github/        异步 gh CLI 客户端、Summary（首页贡献热力图）/ Pulls / Issues / Actions 视图、详情面板与确认 / 输入 / 日志弹窗
    utils/         JSON / Base64 / Diff / JWT / KillPort
```

架构与事件循环细节见 [架构说明](architecture.md)，贡献流程与代码约定见 [CONTRIBUTING.md](../CONTRIBUTING.md)。
