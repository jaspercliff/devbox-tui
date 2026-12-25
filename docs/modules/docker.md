# Docker（`2`）

支持 Docker、Podman 与远程 Docker context；其余模块不依赖 Docker。

## 后端与连接

- 自动发现：本地 Docker socket、`$DOCKER_HOST` / `$CONTAINER_HOST`、`~/.docker/config.json` 中的 contexts（含 TLS 证书与 `ssh://` 上下文）、本机 Podman socket（`$XDG_RUNTIME_DIR/podman/podman.sock`、`~/.local/share/containers/podman/machine/podman.sock`、`/var/run/podman/podman.sock`）
- `B` 打开连接选择器（也支持 `:context` / `:backend`），切换后自动重连并刷新所有资源；当前连接会持久化到会话
- `ssh://` 上下文通过建立本地 Unix socket 端口转发接入；TLS context 支持 `tlsCA` / `tlsCert` / `tlsKey` / `tlsVerify`
- 进入容器 Shell（`e`）与 Compose 命令会继承当前连接的 CLI 与环境变量（`DOCKER_HOST` / `DOCKER_CONTEXT` / `CONTAINER_HOST` / `DOCKER_CERT_PATH`）

## 功能

- 容器：状态列表、实时日志跟随（`l` / `f`，`logs -f` 流式追加，`f` 开关自动跟随）、日志搜索（`/`）、Inspect（`I`）、资源统计（`S`，CPU/内存仪表 + 历史 Sparkline）、启动/停止/暂停/重启/删除、进入 Shell（`e`，交互式 `<cli> exec -it <id> <shell>`，退出后回到 TUI 并自动刷新）与执行命令（`E`）
- **容器文件浏览器**：`y` 打开选中容器的文件浏览器，可浏览子目录、返回上级、标记多个文件/目录（`Space` / `a`）、`/` 跳转绝对路径、`y`/`c` 批量拷贝到当前工作目录；完整解析 tar 中的所有条目（含 PAX / GNU 长文件名、目录递归），保留相对目录结构并阻止路径穿越与覆盖已有文件
- **Compose 项目视图**：`m` 进入 Compose 项目列表，`o` 在容器页按 `com.docker.compose.project` 分组排序；项目级操作 `u`（`compose up -d`）、`d` / `x`（`compose down`，带确认）、`R`（`compose restart`）、`l`（`compose logs -f` 项目日志流）。命令通过 `com.docker.compose.project.working_dir` 定位 compose 文件目录，不阻塞 TUI 并展示完整输出
- **清理（Prune）**：`X` 对当前子标签执行清理（已停止容器 / 悬空镜像 / 未使用卷 / 未使用网络），带确认弹窗并提示回收空间
- **网络 / 卷列表**：`n` 查看网络（Driver、Scope、Subnet、Gateway、Internal、容器数），`v` 查看卷（Driver、Size、Refs、Created、Mountpoint），`x` 删除
- **创建并运行容器表单**：`N` 填写镜像、名称、端口映射（`8080:80`）、环境变量（`K=V,K2=V2`）、命令，回车即创建并启动
- 镜像：`i` 查看镜像列表与详情、`p` 拉取镜像（顶部显示实时拉取进度 `⇣`）、`x` 删除
- 子标签切换：`c` 容器、`i` 镜像、`n` 网络、`v` 卷、`m` Compose 项目

## 键位

| 按键 | 作用 |
| --- | --- |
| `c` / `i` / `n` / `v` / `m` | 容器 / 镜像 / 网络 / 卷 / Compose 项目 |
| `B` | 切换后端 / Docker context / Podman |
| `j` / `k`、`g` / `G` | 移动选中 |
| `s` / `R` / `P` | 启动或停止 / 重启 / 暂停或恢复（容器）；`R` 重启项目（Compose） |
| `u` / `d` / `l` | Compose `up -d` / `down` / `logs -f`（Compose 项目页） |
| `x` / `X` | 删除选中项（Compose 页为 down）/ Prune 清理当前子标签 |
| `y` | 打开容器文件浏览器（容器页） |
| `o` | 切换 Compose 分组视图（容器） |
| `N` | 创建并运行容器表单 |
| `e` / `E` | 进入容器交互式 Shell / 执行单条命令（`sh -c`） |
| `l` / `I` / `S` | 日志 / Inspect / 资源统计 |
| `f`、`/` | 日志跟随开关（`logs -f` 流式）、日志搜索 |
| `p` | 拉取镜像（镜像子标签，显示进度） |
| `C-h` / `C-l` | 焦点切到列表 / 详情 |

### 文件浏览器键位

| 按键 | 作用 |
| --- | --- |
| `j` / `k`、`g` / `G` | 上下移动 / 跳到首尾 |
| `Enter` / `l` / `→` | 进入目录；对文件切换标记 |
| `h` / `←` / `Backspace` | 返回上级目录 |
| `Space` / `a` | 标记当前项 / 全选或取消全选当前目录 |
| `/` | 输入容器内绝对路径跳转 |
| `y` / `c` | 拷贝标记项（未标记则拷贝当前项）到当前工作目录 |
| `Esc` / `q` | 关闭浏览器 |

## 常用命令

- `:r` / `:refresh`：刷新全部资源
- `:compose`：切换 Compose 分组视图
- `:projects` / `:compose-projects`：打开 Compose 项目视图
- `:cup` / `:cdown` / `:crestart` / `:clogs`：Compose 项目 up / down / restart / logs
- `:context [名称]` / `:backend [名称]`：打开连接选择器或直接切换连接
- `:networks`（`:nets`）/ `:volumes`（`:vols`）：切换网络 / 卷视图
- `:pull [镜像]`：拉取镜像
- `:exec [命令]`：在选中容器执行交互命令
- `:cp [路径]`：打开容器文件浏览器（可带起始路径）
- `:run`：打开创建并运行容器表单
- `:prune`：清理当前子标签的未使用资源
