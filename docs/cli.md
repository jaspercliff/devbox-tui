# 命令行（CLI）

`xdeck` 同时提供长命令 `xdeck` 与短命令 `x`，两者参数完全一致。日常使用时直接记 `x` 即可。

## 语法总览

```text
x [todo|docker|http|git|github|utils|ssh]   启动 TUI（默认恢复上次会话）
x update [--check] [--force]     检查并更新到最新版本
x api sync [options]             从 OpenAPI 生成 OpenCollection 请求集合
x -h | --help                    显示帮助
x -V | --version                 显示版本
```

不带任何参数直接运行 `x` 会启动 TUI，并恢复上次的标签页、模块状态与当前仓库。

| 命令 | 说明 |
| --- | --- |
| `x` | 启动 TUI，恢复上次会话 |
| `x todo` | 启动并定位到 Todo 标签页 |
| `x docker` | 启动并定位到 Docker 标签页 |
| `x http` | 启动并定位到 HTTP 标签页 |
| `x git` | 启动并定位到 Git 标签页 |
| `x github` | 启动并定位到 GitHub 标签页 |
| `x utils` | 启动并定位到 Utils 标签页 |
| `x ssh` | 启动并定位到 SSH 标签页 |
| `x update` | 下载、校验并安装最新 release |
| `x update --check` | 只检查是否有新版本，不安装 |
| `x update --force` | 即使当前已是最新版本也重新安装 |
| `x api sync` | 读取 OpenAPI 文档生成 OpenCollection 1.0 请求集合 |
| `x -h` / `x --help` | 显示命令行帮助 |
| `x -V` / `x --version` | 显示版本号（格式：`xdeck <version>`） |

> 一次只能指定一个动作：`x git extra`、`x update foo` 等多余或未知参数会直接报错并退出，不会静默忽略或误启动 TUI。

## 模块直达

`x <模块>` 等价于启动后在界面里切到对应标签页，只是省去一次按键。

```bash
x git        # 直接打开 Git 模块（Neovim 插件 xdeck.nvim 也使用该参数）
x http       # 直接打开 HTTP 模块
x github     # 直接打开 GitHub 模块
```

模块启动时会沿用当前工作目录：

- **Git**：启动目录位于某个 Git 仓库内时，直接显示该仓库（优先于会话中保存的上次仓库）；不在任何仓库内时才回退到上次使用的仓库。可在 Git 的 Worktrees 视图中切换或重新选择仓库。
- **HTTP**：优先打开配置项 `http_work_dir` 指定的工作区，否则自动发现当前目录或其上级目录中的 OpenCollection。
- **Docker**：容器文件浏览器拷贝文件的目标目录为启动目录。
- **Todo**：启动目录位于 Git 仓库时，会自动在归档下方创建并选中该仓库对应的待办集合。
- **GitHub**：与 Git 模块共用仓库上下文，默认打开启动目录所在仓库，并在 Git 模块切换仓库后自动跟随。
- **SSH**：读取 `~/.ssh/config` 与 `ssh_hosts` 配置构建主机列表，并恢复上次选中的主机。

## 更新：`x update`

```bash
x update            # 检查并更新到最新版本
x update --check    # 仅检查
x update --force    # 即使版本相同也强制重装最新 release
```

- `--check` 与 `--force` 可以同时使用：只检查，不会下载或替换二进制。
- 更新流程为：请求 GitHub 最新 release → 按当前平台选择资产 → 下载可执行文件、`checksums.txt` 与 `checksums.txt.sig` → 校验 Ed25519 SSHSIG 签名（公钥内置于程序）→ SHA-256 校验 → 写入同目录临时文件、`fsync` 并原子替换。保存在 `xdeck` 同目录、指向它的短命令 `x` 会继续有效。
- 默认拒绝安装缺少 `checksums.txt.sig` 或签名无效的 release；仅在明确信任时可用环境变量 `XDECK_ALLOW_UNSIGNED=1` 跳过签名检查（仍会校验 SHA-256）。
- `x update` 需要当前二进制所在目录可写。通过 `apt` / `dnf` / `brew` 等包管理器安装到只读目录时，请优先使用对应包管理器的升级命令。
- 目前仅支持 macOS 与 Linux；其他平台执行 `x update` 会报错。

