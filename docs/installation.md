# 安装

`devbox-tui` 提供 macOS / Linux 预编译二进制，以及 Homebrew、APT、DNF、Docker 等分发方式。安装后都会同时提供长命令 `devbox-tui` 与短命令 `x`。

## 环境要求

- macOS（arm64 / x86_64）或 Linux（x86_64 / aarch64，glibc 或 musl）
- 本机可用的 `git`
- Docker 标签页需要本机可用的 Docker daemon（其余模块不依赖 Docker）
- 可选工具：Linux 剪贴板复制需要 `xclip`，桌面提醒需要 `notify-send`；macOS 分别使用自带的 `pbcopy` 与 `osascript`

> glibc 版使用 Ubuntu 22.04 构建，要求 glibc >= 2.35；较老系统或 Alpine 等 musl 发行版建议使用静态 musl 版（安装脚本默认下载 musl 版）。

## 方式一：安装脚本（推荐）

```bash
curl -fsSL https://raw.githubusercontent.com/jaspercliff/devbox-tui/main/install.sh | sh
x --version
x
```

脚本会自动识别平台，下载最新 release 的预编译二进制，并使用 release 中的 `checksums.txt` 校验 SHA-256，安装到 `~/.local/bin/devbox-tui` 并创建短命令 `x`。本地克隆仓库后也可以直接运行 `./install.sh`。

可选参数 / 环境变量：

```bash
./install.sh /usr/local/bin           # 安装到自定义目录
./install.sh --version v0.2.0         # 指定 release tag，也可用 VERSION=v0.2.0
./install.sh --from-source            # 从本地源码构建（需要 Rust 1.85+）
INSTALL_DIR=/opt/bin ./install.sh
DEVBOX_ALIAS="" ./install.sh          # 只装 devbox-tui，不创建 x 短命令
```

如果目标目录里已有同名的 `x`（且不是本项目创建的链接），脚本会先备份为 `x.bak-<时间戳>`。请确保目标目录在 `PATH` 中，例如在 `~/.zshrc` 或 `~/.bashrc` 里加上：

```bash
export PATH="$HOME/.local/bin:$PATH"
```

## 方式二：Homebrew

```bash
brew tap jaspercliff/tap
brew install devbox-tui
```

或一步安装：

```bash
brew install jaspercliff/tap/devbox-tui
```

升级：`brew upgrade devbox-tui`。安装后直接运行 `x` 或 `devbox-tui`。

## 方式三：APT（Debian / Ubuntu）

已配置仓库签名时（维护者配置了 `GPG_PRIVATE_KEY`）：

```bash
sudo install -d /etc/apt/keyrings
curl -fsSL https://jaspercliff.github.io/devbox-tui/apt/key.gpg |
  sudo tee /etc/apt/keyrings/devbox-tui.gpg >/dev/null
echo "deb [signed-by=/etc/apt/keyrings/devbox-tui.gpg] https://jaspercliff.github.io/devbox-tui/apt stable main" |
  sudo tee /etc/apt/sources.list.d/devbox-tui.list
sudo apt update
sudo apt install devbox-tui
```

如果仓库尚未配置签名密钥，可临时使用 `trusted=yes`：

```bash
echo "deb [trusted=yes] https://jaspercliff.github.io/devbox-tui/apt stable main" |
  sudo tee /etc/apt/sources.list.d/devbox-tui.list
sudo apt update
sudo apt install devbox-tui
```

支持 `amd64` 与 `arm64`。

## 方式四：DNF / YUM（Fedora / RHEL 系）

已配置仓库签名时：

```bash
sudo tee /etc/yum.repos.d/devbox-tui.repo <<'EOF'
[devbox-tui]
name=devbox-tui
baseurl=https://jaspercliff.github.io/devbox-tui/rpm/$basearch
enabled=1
gpgcheck=1
repo_gpgcheck=1
gpgkey=https://jaspercliff.github.io/devbox-tui/apt/key.asc
EOF
sudo dnf install devbox-tui
```

