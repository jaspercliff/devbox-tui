# 使用指南

## 启动

```bash
xdeck              # 恢复上次会话
xdeck git          # 直接进入 Git 模块（支持 todo|docker|http|git|github|utils|ssh）
x http             # 使用短命令直接进入 HTTP 模块
x --help           # 查看命令行帮助
x --version        # 查看版本（xdeck <version>）
x update           # 下载、校验并自更新到最新版本（--check 仅检查，--force 强制重装）
```

完整参数（包括模块直达、更新与 `x api sync`）见 [命令行（CLI）](cli.md)。

启动时会在后台检查一次新版本（默认每 24 小时最多请求一次，结果通过 Toast 提示，可在配置或环境变量中关闭），详见 [配置文档](configuration.md#配置文件)。

> 模块会基于启动时所在的工作目录工作：Git 模块读取当前目录所在仓库，从容器拷文件默认保存到启动目录；HTTP 模块若配置了 `http_work_dir`（或 `XDECK_HTTP_WORK_DIR`）则固定打开该目录、无需切换到集合目录，否则自动发现当前目录或上级目录中的 OpenCollection。未配置固定工作目录时建议在目标仓库 / 请求集合目录中启动。

## 模块文档

| 模块 | 文档 |
| --- | --- |
| `1` Todo | [Todo 待办与集合](modules/todo.md) |
| `2` Docker | [Docker](modules/docker.md) |
| `3` HTTP | [HTTP 客户端](modules/http.md) · [进阶指南](http-guide.md) |
| `4` Git | [Git](modules/git.md) |
| `5` GitHub | [GitHub](modules/github.md) |
| `6` Utils | [Utils 常用工具](modules/utils.md) |
| `7` SSH | [SSH 远程连接](modules/ssh.md) |

更详细的键位与 `:` 命令参见 [键位与命令完整手册](keybindings.md)。

## 全局键位

| 按键 | 作用 |
| --- | --- |
| `1`–`7` | 切换标签页：todo / docker / http / git / github / utils / ssh |
| `Ctrl+P` | 打开 Telescope 全局模糊搜索（跨 Tabs / HTTP 请求与历史 / Docker 容器 / Git 分支与文件 / Todo 待办 / Utils 工具 / SSH 主机跳转） |
| `:` | 命令模式（如 `:q`、`:add 标题`、`:pull nginx`、`:send`、`:commit msg`），`↑`/`↓` 回溯历史命令 |
| `?` | 打开 / 关闭右下角帮助浮窗（合并全局键位、`Space` 键位与当前标签 + 焦点键位，`↑` / `↓` / `j` / `k` 滚动） |
| `q` / `Ctrl+C` | 退出（自动保存会话） |
| `Ctrl+h/j/k/l` | 在模块内窗格之间移动焦点 |
| `Esc` | 取消当前输入 / 弹窗 / 过滤（Todo 正常模式下清除标题过滤） |

上表中的全局键位（除保底退出的 `Ctrl+C`）均可在 `~/.xdeck/config.json` 的 `keymap` 中覆盖，帮助浮窗（`?`）会自动显示当前生效键位；详见[配置与数据文件](configuration.md#全局键位配置)。

## Telescope 全局搜索（`Ctrl+P`）

| 按键 | 作用 |
| --- | --- |
| 输入字符 | 多关键词空格分词模糊过滤 |
| `↑` / `↓` / `Ctrl+j` / `Ctrl+k` | 上下移动候选 |
| `Enter` | 跳转到选中目标（自动切换 Tab 并定位条目：Git 分支/文件、HTTP 历史、Todo 待办等） |
| `Esc` | 关闭浮窗 |

## 鼠标操作

界面上的元素都可以直接用鼠标点击：

| 区域 | 单击 | 双击 |
| --- | --- | --- |
| 顶部标签栏 `1:todo` … `7:ssh` | 切换标签页 | — |
| 底部命令行 | 进入命令模式 | — |
| 右下角提示（toast） | 关闭提示 | — |
| 弹窗遮罩 | 下层控件不响应点击 | — |
| **Todo** 集合栏 / 看板列标题 / 看板条目 / 归档列表 | 切换焦点、选中集合、列或待办 | 进入看板 / 编辑待办标题 |
| **Docker** 子标签 / 容器-镜像-网络-卷-Compose 列表行 / 详情页 Logs-Inspect-Stats | 切换子标签、选中行（Compose 行加载项目日志）、切换详情页 | 编辑 / 执行当前项 |
| **Docker** 文件浏览器条目 / 弹窗按钮（Copy、Goto、Compose 项目操作）/ 连接选择器行 | 选中文件条目、触发拷贝或路径跳转、执行项目操作、选中连接 | — |
| **HTTP** 侧栏 Collections-History / 请求与响应标签 / Params-Headers-Form 行 / `▶ Send` 按钮 | 切换标签、选中行（双击编辑行）、发送请求 | URL 输入框进入编辑、Raw Body 进入编辑 |
| **Git** Files/Branches/Stashes/Worktrees 标签（Log 列表常驻左侧底部）/ 列表行 / 详情窗格 / 提交信息框 | 切换子视图、选中并加载 Diff、切换焦点（点击 Log 列表行即聚焦 Log 并显示提交详情）；Log 详情中点击变更文件显示该文件对比；Stashes 详情点击文件树查看单文件 diff；Files 视图点击 `Commit Message` 框聚焦输入 | 分支：Checkout；文件：冲突菜单；Worktree：切换仓库；Stashes 文件树：查看文件 diff |
| **Utils** 顶部工具标签 / 输入与输出窗格 / 端口列表 | 切换工具、切换焦点、选中端口 | 输入窗格进入编辑；端口列表触发 Kill 确认 |
| **GitHub** 子视图胶囊（Summary / Pulls / Issues / Actions）/ 列表行 / 列表与详情窗格 / 贡献色块与年份行 | 切换子视图、选中并加载详情、切换焦点、选中日期或年份（弹窗打开时点击被遮罩吞掉） | — |
| **SSH** Collections / Hosts / Port forwards 列表行 / 右侧动作栏 / File Transfer 弹框 | 切换窗格与选中项、执行 Connect / Command / Transfer / Forward / Reload / Filter / Copy 与集合管理、点击路径栏或 `[ ]` 勾选列 | 集合行进入主机列表、主机行连接、转发行停止；传输弹框双击目录进入、双击文件切换勾选 |
| 各模块确认 / 输入弹窗 | 点击按钮即确认或取消 | — |

右下角出现红色 **Error** 提示时，按 `y` 可把完整报错信息复制到剪贴板（会优先于当前模块的 `y` 键；复制成功提示「已复制报错信息到剪贴板」，失败会提示原因）。各模块视图中内联显示的报错也支持 `y` 复制：HTTP 响应错误、Docker Stats / 镜像详情错误、Git 非仓库错误与 worktree / 分支删除被拒弹窗、Utils JSON / Base64 / JWT 解析错误。

看板中的待办仍支持按住左键拖拽到任意位置 / 列。

## 会话恢复

退出后再次启动会回到上次的状态：

- 停留在哪个标签页（`1`–`7`）
- Todo：当前集合、焦点、选中列与列表选中项、标题与标签过滤条件（在 Git 仓库中启动时会确保归档下方存在该仓库的独立集合，并始终默认选中它（上次停留在其它集合 / 其它仓库集合时也一样））
- Docker：选中的容器、当前子标签、是否开启 Compose 分组、折叠的 Compose 项目、当前 Docker 连接（context / Podman / 远程后端）
- HTTP：工作区目录、侧栏选中的集合请求、当前请求的方法与 URL、侧栏焦点与折叠目录（如可用）；会话按 `http_workspace` 隔离，换到别的集合目录不会恢复上一个工作区的编辑状态
- Git：当前子视图（Files / Branches / Log / Stashes / Worktrees）、Log 显示方式（Graph / 列表）、焦点（列表 / 详情 / 提交信息框）、目录分组开关与折叠目录、当前仓库路径与已注册的仓库列表
- GitHub：子视图（Summary / Pulls / Issues / Actions）与 Pulls / Issues 过滤条件
- SSH：选中的主机、最近连接别名、主机集合（含父子层级与当前集合）、主机备注；手动添加的连接另存于 `~/.xdeck/ssh_hosts.json`，不保存密码或密钥内容
- 命令行历史（在 `:` 模式下按 `↑` / `↓` 回溯）

Utils 的工具选择与输入 / 输出不做会话持久化，退出后重新进入不会恢复上次内容。

会话在退出时保存，并按 `session_save_secs` 自动落盘一次（`~/.xdeck/session.json`），意外退出也能恢复大部分状态。

## 已知限制

- Docker 模块需要当前所选后端可访问（本机 daemon、Podman socket 或远程 context）；连接不可用时页面会显示 Disconnected，按 `r` 重试或按 `b` 切换连接。
- 容器文件浏览器（`f`）拷贝目标固定为启动时所在的工作目录，若目标位置已存在同名文件会中止拷贝并报错（避免覆盖）；tar 流中的符号链接、设备文件等非普通文件条目不会写出。
- 运行容器（`N`）不会自动拉取镜像，镜像不存在时请先用 `p` 拉取。
- Git 的 Pull / Push 依赖本机已配置好的 git 凭据与远端。
- GitHub 模块依赖本机安装并登录的 `gh` CLI（`gh auth login`）与网络；列表最多显示最近 30 条，合并 / 关闭 / 评论 / 新建 Issue 等写操作需要对应仓库权限。
- HTTP 模块仅支持 OpenCollection 1.0 YAML 工作区，不提供导入 / 导出或与 Bruno / Postman 同步；在包含多个集合的父目录启动时，子集合最多向下扫描两层。
- Utils 的 KillPort 依赖系统 `lsof` 列出监听端口并通过 `kill` 结束进程；未安装 `lsof` 或无目标进程权限时该工具不可用。
- SSH 模块依赖本机 `ssh` 客户端与已配置好的密钥 / `ssh-agent`；双栏文件传输仅支持普通文件，不传输目录或符号链接。
- 剪贴板复制依赖系统命令：macOS 使用 `pbcopy`，Linux 使用 `xclip`（X11）；Wayland 或未安装相应工具的环境可能复制失败。
- 系统桌面通知依赖 `osascript`（macOS）或 `notify-send`（Linux）；缺少时仅显示应用内提醒。
