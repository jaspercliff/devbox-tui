# Docker（`2`）

支持 Docker、Podman 与远程 Docker context；其余模块不依赖 Docker。键位遵循 Neovim 风格：`Space` 为 leader，`[` / `]` 切换子视图或详情标签，`dd` / `x` 删除，`gg` / `G` 首尾。

## 后端与连接

- 自动发现：本地 Docker socket、`$DOCKER_HOST` / `$CONTAINER_HOST`、`~/.docker/config.json` 中的 contexts（含 TLS 证书与 `ssh://` 上下文）、本机 Podman socket（`$XDG_RUNTIME_DIR/podman/podman.sock`、`~/.local/share/containers/podman/machine/podman.sock`、`/var/run/podman/podman.sock`）
- `Space b` 打开连接选择器（也支持 `:context` / `:backend`），切换后自动重连并刷新所有资源；当前连接会持久化到会话
- `ssh://` 上下文通过建立本地 Unix socket 端口转发接入；TLS context 支持 `tlsCA` / `tlsCert` / `tlsKey` / `tlsVerify`
- 进入容器 Shell（`Space e`）与 Compose 命令会继承当前连接的 CLI 与环境变量（`DOCKER_HOST` / `DOCKER_CONTEXT` / `CONTAINER_HOST` / `DOCKER_CERT_PATH`）

## 功能

- 容器：状态列表、实时日志跟随（`Space F` 开关自动跟随）、日志搜索（`/` 后 `n` / `N` 跳转匹配）、**日志落盘**（`Space w` 或 `:savelogs [路径]`，将当前缓冲的容器 / Compose 项目日志写入文件，默认生成 `xdeck-logs-<名称>-<时间戳>.log`）、Inspect（`Space i`）、资源统计（`Space s` 详情标签，CPU/内存仪表 + 历史 Sparkline）、启动/停止（`Space s`）/暂停（`Space p`）/重启（`Space R`）/删除（`dd` / `x`）、进入 Shell（`Space e`，交互式 `<cli> exec -it <id> <shell>`，退出后回到 TUI 并自动刷新）与执行命令（`Space E`）
- **容器文件浏览器**：`Space f` 打开选中容器的文件浏览器，可浏览子目录、返回上级、用 `v` / `Space` 标记多个文件/目录、`V` 全选、`/` 跳转绝对路径、`y` 批量拷贝到当前工作目录；完整解析 tar 中的所有条目（含 PAX / GNU 长文件名、目录递归），保留相对目录结构并阻止路径穿越与覆盖已有文件
- **Compose 目录树**：容器页 `Space t` 切换目录树分组（按 `com.docker.compose.project` 把容器收进项目目录，如 `blog` 下展开 `web` / `server`，无项目的容器归到 `Standalone`）。目录行显示 `▾/▸ 项目名 (running/total)`，`Enter` / `l` / 单击目录行折叠展开，双击容器行进入日志详情；折叠状态持久化到会话。出现过一次的项目目录会保留，即使容器全部停止或移除，目录结构不会随刷新抖动
- **Compose 项目视图**：`Space m` 进入 Compose 项目列表；项目级操作 `Space u`（`compose up -d`）、`Space d`（`compose down`，带确认）、`Space R`（`compose restart`）、`Space l`（`compose logs -f` 项目日志流）。命令通过 `com.docker.compose.project.working_dir` 定位 compose 文件目录，不阻塞 TUI 并展示完整输出
- **状态自动刷新**：容器列表每 12 个 tick（默认约 3 秒）轮询一次 `list_containers`，运行状态、重启次数、端口等自动更新；只刷容器列表，不重复拉取镜像 / 网络 / 卷。弹窗、输入框、搜索期间暂停轮询，选中项按容器 ID 或目录名保持稳定
- **清理（Prune）**：`Space X` 对当前子标签执行清理（已停止容器 / 悬空镜像 / 未使用卷 / 未使用网络），带确认弹窗并提示回收空间
- **网络 / 卷列表**：`Space n` 查看网络（Driver、Scope、Subnet、Gateway、Internal、容器数），`Space v` 查看卷（Driver、Size、Refs、Created、Mountpoint），`dd` / `x` 删除
- **创建并运行容器表单**：`Space N` 填写镜像、名称、端口映射（`8080:80`）、环境变量（`K=V,K2=V2`）、命令，回车即创建并启动
- 镜像：`Space i` 查看镜像列表与详情、`Space p` 拉取镜像（顶部显示实时拉取进度 `⇣`）、`dd` / `x` 删除
- 子标签切换：`[` / `]` 或 `Space c` 容器、`Space i` 镜像、`Space n` 网络、`Space v` 卷、`Space m` Compose 项目
- 详情标签切换：详情焦点下 `[` / `]`，或 `Space l` 日志 / `Space i` Inspect / `Space s` 资源统计

