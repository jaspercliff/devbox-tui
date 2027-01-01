# 安装

`xdeck` 提供 macOS / Linux 预编译二进制，以及 Homebrew、APT、DNF、Docker 等分发方式。安装后都会同时提供长命令 `xdeck` 与短命令 `x`。

## 环境要求

- macOS（arm64 / x86_64）或 Linux（x86_64 / aarch64，glibc 或 musl）
- 本机可用的 `git`
- Docker 标签页需要本机可用的 Docker daemon（其余模块不依赖 Docker）
- 可选工具：Linux 剪贴板复制需要 `xclip`，桌面提醒需要 `notify-send`；macOS 分别使用自带的 `pbcopy` 与 `osascript`

> glibc 版使用 Ubuntu 22.04 构建，要求 glibc >= 2.35；较老系统或 Alpine 等 musl 发行版建议使用静态 musl 版（安装脚本默认下载 musl 版）。

## 方式一：安装脚本（推荐）

```bash
curl -fsSL https://raw.githubusercontent.com/jaspercliff/xdeck/main/install.sh | sh
x --version
x
```

脚本会自动识别平台，下载最新 release 的预编译二进制、`checksums.txt` 与 `checksums.txt.sig`，先验证 Ed25519 签名再校验 SHA-256，安装到 `~/.local/bin/xdeck` 并创建短命令 `x`。签名校验需要 `ssh-keygen`（macOS 与常见 Linux 均自带）；缺少签名文件的 release 默认拒绝安装，可设置 `XDECK_ALLOW_UNSIGNED=1` 显式放行。本地克隆仓库后也可以直接运行 `./install.sh`。

可选参数 / 环境变量：

```bash
./install.sh /usr/local/bin           # 安装到自定义目录
./install.sh --version v0.2.0         # 指定 release tag，也可用 VERSION=v0.2.0
./install.sh --from-source            # 从本地源码构建（需要 Rust 1.88+）
INSTALL_DIR=/opt/bin ./install.sh
XDECK_ALIAS="" ./install.sh          # 只装 xdeck，不创建 x 短命令
```

如果目标目录里已有同名的 `x`（且不是本项目创建的链接），脚本会先备份为 `x.bak-<时间戳>`。请确保目标目录在 `PATH` 中，例如在 `~/.zshrc` 或 `~/.bashrc` 里加上：

```bash
export PATH="$HOME/.local/bin:$PATH"
```

## 方式二：Homebrew

```bash
brew tap jaspercliff/tap
brew install xdeck
```

或一步安装：

```bash
brew install jaspercliff/tap/xdeck
```

升级：`brew upgrade xdeck`。安装后直接运行 `x` 或 `xdeck`。

## 方式三：APT（Debian / Ubuntu）

已配置仓库签名时（维护者配置了 `GPG_PRIVATE_KEY`）：

```bash
sudo install -d /etc/apt/keyrings
curl -fsSL https://jaspercliff.github.io/xdeck/apt/key.gpg |
  sudo tee /etc/apt/keyrings/xdeck.gpg >/dev/null
echo "deb [signed-by=/etc/apt/keyrings/xdeck.gpg] https://jaspercliff.github.io/xdeck/apt stable main" |
  sudo tee /etc/apt/sources.list.d/xdeck.list
sudo apt update
sudo apt install xdeck
```

如果仓库尚未配置签名密钥，可临时使用 `trusted=yes`：

```bash
echo "deb [trusted=yes] https://jaspercliff.github.io/xdeck/apt stable main" |
  sudo tee /etc/apt/sources.list.d/xdeck.list
sudo apt update
sudo apt install xdeck
```

支持 `amd64` 与 `arm64`。

## 方式四：DNF / YUM（Fedora / RHEL 系）

已配置仓库签名时：

```bash
sudo tee /etc/yum.repos.d/xdeck.repo <<'EOF'
[xdeck]
name=xdeck
baseurl=https://jaspercliff.github.io/xdeck/rpm/$basearch
enabled=1
gpgcheck=1
repo_gpgcheck=1
gpgkey=https://jaspercliff.github.io/xdeck/apt/key.asc
EOF
sudo dnf install xdeck
```

