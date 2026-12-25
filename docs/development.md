# 开发

## 构建与测试

```bash
cargo test --all-targets  # 单元测试（89 个通过，1 个需本机 Docker 的测试默认 ignored）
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
  main.rs          事件循环（tokio current_thread 单线程运行时）
  app.rs           标签页、全局键位、状态栏、帮助、Toast、会话读写
  action.rs        全局与各模块 Action 枚举
  click.rs         鼠标点击 / 双击命中区域跟踪
  telescope.rs     Ctrl+P 全局模糊搜索浮窗
  config.rs        主题与刷新间隔配置（~/.devbox-tui/config.json）
  session.rs       会话恢复数据结构与持久化
  storage.rs       ~/.devbox-tui 路径与原子写入
  theme.rs         TokyoNight 配色与圆角面板 / 胶囊等公共样式
  tui.rs           终端初始化 / 恢复、panic hook
  modules/
    mod.rs         Module trait
    todo/          集合侧栏 + 三列状态看板 + 归档
    docker/        容器 / 镜像 / 网络 / 卷 / Compose / Prune / 拷文件 / 运行表单
    http/          请求构建、OpenCollection YAML 解析、工作目录、环境、历史
    git/           状态 / 分支 / 日志 / diff
    utils/         JSON / Base64 / Diff / JWT / KillPort
```

架构与事件循环细节见 [架构说明](architecture.md)，贡献流程与代码约定见 [CONTRIBUTING.md](../CONTRIBUTING.md)。
