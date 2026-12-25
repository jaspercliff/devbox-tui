# 发布与分发（维护者指南）

本文档说明 `devbox-tui` 的正式分发链路：GitHub Actions 预编译构建、GitHub Release、Homebrew tap、APT / DNF 软件源、Docker 镜像，以及版本检查与自更新机制。

## 1. 发布总览

推送形如 `v1.2.3` 的 tag 会触发 [`.github/workflows/release.yml`](../.github/workflows/release.yml)：

| Job | 产物 | 说明 |
| --- | --- | --- |
| `build` | 6 个平台的原始二进制 + `.tar.gz` | macOS arm64/x86_64、Linux x86_64/aarch64 的 glibc + musl |
| `packages` | `.deb`（amd64/arm64）、`.rpm`（x86_64/aarch64） | 基于 Linux glibc 二进制，使用 `packaging/build-linux-packages.sh` 打包 |
| `release` | GitHub Release 全部资产 + `checksums.txt` | 同时渲染并推送 Homebrew formula 到 `jaspercliff/homebrew-tap` |
| `docker` | `ghcr.io/jaspercliff/devbox-tui:latest` 与 `:<tag>` | 基于 Linux musl 静态二进制，支持 `linux/amd64,linux/arm64` |
| `repos` | `gh-pages` 分支上的 APT / DNF 仓库 | 由 `packaging/publish-repos.sh` 更新并推送 |

### Release 资产命名

| 文件 | 内容 |
| --- | --- |
| `devbox-tui-<target>` | 原始可执行文件（`self-update` 与 `install.sh` 使用） |
| `devbox-tui-<target>.tar.gz` | 只包含 `devbox-tui` 的压缩包（Homebrew formula 使用） |
| `devbox-tui_<version>_<amd64\|arm64>.deb` | Debian / Ubuntu 包，含 `/usr/bin/devbox-tui` 与 `/usr/bin/x` |
| `devbox-tui-<version>-1.<x86_64\|aarch64>.rpm` | RPM 包，含 `/usr/bin/devbox-tui` 与 `/usr/bin/x` |
| `checksums.txt` | 以上所有文件的 SHA-256（`sha256sum` 格式） |

`<target>` 取值为：

- `aarch64-apple-darwin`
- `x86_64-apple-darwin`
- `x86_64-unknown-linux-gnu`
- `aarch64-unknown-linux-gnu`
- `x86_64-unknown-linux-musl`
- `aarch64-unknown-linux-musl`

### 构建方式

- macOS：`cargo build --release --locked --target <target>`，`MACOSX_DEPLOYMENT_TARGET=11.0`。
- Linux x86_64 glibc：在 `ubuntu-22.04` 原生构建（glibc 基线 2.35）。
- Linux x86_64 musl：`musl-tools` + `CC_x86_64_unknown_linux_musl=musl-gcc`。
- Linux aarch64 glibc：`gcc-aarch64-linux-gnu` 交叉编译。
- Linux aarch64 musl：Zig + `cargo-zigbuild`。
- 所有 Linux 构建都使用 `--locked`，保证依赖与 `Cargo.lock` 一致。

## 2. 版本、更新检查与自更新

### 命令行

```bash
x --version                     # devbox-tui 0.1.0（也支持 -V / version）
x --check-update                # 检查 GitHub 最新 release 并打印结果
x self-update                   # 下载、校验并替换为最新版本
x self-update --check           # 仅检查
x self-update --force           # 即使版本不旧也强制重新安装最新 release
```

也支持别名 `x update`、`x upgrade`、`x --update`。

### 启动时检查

- 启动 TUI 后在后台请求 GitHub Releases API（不阻塞界面、失败静默）。
- 发现新版本时通过顶部 Toast 提示：`New version <tag> available · run: x self-update`。
- 检查结果缓存到 `~/.devbox-tui/update_check.json`，默认每 24 小时最多请求一次。
- 配置项（`~/.devbox-tui/config.json`）：
  - `check_updates`：默认 `true`，设为 `false` 关闭启动检查。
  - `update_check_interval_hours`：默认 `24`，范围 1–8760。
