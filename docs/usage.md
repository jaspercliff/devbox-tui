# 使用指南

## 启动

```bash
devbox-tui              # 恢复上次会话
devbox-tui docker       # 直接进入 Docker 模块（支持 todo|docker|http|git|utils 或 1-5）
x http                  # 使用短命令直接进入 HTTP 模块
devbox-tui --help       # 查看命令行帮助
x --version             # 查看版本（devbox-tui <version>）
x --check-update        # 检查 GitHub 最新 release
x self-update           # 下载、校验并自更新到最新版本（--check / --force）
```

启动时会在后台检查一次新版本（默认每 24 小时最多请求一次，结果通过 Toast 提示，可在配置或环境变量中关闭），详见 [配置文档](configuration.md#配置文件)。

> 模块会基于启动时所在的工作目录工作：Git 模块读取当前目录所在仓库，HTTP 模块自动发现当前目录或上级目录中的 OpenCollection，从容器拷文件默认保存到启动目录。建议在目标仓库 / 请求集合目录中启动。

## 模块文档

| 模块 | 文档 |
| --- | --- |
| `1` Todo | [Todo 待办与集合](modules/todo.md) |
| `2` Docker | [Docker](modules/docker.md) |
| `3` HTTP | [HTTP 客户端](modules/http.md) · [进阶指南](http-guide.md) |
| `4` Git | [Git](modules/git.md) |
| `5` Utils | [Utils 常用工具](modules/utils.md) |

更详细的键位与 `:` 命令参见 [键位与命令完整手册](keybindings.md)。

## 全局键位

| 按键 | 作用 |
| --- | --- |
| `1`–`5` | 切换标签页：todo / docker / http / git / utils |
| `Ctrl+P` | 打开 Telescope 全局模糊搜索（跨 Tabs / HTTP 请求 / Docker 容器 / Git 分支 / Utils 工具跳转） |
| `:` | 命令模式（如 `:q`、`:add 标题`、`:pull nginx`、`:send`、`:commit msg`），`↑`/`↓` 回溯历史命令 |
| `?` | 打开 / 关闭帮助浮窗（按当前标签 + 焦点动态显示可用键位） |
| `q` / `Ctrl+C` | 退出（自动保存会话） |
| `Ctrl+h/j/k/l` | 在模块内窗格之间移动焦点 |
| `Esc` | 取消当前输入 / 弹窗 / 过滤（Todo 正常模式下清除标题过滤） |

## Telescope 全局搜索（`Ctrl+P`）

| 按键 | 作用 |
| --- | --- |
| 输入字符 | 多关键词空格分词模糊过滤 |
| `↑` / `↓` / `Ctrl+j` / `Ctrl+k` | 上下移动候选 |
| `Enter` | 跳转到选中目标（自动切换 Tab 并定位条目） |
| `Esc` | 关闭浮窗 |

## 鼠标操作

界面上的元素都可以直接用鼠标点击：

| 区域 | 单击 | 双击 |
| --- | --- | --- |
| 顶部标签栏 `1:todo` … `5:utils` | 切换标签页 | — |
| 底部状态栏 `?` / `:` | 打开帮助 / 进入命令模式 | — |
| 右下角提示（toast） | 关闭提示 | — |
| 弹窗遮罩 | 下层控件不响应点击 | — |
| **Todo** 集合栏 / 看板列标题 / 看板条目 / 归档列表 | 切换焦点、选中集合、列或待办 | 进入看板 / 编辑待办标题 |
| **Docker** 子标签 / 容器-镜像等列表行 / 详情页 Logs-Inspect-Stats | 切换子标签、选中行、切换详情页 | 编辑 / 执行当前项 |
| **HTTP** 侧栏 Collections-History / 请求与响应标签 / Params-Headers-Form 行 / `▶ Send` 按钮 | 切换标签、选中行（双击编辑行）、发送请求 | URL 输入框进入编辑、Raw Body 进入编辑 |
| **Git** Files/Branches/Log/Graph/Stashes/Worktrees 标签 / 列表行 / 详情窗格 | 切换子标签、选中并加载 Diff、切换焦点 | 分支：Checkout；文件：冲突菜单；Worktree：切换仓库 |
| **Utils** 顶部工具标签 / 输入与输出窗格 / 端口列表 | 切换工具、切换焦点、选中端口 | 输入窗格进入编辑；端口列表触发 Kill 确认 |
| 各模块确认 / 输入弹窗 | 点击按钮即确认或取消 | — |

看板中的待办仍支持按住左键拖拽到任意位置 / 列。

## 会话恢复

退出后再次启动会回到上次的状态：

- 停留在哪个标签页（`1`–`5`）
- Todo：当前集合、焦点、选中列与列表选中项
- Docker：选中的容器、当前子标签、是否开启 Compose 分组
- HTTP：工作区目录、侧栏选中的集合请求、当前请求的方法与 URL、侧栏焦点与折叠目录（如可用）
- Git：当前子视图（Files / Branches / Log / Graph / Stashes / Worktrees）、焦点、当前仓库路径与已注册的仓库列表
- 命令行历史（在 `:` 模式下按 `↑` / `↓` 回溯）

会话在退出时保存，并按 `session_save_secs` 自动落盘一次（`~/.devbox-tui/session.json`），意外退出也能恢复大部分状态。

## 已知限制

- Docker 模块需要本机 Docker daemon 可访问；daemon 未启动时页面会显示 Disconnected，按 `r` 重试。
- 从容器拷文件（`y`）只取 tar 流中的第一个普通文件，不递归目录；目标为启动时所在的工作目录。
- 运行容器（`N`）不会自动拉取镜像，镜像不存在时请先用 `p` 拉取。
- Git 的 Pull / Push 依赖本机已配置好的 git 凭据与远端。
- HTTP 模块仅支持 OpenCollection 1.0 YAML 工作区，不提供导入 / 导出或与 Bruno / Postman 同步；在包含多个集合的父目录启动时，子集合最多向下扫描两层。
- 剪贴板复制依赖系统命令：macOS 使用 `pbcopy`，Linux 使用 `xclip`（X11）；Wayland 或未安装相应工具的环境可能复制失败。
- 系统桌面通知依赖 `osascript`（macOS）或 `notify-send`（Linux）；缺少时仅显示应用内提醒。