未配置签名密钥时将 `gpgcheck=1`、`repo_gpgcheck=1` 改为 `0`。支持 `x86_64` 与 `aarch64`。

## 方式五：Docker

```bash
docker run --rm -it \
  -v "$PWD:/workspace" \
  -v /var/run/docker.sock:/var/run/docker.sock \
  ghcr.io/jaspercliff/xdeck:latest
```

- 镜像支持 `linux/amd64` 与 `linux/arm64`，入口命令为 `xdeck`（也可以传参数，如 `... ghcr.io/jaspercliff/xdeck:latest http`）。
- 当前目录挂载到容器内 `/workspace`，Git / HTTP 模块会以该目录为工作目录。
- 挂载 `docker.sock` 后，容器内 Docker 模块可以管理宿主机容器；如不需要可不挂载。
- 镜像内包含 `git`、`openssh-client`、`docker-cli` 与 `ca-certificates`。

## 方式六：直接下载 release 二进制

从 [GitHub Releases](https://github.com/jaspercliff/xdeck/releases) 下载对应平台文件：

| 平台 | 目标三元组 | 资产 |
| --- | --- | --- |
| macOS Apple Silicon | `aarch64-apple-darwin` | `xdeck-aarch64-apple-darwin` / `.tar.gz` |
| macOS Intel | `x86_64-apple-darwin` | `xdeck-x86_64-apple-darwin` / `.tar.gz` |
| Linux x86_64 glibc | `x86_64-unknown-linux-gnu` | `xdeck-x86_64-unknown-linux-gnu` / `.tar.gz` |
| Linux arm64 glibc | `aarch64-unknown-linux-gnu` | `xdeck-aarch64-unknown-linux-gnu` / `.tar.gz` |
| Linux x86_64 musl | `x86_64-unknown-linux-musl` | `xdeck-x86_64-unknown-linux-musl` / `.tar.gz` |
| Linux arm64 musl | `aarch64-unknown-linux-musl` | `xdeck-aarch64-unknown-linux-musl` / `.tar.gz` |

release 同时提供 `.deb` / `.rpm` 包与 `checksums.txt`。手动安装示例：

```bash
curl -fLO https://github.com/jaspercliff/xdeck/releases/latest/download/xdeck-x86_64-unknown-linux-musl
chmod +x xdeck-x86_64-unknown-linux-musl
mkdir -p ~/.local/bin
mv xdeck-x86_64-unknown-linux-musl ~/.local/bin/xdeck
ln -sf xdeck ~/.local/bin/x
```

## 方式七：cargo install / 手动构建

需要 Rust **1.88+**（使用 edition 2024）：

```bash
cargo install --path . --locked
# 或直接从 Git 仓库安装
cargo install --git https://github.com/jaspercliff/xdeck --locked
```

`cargo install` 只生成 `xdeck`，需要短命令时补一条软链接：

```bash
ln -sf "$(command -v xdeck)" ~/.local/bin/x
```

或在本地仓库内构建安装：

```bash
cargo build --release
./install.sh --from-source
```

## 验证安装

```bash
x --version          # 或 xdeck --version，输出 xdeck <版本号>
x update --check     # 检查是否有新版本
```

## 升级

- 安装脚本安装：重新运行安装脚本，或执行 `x update`（下载当前平台最新 release、校验 Ed25519 签名与 SHA-256 后原子替换自身）。
- Homebrew：`brew upgrade xdeck`
- APT：`sudo apt update && sudo apt install --only-upgrade xdeck`
- DNF：`sudo dnf upgrade xdeck`
- Docker：`docker pull ghcr.io/jaspercliff/xdeck:latest`

`x update` 会覆盖当前可执行文件所在位置；如果通过系统包管理器安装在只读目录，请优先使用对应包管理器的升级命令。