- 环境变量：`DEVBOX_TUI_CHECK_UPDATES=0` 关闭，`DEVBOX_TUI_UPDATE_CHECK_INTERVAL_HOURS=<小时>` 调整间隔。

### 自更新流程

1. 请求 `https://api.github.com/repos/jaspercliff/devbox-tui/releases/latest`。
2. 比较 `tag_name` 与编译期版本 `CARGO_PKG_VERSION`。
3. 按当前 OS / 架构 / libc（编译期 target）选择 `devbox-tui-<target>`。
4. 下载该二进制与 `checksums.txt`，用 `ring` 的 SHA-256 校验，不匹配直接中止。
5. 写入目标可执行文件同目录下的临时文件并设为 `0755`，再 `rename` 覆盖真实路径（会解析 `x -> devbox-tui` 软链接），实现原子替换。

> 注意：`self-update` 需要当前二进制所在目录可写。通过 apt / dnf / Homebrew 安装在系统或包管理目录时，请优先使用 `apt` / `dnf` / `brew` 升级。

## 3. 一次性仓库配置

发布前需要完成以下配置（只需一次）：

### 3.1 GitHub Pages（APT / DNF 仓库托管）

1. 首次发布会自动创建 `gh-pages` 分支。
2. 在仓库 **Settings → Pages** 选择 **Deploy from a branch**：分支 `gh-pages`，目录 `/ (root)`。
3. 发布地址：
   - APT：`https://jaspercliff.github.io/devbox-tui/apt`
   - DNF：`https://jaspercliff.github.io/devbox-tui/rpm/<arch>`
   - 公钥：`https://jaspercliff.github.io/devbox-tui/apt/key.gpg`（二进制）与 `key.asc`（ASCII armored）

`gh-pages` 目录结构：

```text
apt/
  key.gpg / key.asc
  pool/main/d/devbox-tui/*.deb
  dists/stable/{Release,InRelease,Release.gpg}
  dists/stable/main/binary-amd64/{Packages,Packages.gz}
  dists/stable/main/binary-arm64/{Packages,Packages.gz}
rpm/
  x86_64/*.rpm + repodata/
  aarch64/*.rpm + repodata/
.nojekyll
```

### 3.2 Secrets

| Secret | 是否必需 | 用途 |
| --- | --- | --- |
| `HOMEBREW_TAP_TOKEN` | 更新 tap 时需要 | 对 `jaspercliff/homebrew-tap` 有 `contents: write` 权限的 PAT（fine-grained 或 classic 均可） |
| `GPG_PRIVATE_KEY` | 仓库签名需要 | ASCII-armored、无口令的 GPG 私钥，用于签名 APT `InRelease` / `Release.gpg`、RPM 包与 DNF `repomd.xml.asc` |

GitHub Release 与 GHCR 推送使用自动提供的 `GITHUB_TOKEN`，无需额外 secret（需要在仓库设置中允许 Actions 写入 Packages；默认允许）。首次推送镜像后，如需匿名 `docker pull`，到仓库 **Packages → devbox-tui → Package settings** 将可见性设为 **Public**。

Homebrew tap 仓库需要提前存在：`https://github.com/jaspercliff/homebrew-tap`，公式写入其 `Formula/devbox-tui.rb`。

#### 生成仓库签名密钥

```bash
export GNUPGHOME="$(mktemp -d)"
chmod 700 "$GNUPGHOME"
gpg --batch --passphrase '' --quick-generate-key \
  "devbox-tui repository signing <jaspercliff@users.noreply.github.com>" ed25519 sign 2y
KEY_ID="$(gpg --batch --with-colons --list-secret-keys |
  awk -F: '/^sec:/ {print $5; exit}')"
gpg --batch --armor --export-secret-keys "$KEY_ID" > devbox-tui-signing.asc
gpg --batch --armor --export "$KEY_ID" > devbox-tui-public.asc
```

将 `devbox-tui-signing.asc` 内容保存为仓库 secret `GPG_PRIVATE_KEY`，然后删除本地临时文件。不要给私钥设置口令（CI 使用 `--pinentry-mode loopback` 且无口令输入）。