未配置签名密钥时将 `gpgcheck=1`、`repo_gpgcheck=1` 改为 `0`。支持 `x86_64` 与 `aarch64`。

## 方式五：Docker

```bash
docker run --rm -it \
  -v "$PWD:/workspace" \
  -v /var/run/docker.sock:/var/run/docker.sock \
  ghcr.io/jaspercliff/devbox-tui:latest
```

- 镜像支持 `linux/amd64` 与 `linux/arm64`，入口命令为 `devbox-tui`（也可以传参数，如 `... ghcr.io/jaspercliff/devbox-tui:latest http`）。
- 当前目录挂载到容器内 `/workspace`，Git / HTTP 模块会以该目录为工作目录。
- 挂载 `docker.sock` 后，容器内 Docker 模块可以管理宿主机容器；如不需要可不挂载。
- 镜像内包含 `git`、`openssh-client`、`docker-cli` 与 `ca-certificates`。

## 方式六：直接下载 release 二进制

从 [GitHub Releases](https://github.com/jaspercliff/devbox-tui/releases) 下载对应平台文件：

| 平台 | 目标三元组 | 资产 |
| --- | --- | --- |
| macOS Apple Silicon | `aarch64-apple-darwin` | `devbox-tui-aarch64-apple-darwin` / `.tar.gz` |
| macOS Intel | `x86_64-apple-darwin` | `devbox-tui-x86_64-apple-darwin` / `.tar.gz` |
| Linux x86_64 glibc | `x86_64-unknown-linux-gnu` | `devbox-tui-x86_64-unknown-linux-gnu` / `.tar.gz` |
| Linux arm64 glibc | `aarch64-unknown-linux-gnu` | `devbox-tui-aarch64-unknown-linux-gnu` / `.tar.gz` |
| Linux x86_64 musl | `x86_64-unknown-linux-musl` | `devbox-tui-x86_64-unknown-linux-musl` / `.tar.gz` |
| Linux arm64 musl | `aarch64-unknown-linux-musl` | `devbox-tui-aarch64-unknown-linux-musl` / `.tar.gz` |

release 同时提供 `.deb` / `.rpm` 包与 `checksums.txt`。手动安装示例：

```bash
curl -fLO https://github.com/jaspercliff/devbox-tui/releases/latest/download/devbox-tui-x86_64-unknown-linux-musl
chmod +x devbox-tui-x86_64-unknown-linux-musl
mkdir -p ~/.local/bin
mv devbox-tui-x86_64-unknown-linux-musl ~/.local/bin/devbox-tui
ln -sf devbox-tui ~/.local/bin/x
```

## 方式七：cargo install / 手动构建

需要 Rust **1.85+**（使用 edition 2024）：

```bash
cargo install --path . --locked
# 或直接从 Git 仓库安装
cargo install --git https://github.com/jaspercliff/devbox-tui --locked
```

`cargo install` 只生成 `devbox-tui`，需要短命令时补一条软链接：

```bash
ln -sf "$(command -v devbox-tui)" ~/.local/bin/x
```

或在本地仓库内构建安装：

```bash
cargo build --release
./install.sh --from-source
```

## 验证安装

```bash
x --version          # 或 devbox-tui --version，输出 devbox-tui <版本号>
x --check-update     # 检查是否有新版本
```

## 升级

- 安装脚本安装：重新运行安装脚本，或执行 `x self-update`（下载当前平台最新 release、校验 SHA-256 后原子替换自身）。
- Homebrew：`brew upgrade devbox-tui`
- APT：`sudo apt update && sudo apt install --only-upgrade devbox-tui`
- DNF：`sudo dnf upgrade devbox-tui`
- Docker：`docker pull ghcr.io/jaspercliff/devbox-tui:latest`

`x self-update` 会覆盖当前可执行文件所在位置；如果通过系统包管理器安装在只读目录，请优先使用对应包管理器的升级命令。
