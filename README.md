# xdeck

[![CI](https://github.com/jaspercliff/xdeck/actions/workflows/ci.yml/badge.svg)](https://github.com/jaspercliff/xdeck/actions/workflows/ci.yml)
[![Rust](https://img.shields.io/badge/rust-edition%202024-orange.svg)](https://doc.rust-lang.org/edition-guide/rust-2024/index.html)
[![Platform](https://img.shields.io/badge/platform-macOS%20%7C%20Linux-blue.svg)](docs/installation.md#环境要求)
[![License](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

一个用 Rust 写的开发者一站式终端工作台（TUI）：把 **Todo 待办与集合、Docker、HTTP 客户端、Git、GitHub、常用工具、SSH 远程连接** 七个模块放在同一个界面里。Neovim 风格键位，支持鼠标操作与会话恢复，单文件约 2.5 MB，常驻内存约 9 MB。

![Todo 看板](docs/screenshots/todo.png)

## 功能概览

| 模块 | 简介 | 文档 |
| --- | --- | --- |
| **1. Todo** | 集合侧栏（支持图标与颜色）+ 未开始 / 进行中 / 已完成三列看板（支持只读排序视图）+ 归档，支持标签与标签管理、多关键词搜索与过滤视图、优先级、截止日期、备注、子任务（折叠 / 拖拽排序 / 提升）、多选连选与批量操作、多步撤销（按体积裁剪）、提醒与扩展重复规则、提醒列表、任务重复、稍后提醒、Markdown 导入导出（预览确认、跳过重复）和自动归档；Git 仓库启动自动在归档下方建同名仓库集合并默认选中（每个仓库各自一条），待办可一键生成 `feat/xxx` 分支名并关联待办（可选前缀、中文命名框、创建并切换分支、从当前分支建待办）；所有报错信息（右下角 Error 提示与各模块内联错误）均可按 `y` 一键复制，支持 AI 拆解子任务 | [Todo 使用说明](docs/modules/todo.md) |
| **2. Docker** | 容器 / 镜像 / 网络 / 卷管理，实时日志、Inspect、资源统计、Compose 项目视图与分组、Prune、交互 Shell、容器文件浏览器（批量拷贝）、创建并运行容器，支持 Docker context / Podman / 远程后端、AI 日志总结 | [Docker 使用说明](docs/modules/docker.md) |
| **3. HTTP** | 直接读写 OpenCollection 1.0 YAML 工作区（支持父目录聚合多个集合），请求面板右侧 `doc` 面板只渲染该请求的文档内容，可 `R` 在终端原位编辑并直接生效（随 `w` 写入 YAML `docs`）；目录树、多环境 `{{var}}` 替换、响应高亮与搜索、`:extract` 自动提取变量、cURL 复制 / 导入、AI 响应分析 | [HTTP 使用说明](docs/modules/http.md) · [进阶指南](docs/http-guide.md) |
| **4. Git** | IDEA 风格 Git 窗口：Files（Commit 窗口：diff + 底部常驻提交信息编辑框，lazygit 风格 `Unstaged changes` / `Staged changes` 分区暂存，目录行 `Enter` 折叠、`Space` 暂存整个目录，支持 Amend、提交并推送、历史回溯与 `.gitmessage` 模板）/ Branches（Local/Remote/Tags 分组、ahead/behind、过滤、检出、合并、rebase、删除、重命名、打 tag）/ Log（常驻左侧底部、默认显示无需切标签；分支拓扑 + 引用标签 + 作者日期，右侧提交信息头部 + 可点击变更文件 + 对比，`v` 切换本地/远程日志、`m` 切换平铺列表，支持消息过滤、作者/分支作用域、reflog、文件历史、重置/撤销提交、与工作区/当前分支对比、AI 解释/审查/PR 描述）/ Stashes（变更文件树与局部 apply）/ Worktrees（多仓库状态与一键 fetch/pull），lazygit 风格键位（`Space` 选择，`c` 提交，`p`/`P`/`F` 拉取/推送/抓取，`i` 加入 `.gitignore`，`dd`/`x` 丢弃）与 Diff 视图（`F7`/`Shift+F7` 跳块、忽略空白、扩展上下文、内联 blame、行级暂存与回滚）、冲突三栏视图与按 hunk 解决（Ours/Theirs/Both/编辑 Result）、行级 blame、交互式 rebase、cherry-pick / revert、多仓库与 worktree 切换、IDEA 式两栏 Diff 与语法高亮分页、Files 目录分组（可折叠） | [Git 使用说明](docs/modules/git.md) |
| **5. GitHub** | 独立顶层页面，集成本机 `gh` CLI：Summary（默认首页：年度贡献热力图，色块选中与 6 年切换）、Pulls（过滤 Open / Review requested / All，详情含 checks 汇总与评论，`c` 检出、`m` 合并、`x` 关闭、`X` 重开）、Issues（`n` 新建、`c` 评论、关闭 / 重开）、Actions（run 详情、jobs / steps、`l` 查看日志、`R` 重跑），支持浏览器打开与错误复制、Issue / PR AI 摘要 | [GitHub 使用说明](docs/modules/github.md) |
| **6. Utils** | JSON 格式化 / 压缩、Base64 编解码、文本 Diff、JWT 解码、KillPort 端口进程管理 | [Utils 使用说明](docs/modules/utils.md) |
| **7. SSH** | 主机集合分组、从 `~/.ssh/config` 与配置补充项发现主机、右侧内嵌 PTY 终端（不挂起 TUI，支持全屏程序与 ANSI 颜色）、单次远程命令、本地端口转发、双栏文件传输；复用系统 `ssh`，继承 `ssh-agent` / `ProxyJump` | [SSH 使用说明](docs/modules/ssh.md) |

另支持 `Ctrl+P` 全局模糊搜索（Tabs / HTTP 请求与历史 / Docker 容器 / Git 分支与文件 / Todo 待办 / Utils 工具 / SSH 主机）和 `:` 命令模式，全局键位可在 `config.json` 的 `keymap` 中覆盖；各模块会基于启动时的工作目录生效（Git 读取当前仓库并可在运行期切换仓库 / worktree，HTTP 自动发现 OpenCollection 工作区，也可通过 `http_work_dir` 指定固定工作目录，从任意目录启动都会打开它）。

## 快速开始

支持 macOS（arm64/x86_64）与 Linux（x86_64/aarch64，glibc/musl）。一条命令安装预编译二进制（自动校验 SHA-256，安装 `xdeck` 与短命令 `x`）：

```bash
curl -fsSL https://raw.githubusercontent.com/jaspercliff/xdeck/main/install.sh | sh
x --version     # xdeck 0.1.0
x               # 启动
x git           # 直接进入 Git 模块
```

其他分发方式：

```bash
brew install jaspercliff/tap/xdeck                # Homebrew
docker run --rm -it -v "$PWD:/workspace" \
  -v /var/run/docker.sock:/var/run/docker.sock \
  ghcr.io/jaspercliff/xdeck:latest                # Docker
```

也提供 APT / DNF 软件源与直接下载的 release 二进制；启动时会在后台检查新版本，可执行 `x update --check` 或 `x update` 手动检查 / 自更新，完整参数见 [命令行文档](docs/cli.md)。本地开发可直接：

```bash
cargo run --release
```

详细安装方式、软件源配置与 `PATH` 设置见 [安装文档](docs/installation.md)，发布链路与维护者配置见 [发布与分发](docs/distribution.md)。

Neovim 用户可配合独立插件 [xdeck.nvim](https://github.com/jaspercliff/xdeck.nvim) 将 Git 模块以浮窗嵌入编辑器：`require("xdeck").setup({ keymap = "<leader>gg" })`，在 xdeck 中按 `e` 时文件会回到宿主 Neovim 打开并定位，详见插件 README。

## 文档

完整文档位于 [docs/](docs/README.md)：

- [安装](docs/installation.md)：预编译二进制 / Homebrew / APT / DNF / Docker / `cargo install`
- [使用指南](docs/usage.md)：启动方式、版本与自更新、全局键位、鼠标操作、会话恢复、已知限制
- [命令行（CLI）](docs/cli.md)：模块直达、`update`、`api sync` 与内部隐藏参数
- [键位与命令完整手册](docs/keybindings.md)：全局快捷键、模块键位与 `:` 命令
- [配置与数据文件](docs/configuration.md)：主题、`config.json`、环境变量与状态文件
- [发布与分发](docs/distribution.md)：GitHub Actions 发布矩阵、Homebrew tap、APT/DNF 仓库、Docker 镜像与签名
- [开发](docs/development.md) · [架构说明](docs/architecture.md)：本地构建、测试分层、源码结构与事件循环
- [更新日志](CHANGELOG.md)：版本变更记录

## 截图

更多界面截图见 [docs/screenshots/](docs/screenshots)。

## 参与贡献

欢迎提交 Issue、改进文档或发起 Pull Request！开发环境、代码约定、提交规范与 PR 检查清单见 [CONTRIBUTING.md](CONTRIBUTING.md)。

## 许可证

本项目基于 [MIT License](LICENSE) 开源。