## 键位

### 通用

| 按键 | 作用 |
| --- | --- |
| `Space` | leader 前缀 |
| `[` / `]` | 列表焦点：循环子标签（容器 / 镜像 / 网络 / 卷 / Compose）；详情焦点：循环详情标签（Logs / Inspect / Stats） |
| `Space c` / `i` / `n` / `v` / `m` | 切换到容器 / 镜像 / 网络 / 卷 / Compose 项目视图 |
| `j` / `k`、`gg` / `G` | 移动选中 / 滚动（`gg` 首、`G` 尾） |
| `Ctrl+d` / `Ctrl+u` | 详情或列表半页滚动 |
| `Tab`、`Ctrl+h/j/k/l`、`Ctrl+w` + `h/j/k/l/w` | 列表 / 详情焦点切换 |
| `l`（列表焦点） | 打开光标下项目（目录折叠 / 进入详情 / Compose 日志） |
| `Space s` / `Space R` / `Space p` | 启动或停止 / 重启 / 暂停或恢复（容器）；`Space R` 重启项目（Compose）；`Space p` 拉取镜像（镜像页） |
| `Space u` / `Space d` / `Space l` | Compose `up -d` / `down` / `logs -f`（Compose 项目页） |
| `dd` / `x` / `Delete` | 删除选中项（Compose 页为 down，需确认） |
| `Space X` | Prune 清理当前子标签未使用资源（需确认） |
| `Space b` | 切换后端 / Docker context / Podman |
| `Space N` | 创建并运行容器表单 |
| `Space e` / `Space E` | 进入容器交互式 Shell / 执行单条命令（`sh -c`） |
| `Space t`（容器） | 切换 Compose 目录树分组 |
| `Space f`（容器） | 打开容器文件浏览器 |
| `Space w` | 保存当前容器 / Compose 项目日志到文件（弹窗可改路径，支持 `~` 与绝对/相对路径） |
| `Space F` / `Space C` | 日志跟随开关（`logs -f` 流式）/ 清空当前日志缓冲 |
| `Space r` | 刷新全部资源 |
| `Space l` / `Space i` / `Space s`（详情焦点） | 切到日志 / Inspect / 资源统计 |
| `Enter` | 目录行：折叠 / 展开项目目录；容器行：进入日志详情 |
| `/` | 列表焦点：过滤当前列表；详情日志：搜索日志 |
| `n` / `N` | 跳到下一个 / 上一个日志搜索匹配 |
| `Esc` | 清除列表过滤或日志搜索 |

### 文件浏览器键位

| 按键 | 作用 |
| --- | --- |
| `j` / `k`、`gg` / `G` | 上下移动 / 跳到首尾 |
| `Enter` / `l` / `→` | 进入目录；对文件切换标记 |
| `h` / `←` / `Backspace` | 返回上级目录 |
| `v` / `Space` | 标记 / 取消标记当前项 |
| `V` | 全选或取消全选当前目录 |
| `/` | 输入容器内绝对路径跳转 |
| `y` | 拷贝标记项（未标记则拷贝当前项）到当前工作目录 |
| `Esc` / `q` | 关闭浏览器 |

## 常用命令

- `:r` / `:refresh`：刷新全部资源
- `:compose`：切换 Compose 目录树
- `:projects` / `:compose-projects`：打开 Compose 项目视图
- `:cup` / `:cdown` / `:crestart` / `:clogs`：Compose 项目 up / down / restart / logs
- `:context [名称]` / `:backend [名称]`：打开连接选择器或直接切换连接
- `:networks`（`:nets`）/ `:volumes`（`:vols`）：切换网络 / 卷视图
- `:pull [镜像]`：拉取镜像
- `:exec [命令]`：在选中容器执行交互命令
- `:cp [路径]`：打开容器文件浏览器（可带起始路径）
- `:savelogs [路径]` / `:wlogs [路径]`：保存当前容器 / Compose 项目日志到文件（带路径直接写盘，省略路径则打开输入弹窗）
- `:run`：打开创建并运行容器表单
- `:prune`：清理当前子标签的未使用资源
