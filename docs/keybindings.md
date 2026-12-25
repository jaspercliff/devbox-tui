# 键位与命令完整手册（Keybindings & Commands）

> 各模块的详细功能与键位见 [模块文档](README.md#模块文档)，鼠标操作与全局使用说明见 [使用指南](usage.md)。本文档汇总全局快捷键、各模块常用命令与 `:` 命令行。

## 1. 全局快捷键（Normal 模式）

| 按键 | 功能 |
| :--- | :--- |
| `1` – `5` | 切换工作区：`1:todo` / `2:docker` / `3:http` / `4:git` / `5:utils` |
| `Ctrl+P` | 打开 **Telescope 全局模糊搜索**（跨 Tab、HTTP 请求、Docker 容器、Git 分支、Utils 工具） |
| `:` | 进入命令行模式（支持 `↑` / `↓` 历史回溯） |
| `?` | 打开 / 关闭上下文敏感的帮助浮窗 |
| `Ctrl+h/j/k/l` | 在当前模块各窗格之间移动焦点 |
| `Esc` | 退出 `INSERT`/`SEARCH` 模式或关闭浮窗 |
| `q` / `Ctrl+C` | 保存会话并退出 |

## 2. Telescope 浮窗（`Ctrl+P`）

| 按键 | 功能 |
| :--- | :--- |
| 输入字符 | 多关键词空格分词模糊过滤 |
| `↑` / `↓` / `Ctrl+j` / `Ctrl+k` | 上下移动候选 |
| `Enter` | 跳转到选中目标（自动切换 Tab 并定位条目） |
| `Esc` | 关闭浮窗 |

## 3. 全局 `:` 命令

| 命令 | 说明 |
| :--- | :--- |
| `:q` / `:quit` / `:qa` | 退出应用 |
| `:1` … `:5` 或 `:todo` … `:utils` | 切换工作区 |
| `:help` / `:h` | 打开帮助浮窗 |

## 4. 各模块常用命令速查

### Todo (`1`)

- `:add <标题>`：快速添加待办
- `:archive`：归档当前集合（All 下为全部）的已完成待办
- `:export [文件名]` / `:exportmd [文件名]`：打开 Markdown 导出弹窗
- `:tags <标签>`：设置选中待办的标签（逗号或空格分隔）
- `:tag`：打开标签选择器

### Docker (`2`)

- `:r` / `:refresh`：刷新全部资源
- `:compose`：切换 Compose 分组视图；`:projects`：打开 Compose 项目视图
- `:cup` / `:cdown` / `:crestart` / `:clogs`：Compose 项目 up / down / restart / logs
- `:context [名称]` / `:backend [名称]`：切换 Docker context / Podman / 远程连接
- `:networks`（`:nets`）/ `:volumes`（`:vols`）：切换网络 / 卷视图
- `:pull [镜像]`：拉取镜像
- `:exec [命令]`：在选中容器执行交互命令
- `:cp [路径]`：打开容器文件浏览器（支持目录浏览与多选拷贝）
- `:run`：打开创建并运行容器表单
- `:prune`：清理当前子标签的未使用资源

### HTTP (`3`)

- `:send` / `:s`：发送当前请求
- `:w` / `:write`：保存当前请求到工作区
- `:env [名称|none]`：打开环境管理弹窗，或直接切换环境
- `:extract <json.path> [变量名]`：从最新 JSON 响应提取字段写入当前环境
- `:workspace <目录>` / `:ws <目录>`：打开其他 OpenCollection 集合目录
- `:reload`：从磁盘重新加载当前工作区
- `:rename [名称]`：重命名当前请求
- `:mkdir <目录>` / `:folder <目录>`：新建目录（支持 `a/b` 嵌套）
- `:fmt` / `:format`：格式化 JSON Body
- `:saveresponse` / `:saveresp`：将响应体保存到本地文件

### Git (`4`)

- `:r` / `:refresh`：刷新仓库状态
- `:commit` / `:commit <消息>`：打开提交弹窗或直接提交
- `:branch <名称>`：创建并切换到新分支（Branches 视图也可按 `n`）
- `:pull` / `:push`：拉取 / 推送
- `:graph` / `:g`、`:worktrees` / `:wt`：切到 Graph / Worktrees 视图
- `:repo <路径>`、`:worktree switch <路径>`：切换仓库 / worktree
- `:worktree <路径> [分支]` / `:worktree remove <路径>`：新增 / 删除 worktree
- `:blame [路径]` / `:hunk [路径]`：行级 blame / 行级暂存
- `:rebase` / `:rebase -i` / `:rebase <hash>`：交互式 rebase
- `:cherry-pick [hash]` / `:revert [hash]`：cherry-pick / revert

> Git 模块完整键位（含 `F/B/L/G/S/W`、`h` 行级暂存、`b` blame、`Y/R/i`、rebase todo 弹窗）见 [Git 使用说明](modules/git.md)。

### Utils (`5`)

- `:fmt` / `:json` / `:min`：JSON 格式化 / 切到 JSON / 压缩
- `:enc` / `:dec`：Base64 编码 / 解码
- `:diff`：文本 Diff
- `:jwt`：JWT 解码
- `:port` / `:ports` / `:killport <端口>`：查看监听端口或直接清理指定端口
