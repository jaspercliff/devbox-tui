# devbox-tui

[![CI](https://github.com/jaspercliff/devbox-tui/actions/workflows/ci.yml/badge.svg)](https://github.com/jaspercliff/devbox-tui/actions/workflows/ci.yml)
[![Rust](https://img.shields.io/badge/rust-edition%202024-orange.svg)](https://doc.rust-lang.org/edition-guide/rust-2024/index.html)
[![Platform](https://img.shields.io/badge/platform-macOS%20%7C%20Linux-blue.svg)](docs/installation.md#环境要求)
[![License](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

一个用 Rust 写的开发者一站式终端工作台（TUI）：把 **Todo 待办与集合、Docker、HTTP 客户端、Git、常用工具** 五个模块放在同一个界面里。Neovim 风格键位，支持鼠标操作与会话恢复，单文件约 2.5 MB，常驻内存约 9 MB。

![Todo 看板](docs/screenshots/todo.png)

## 功能概览

| 模块 | 简介 | 文档 |
| --- | --- | --- |
| **1. Todo** | 集合侧栏 + 未开始 / 进行中 / 已完成三列看板 + 归档，支持标签、搜索、提醒与重复提醒、Markdown 导出和自动归档 | [Todo 使用说明](docs/modules/todo.md) |
| **2. Docker** | 容器 / 镜像 / 网络 / 卷管理，实时日志、Inspect、资源统计、Compose 分组、Prune、交互 Shell、从容器拷文件、创建并运行容器 | [Docker 使用说明](docs/modules/docker.md) |
| **3. HTTP** | 直接读写 OpenCollection 1.0 YAML 工作区，目录树、多环境 `{{var}}` 替换、响应高亮与搜索、`:extract` 自动提取变量 | [HTTP 使用说明](docs/modules/http.md) · [进阶指南](docs/http-guide.md) |
| **4. Git** | Files / Branches / Log / Graph / Stashes / Worktrees，暂存与提交、行级暂存与 blame、交互式 rebase、cherry-pick / revert、图形化 log、多仓库与 worktree 切换、语法高亮分页 Diff、Stash 管理、冲突解决入口 | [Git 使用说明](docs/modules/git.md) |
| **5. Utils** | JSON 格式化 / 压缩、Base64 编解码、文本 Diff、JWT 解码、KillPort 端口进程管理 | [Utils 使用说明](docs/modules/utils.md) |

另支持 `Ctrl+P` 全局模糊搜索和 `:` 命令模式；各模块会基于启动时的工作目录生效（Git 读取当前仓库并可在运行期切换仓库 / worktree，HTTP 自动发现 OpenCollection 工作区）。

## 快速开始

支持 macOS（arm64/x86_64）与 Linux（x86_64/aarch64，glibc/musl）。一条命令安装预编译二进制（自动校验 SHA-256，安装 `devbox-tui` 与短命令 `x`）：

```bash
curl -fsSL https://raw.githubusercontent.com/jaspercliff/devbox-tui/main/install.sh | sh
x --version     # devbox-tui 0.1.0
x               # 启动
```

其他分发方式：

```bash
brew install jaspercliff/tap/devbox-tui                # Homebrew
docker run --rm -it -v "$PWD:/workspace" \
  -v /var/run/docker.sock:/var/run/docker.sock \
  ghcr.io/jaspercliff/devbox-tui:latest                # Docker
```

也提供 APT / DNF 软件源与直接下载的 release 二进制；启动时会在后台检查新版本，可执行 `x --check-update` 或 `x self-update` 手动检查 / 自更新。本地开发可直接：

```bash
cargo run --release
```

详细安装方式、软件源配置与 `PATH` 设置见 [安装文档](docs/installation.md)，发布链路与维护者配置见 [发布与分发](docs/distribution.md)。

## 文档

完整文档位于 [docs/](docs/README.md)：

- [安装](docs/installation.md)：预编译二进制 / Homebrew / APT / DNF / Docker / `cargo install`
- [使用指南](docs/usage.md)：启动方式、版本与自更新、全局键位、鼠标操作、会话恢复、已知限制
- [键位与命令完整手册](docs/keybindings.md)：全局快捷键、模块键位与 `:` 命令
- [配置与数据文件](docs/configuration.md)：主题、`config.json`、环境变量与状态文件
- [发布与分发](docs/distribution.md)：GitHub Actions 发布矩阵、Homebrew tap、APT/DNF 仓库、Docker 镜像与签名
- [开发](docs/development.md) · [架构说明](docs/architecture.md)：本地构建、测试、源码结构与事件循环

## 截图

更多界面截图见 [docs/screenshots/](docs/screenshots)。

## 参与贡献

欢迎提交 Issue、改进文档或发起 Pull Request！开发环境、代码约定、提交规范与 PR 检查清单见 [CONTRIBUTING.md](CONTRIBUTING.md)。

## 许可证

本项目基于 [MIT License](LICENSE) 开源。