TUI 启动后仍会在后台检查新版本（不阻塞界面），发现新版本会提示 `New version <tag> available · run: x update`。检查结果缓存于 `~/.xdeck/update_check.json`，默认每 24 小时最多请求一次。

| 配置项 / 环境变量 | 说明 |
| --- | --- |
| `check_updates` / `XDECK_CHECK_UPDATES=0` | 关闭启动时的后台检查 |
| `update_check_interval_hours` / `XDECK_UPDATE_CHECK_INTERVAL_HOURS` | 调整检查间隔（默认 `24` 小时，范围 1–8760） |

## OpenAPI 生成：`x api sync`

```bash
x api sync --url http://localhost:8080/v3/api-docs
x api sync -f ./api-docs.json -o ./requests -r /path/to/java-lab
x api sync --dry-run        # 只统计请求数，不写文件
```

| 选项 | 说明 | 默认值 |
| --- | --- | --- |
| `-u, --url <url>` | springdoc OpenAPI JSON 地址 | `http://localhost:8080/v3/api-docs` |
| `-f, --file <path>` | 本地 OpenAPI JSON 文件（优先于 `--url`） | — |
| `-o, --out <dir>` | 集合输出目录 | `<repo>/requests` |
| `-r, --repo <dir>` | 代码仓库根目录 | 向上查找 `settings.gradle[.kts]` / `.git` |
| `-b, --base-url <url>` | 覆盖环境 `baseUrl` | OpenAPI spec 的 `servers[0]` |
| `-m, --module <path>` | 请求缺少 `x-java-handler` 时的回退模块目录 | — |
| `--env <name>` | 环境名称 | `dev` |
| `--name <name>` | 集合名称 | 仓库目录名 |
| `--dry-run` | 只统计不写文件 | 关闭 |
| `-h, --help` | 显示 `api sync` 帮助 | — |

生成时会按代码模块路径镜像目录结构，保留 `manual:true` 的手工绑定，并自动绑定 `x-java-handler` 对应的源码位置。完整说明见 [HTTP 客户端进阶指南](http-guide.md)。

## 已简化的旧写法

旧版为兼容提供了多组同义参数，现已统一为单一写法：

| 旧写法 | 新写法 |
| --- | --- |
| `x 1` … `x 7` | `x todo` / `x docker` / `x http` / `x git` / `x github` / `x utils` / `x ssh` |
| `x --check-update` | `x update --check` |
| `x self-update`、`x update`、`x upgrade`、`x --update` | `x update` |
| `x self-update --check`、`x self-update --check-only` | `x update --check` |
| `x self-update --force` | `x update --force` |
| `x version` | `x -V` / `x --version` |

## 内部参数（无需手动使用）

`xdeck` 作为 Git 交互式 rebase 的编辑器时会调用自身的隐藏模式：

```text
x --git-editor sequence <src> <dst>   复制 rebase todo 脚本
x --git-editor message  <src> <dst>   回放 reword 队列，写回下一条提交信息
```

该参数由 Git 的 `GIT_SEQUENCE_EDITOR` / `GIT_EDITOR` 自动传入，必须位于第一个参数位置，不会出现在 `--help` 中；普通用户不需要直接调用它。

## 退出码

| 退出码 | 场景 |
| --- | --- |
| `0` | 正常退出（TUI 退出、帮助/版本输出、更新或生成成功） |
| 非 `0` | 未知命令/选项、缺少参数、网络或更新失败、OpenAPI 生成失败、内部编辑器执行失败 |

出错时错误信息输出到标准错误并附带 `Run 'xdeck --help' for usage.` 提示，方便定位拼写错误。

## 相关文档

- [使用指南](usage.md)：启动、全局键位、鼠标操作与会话恢复
- [安装](installation.md)：安装脚本、Homebrew、APT / DNF、Docker
- [配置与数据文件](configuration.md)：`config.json` 与状态文件
- [发布与分发](distribution.md)：版本检查与自更新机制
- [HTTP 客户端进阶指南](http-guide.md)：OpenAPI 生成与源码绑定细节