未配置 `GPG_PRIVATE_KEY` 时 workflow 会给出 warning 并发布**未签名**仓库，此时用户需按 [安装文档](installation.md) 使用 `[trusted=yes]` 或关闭 `gpgcheck` / `repo_gpgcheck`。

> 仓库中的 `LICENSE` 为 MIT；如后续更改许可证，请同步修改 `packaging/build-linux-packages.sh`、`packaging/render-homebrew-formula.sh` 与 `Cargo.toml` 中的 `license`。

## 4. 发布步骤

1. 更新版本号（`Cargo.toml` 的 `package.version`，并运行一次 `cargo check` 更新 `Cargo.lock` 中 `devbox-tui` 的版本）。
2. 确认本地检查通过：

   ```bash
   cargo fmt --all -- --check
   cargo clippy --all-targets -- -D warnings
   cargo test --all-targets
   bash -n install.sh packaging/*.sh
   ```

3. 提交并打 tag：

   ```bash
   git commit -am "chore: release v0.2.0"
   git tag v0.2.0
   git push origin main --tags
   ```

4. 在 GitHub Actions 观察 **Release** workflow：
   - 6 个构建矩阵全部成功；
   - `release` job 生成 `checksums.txt` 并创建 Release，随后更新 Homebrew tap；
   - `docker` job 推送 GHCR 镜像；
   - `repos` job 推送 `gh-pages`。
5. 发布后验证：

   ```bash
   x --version
   x --check-update
   curl -fsSL https://github.com/jaspercliff/devbox-tui/releases/latest/download/checksums.txt
   docker run --rm ghcr.io/jaspercliff/devbox-tui:latest --version
   ```

带 `-` 的 tag（如 `v0.2.0-rc1`）会被标记为 GitHub prerelease；Linux 包版本会转换为 `0.2.0~rc1`。

## 5. 本地构建各分发产物

### 预编译二进制压缩包

```bash
cargo build --release --locked
mkdir -p staging
cp target/release/devbox-tui staging/devbox-tui
tar -czf /tmp/devbox-tui-$(rustc -vV | awk '/host:/ {print $2}').tar.gz -C staging devbox-tui
```

### deb / rpm

需要 Linux 环境（Ubuntu 安装 `rpm`；Debian 自带 `dpkg-deb`）：

```bash
mkdir -p dist
# 先放入 dist/devbox-tui-x86_64-unknown-linux-gnu 与 dist/devbox-tui-aarch64-unknown-linux-gnu
bash packaging/build-linux-packages.sh 0.2.0 dist
```

### APT / DNF 仓库

需要 `dpkg-dev`、`createrepo_c`、`gnupg`、`rpm`：

```bash
bash packaging/publish-repos.sh dist pages
# 或带签名：
GPG_PRIVATE_KEY="$(cat devbox-tui-signing.asc)" bash packaging/publish-repos.sh dist pages
```

### Homebrew 公式

```bash
bash packaging/render-homebrew-formula.sh 0.2.0 dist/checksums.txt > devbox-tui.rb
```

### Docker 镜像

本地需要先准备与 workflow 相同的构建上下文：

```bash
mkdir -p docker/linux-amd64 docker/linux-arm64
cp dist/devbox-tui-x86_64-unknown-linux-musl docker/linux-amd64/devbox-tui
cp dist/devbox-tui-aarch64-unknown-linux-musl docker/linux-arm64/devbox-tui
docker buildx build --platform linux/amd64,linux/arm64 \
  -f packaging/docker/Dockerfile -t devbox-tui:local .
```

## 6. 安装脚本

根目录的 `install.sh` 默认从 GitHub Release 下载最新预编译二进制（Linux 优先 musl 静态版），并用 `checksums.txt` 校验 SHA-256；指定 `--from-source` 时回退到本地 `cargo build --release --locked`。脚本支持 `--version`、`INSTALL_DIR`、`DEVBOX_ALIAS` 等配置，详见 [安装文档](installation.md)。
