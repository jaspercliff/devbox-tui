# 键位与命令完整手册（Keybindings & Commands）

> 各模块的详细功能与键位见 [模块文档](README.md#模块文档)，鼠标操作与全局使用说明见 [使用指南](usage.md)。本文档汇总全局快捷键、各模块常用命令与 `:` 命令行。

## 1. 全局快捷键（Normal 模式）

| 按键 | 功能 |
| :--- | :--- |
| `1` – `5` | 切换工作区：`1:todo` / `2:docker` / `3:http` / `4:git` / `5:utils` |
| `Ctrl+P` | 打开 **Telescope 全局模糊搜索**（跨 Tab、HTTP 请求与历史、Docker 容器、Git 分支与文件、Todo 待办、Utils 工具） |
| `:` | 进入命令行模式（支持 `↑` / `↓` 历史回溯） |
| `?` | 打开 / 关闭上下文敏感的帮助浮窗 |
| `Ctrl+h/j/k/l` | 在当前模块各窗格之间移动焦点 |
| `Esc` | 退出 `INSERT`/`SEARCH` 模式或关闭浮窗 |
| `q` / `Ctrl+C` | 保存会话并退出 |

除 `Ctrl+C`（保底退出）外，上述全局键位均可通过 `config.json` 的 `keymap` 覆盖，详见 [配置与数据文件](configuration.md#全局键位配置)。

## 2. Telescope 浮窗（默认 `Ctrl+P`）

| 按键 | 功能 |
| :--- | :--- |
| 输入字符 | 多关键词空格分词模糊过滤 |
| `↑` / `↓` / `Ctrl+j` / `Ctrl+k` | 上下移动候选 |
| `Enter` | 跳转到选中目标（自动切换 Tab 并定位：Git 分支/文件、HTTP 历史、Todo 待办、Docker 容器等） |
| `Esc` | 关闭浮窗 |

候选来源：Tab（5 个工作区）、HTTP 请求与最近 50 条请求历史、Docker 容器、Git 分支与工作区变更文件、未归档 Todo 待办、Utils 工具。

## 3. 全局 `:` 命令

| 命令 | 说明 |
| :--- | :--- |
| `:q` / `:quit` / `:qa` | 退出应用 |
| `:1` … `:5` 或 `:todo` … `:utils` | 切换工作区 |
| `:help` / `:h` | 打开帮助浮窗 |

## 4. 各模块常用命令速查

### Todo (`1`)

- `:add <标题>`：快速添加待办（标题内 `#标签` 自动识别）
- `:archive`：归档当前集合的已完成待办（All 下全部，仓库集合只归档本仓库）
- `:export [文件名]` / `:exportmd [文件名]`：打开 Markdown 导出弹窗
- `:import <路径>`：从 Markdown 文件导入待办（预览确认、跳过重复）
- `:tags <标签>`：设置选中待办的标签（逗号或空格分隔）；多选时追加到所有选中项
- `:tag`：打开标签选择器；`:tagrename <旧> <新>` / `:tagmerge <旧> <新>` 重命名 / 合并标签；`:tagdel <标签>` 删除标签
- `:fsave <名称>=<查询>` / `:fapply <名称>` / `:fdel <名称>`：保存 / 应用 / 删除过滤视图（`/` 支持 `#标签`、`@today`、`!high`、`is:done`、`-词` 等空格分隔的多关键词）
- `:reminders`：打开提醒列表（遗漏提醒 / 即将到来）；`:remind <时间|clear>` 批量设置 / 清除提醒
- `:subadd <标题>`：批量添加子任务；`:copychecklist`：复制选中待办的子任务清单
- `:move <集合名|none>`：移动目标待办到指定集合
- `:priority <high|medium|low|none>` / `:prio ...`：设置目标待办优先级
- `:due <YYYY-MM-DD|MM-DD|clear>`：设置或清除目标待办截止日期
- `:notes <文本>`：设置选中待办备注
- `:detail`：打开只读详情弹窗（`j`/`k` 滚动）
- `:subtasks`：打开子任务管理（首行 `own` 为父任务自身；`a` 追加、`o` 选中项后新增、`J`/`K` 排序、`i` 编辑、`x` 删除、`P` 提升为独立待办、`y` 复制清单、`Space`/`Enter` 勾选）
- `:repeat <规则>`：任务重复，支持 `daily` / `weekdays` / `weekly` / `monthly` / `every 3d` / `every 2w` / `weekdays mon,wed` / `nth 2,wed` / `off`；`:repeat until <日期|clear>` / `:repeat times <n|clear>` 设置重复限制
- `:sort [manual|priority|due|created]`：只读排序视图（看板 `Space O` 循环切换）
- `:cicon <集合> <图标|clear>` / `:ccolor <集合> <颜色|clear>`：集合图标（单字符）与颜色（`red` / `green` / `yellow` / `blue` / `magenta` / `cyan` / `orange` / `gray`）
- 看板子任务行：鼠标点击子任务行可直接选中、点击状态图标直接勾选、双击编辑、按住拖拽排序（点击父任务行或元信息行选中父任务）；`j` 进入子任务后 `j`/`k` 移动、`Enter`/`Space` 勾选、`i` 编辑、`o` 在其后新建、`x` 删除、`Space F` 折叠 / 展开、`Space J`/`Space K` 调整顺序、`Space P` 提升为独立待办、`Esc` 回到父任务；全部子任务完成自动完成父任务（取消勾选则父任务回到进行中）
- 看板鼠标：点击与拖拽均按实际渲染行高和当前滚动位置命中条目 / 子任务行；点击列头只切换列，不会误触发条目拖拽
- `:today` / `:overdue`：过滤今日到期 / 已逾期待办
- `:frombranch`：根据当前 Git 分支创建或跳转到关联待办
- `:branch` / `:gitbranch`：打开 Git 分支命名框
- 看板键位：`n` 新建待办（集合栏 `N` 新建集合）；`v` 多选、`Shift+↑`/`Shift+↓` 连选、`Space V` 选中当前列；`Space m` 移动、`Space p` 优先级、`Space D` 截止、`Space n` 备注、`Space s` 子任务、`Space d` 详情、`Space q` 任务重复、`Space z` 稍后提醒、`Space w` 提醒列表、`Space O` 排序视图、`Space F` 折叠子任务、`Space i` 导入 Markdown；`x` 删除需确认；`u` 多步撤销（最多 30 步且总快照 ≤ 4 MiB）；`Esc` 清除多选 / 过滤；输入弹窗打开时所有按键（包括 `q`、`?`、`1`–`5`、`:`）都输入到文本框，不会触发全局快捷键
- 提醒重复：`Space R` 循环 不重复 → 每天 → 工作日 → 每周 → 每月；`:repeat <规则>` 支持 `every 3d` / `every 2w` / `weekdays mon,wed` / `nth 2,wed` / `until` / `times` 等扩展规则
- `b` 一键生成 `feat/xxx` 分支名（英文标题直接生成并复制，中文标题弹出命名框），生成后关联到当前待办并把「未开始」推进为「进行中」；`B` 打开命名框切换前缀（`Tab` / `←` / `→`）、选择候选名（`↑` / `↓`）或自定义名称，`Enter` 生成并创建分支；命名框内 `Ctrl+G` 调用配置的 AI 命令（默认本机 `opencode run`）让 AI 生成分支名草稿；`Space f` 根据当前分支创建 / 跳转待办

### Docker (`2`)

- `:r` / `:refresh`：刷新全部资源
- `:compose`：切换 Compose 目录树（项目下展开容器，`Enter`/`l` 折叠）；`:projects` / `:compose-projects`：打开 Compose 项目视图
- `:cup` / `:cdown` / `:crestart` / `:clogs`：Compose 项目 up / down / restart / logs
- `:context [名称]` / `:backend [名称]`：切换 Docker context / Podman / 远程连接
- `:networks`（`:nets`）/ `:volumes`（`:vols`）：切换网络 / 卷视图
- `:pull [镜像]`：拉取镜像
- `:exec [命令]`：在选中容器执行交互命令
- `:cp [路径]`：打开容器文件浏览器（支持目录浏览与多选拷贝）
- `:savelogs [路径]` / `:wlogs [路径]`：将当前容器或 Compose 项目日志保存到文件（省略路径时弹出带默认文件名的输入窗）
- `:run`：打开创建并运行容器表单
- `:prune`：清理当前子标签的未使用资源

### HTTP (`3`)

- 请求窗格按 `Space R`（或双击右侧 `doc` 面板）：在终端内编辑当前请求的文档，`Esc` 应用并直接渲染到 `doc` 面板
- `Space E` / `Space D` / `Space Y` / `Space V`：分别在 Neovim / `$EDITOR` 中编辑当前请求 Body、编辑 doc（保留 `x-code` 标记）、打开当前请求 `.yml` 原文件、查看最新响应体（临时文件不写回）；保存后自动同步回 TUI，`.yml` 会重新解析并更新集合
- `gd` 跳转到请求绑定的后端源码（`$EDITOR`，默认 `nvim +行号`）；`gl` 打开 fzf-lua 风格源码选择器（模糊过滤类/方法 + 源码预览，`Enter` 绑定并写回 `.yml`）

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
- `:api sync [选项]`：在 x 内读取 springdoc `/v3/api-docs`（或 `-f` 本地 JSON）生成 OpenCollection 请求并自动重新加载 HTTP 工作区，选项同 `x api sync`

### Git (`4`)

- **IDEA 风格 Git 窗口**：Log 默认显示分支拓扑（Graph）+ 引用标签药丸 + 作者/日期，右侧详情含提交信息头部（作者/日期/哈希/完整消息）、`Commit Files` 变更文件列表与对比面板（点击变更文件或详情焦点 `j` / `k` 切换）；Files 视图右侧上方为 diff、下方为常驻 `Commit Message` 编辑框（`Tab` 或点击聚焦，`Enter` 换行，`Ctrl+S` / `Ctrl+Enter` 提交，`Ctrl+P` 提交并推送，`↑` / `↓` 回溯最近提交消息，`Ctrl+G` AI 草稿，`Esc` 返回），输入框聚焦时若为空会预填 `.gitmessage` / `commit.template`；文件列表为 lazygit 风格单列表（不再分 `Staged Changes` / `Unstaged Changes`），`Space` 暂存 / 取消暂存选中文件、`a` 全部暂存、`u` 全部取消暂存、`i` 添加到 `.gitignore`，`c` 打开提交弹窗（`Enter` 提交）
- **lazygit 风格键位**：`Space` 选择当前项（Files 暂存 / 取消暂存，目录行对整个目录生效，Branches 检出分支，Stashes apply，Worktrees 切换）；`c` 打开提交弹窗提交（预填模板/草稿，`Enter` 提交）/ `p` Pull / `P` Push（任意焦点下固定生效），`F` fetch（`--all --prune`；Worktrees 下 fetch 全部仓库），`r` 刷新，`S` stash（弹窗内 `Ctrl+U` 切换包含未跟踪文件），`C` 冲突解决；Log 列表常驻左侧底部（进入 Git 即可看到，顶部不设 Log 标签，按 `3` 聚焦它）；数字键 `1`–`5` 或在 `[` / `]` 切换 Files / Branches / Log（底部常驻列表）/ Stashes / Worktrees，Stashes / Worktrees 激活时临时替代底部 Log 槽位；按 `v` 在 Graph 拓扑（默认）与平铺列表间切换；在 Branches 用 `Space` 选中分支后即可 `p` / `P` 同步当前分支；详情翻页用 `n` / `N`，对比内容横向滚动用 `←` / `→`（`Shift` 加速，`0` / `Home` 复位，`$` / `End` 跳行尾，也支持鼠标横向滚轮与按指针位置分发滚轮）
- 提交信息编辑框、提交弹窗与新建分支弹窗内按 `Ctrl+G`：调用配置的 AI 命令（默认 `opencode run`，可在 `config.json` 的 `ai_command` 修改）生成提交信息 / 分支名草稿并填入输入框（可继续编辑并手动确认才提交或创建分支）
- Files 视图 `Space` 暂存/取消暂存选中文件或整个目录，`a` / `u` 全部暂存 / 取消暂存，`i` 将选中文件或目录加入 `.gitignore`，`dd` / `x` 丢弃；`h` 行级暂存、`b` blame、`B` 内联 blame 行、`w` 忽略空白差异、`E` 扩展上下文（3 → 10 行）、`A` Amend 开关、`e` 在编辑器打开选中文件（Neovim 浮窗下通过 RPC 在宿主窗口打开）、`T` 切换目录分组 / 扁平列表，`Enter` 折叠 / 展开目录，`Space` 在目录行上暂存 / 取消暂存整个目录；文件行只显示 Git 状态徽章（`M ` / `A ` / `??` 等），不附加 `staged` 文字；也可用 `:tree` / `:flat`；详情焦点下 `F7` / `Shift+F7` 在变更块间跳转
- Branches 视图按 `Local` / `Remote` / `Tags` 分组并显示相对当前分支的 ahead/behind 与 `(gone)` 标记：`Enter` / `Space` 检出（远程分支自动建跟踪分支），`o` 新建分支，`M` 合并选中分支，`i` 以选中分支为基底 rebase，`d` 删除分支 / 远程分支 / 标签，`F2` 重命名本地分支，`t` 打 tag，`/` 实时过滤
- Log 视图：`/` 按提交消息过滤，`a` 仅看当前用户，`b` 仅看当前分支，`H` 切换 reflog 时间线，详情焦点 `f` 只看选中文件历史（`--follow`），滚动到底自动加载更多；`y` cherry-pick、`R` revert、`i` 交互式 rebase、`U` 重置菜单（`s`/`m`/`h`）、`u` 撤销最近一次提交、`o` 从提交建分支、`t` 打 tag、`Enter`（列表焦点）检出提交、`W` 与工作区对比、`V` 与当前分支对比、`e` / `E` / `D` AI 解释 / 审查 / 生成 PR 描述（可滚动查看器，`Esc` 关闭）
- Stashes 视图 `Space` / `Enter` apply、`u` pop、`dd` / `x` drop；选中 stash 后详情分栏显示变更文件树，`j` / `k` 切换文件看单文件 diff，`Space` 仅应用选中文件（局部 apply）；Worktrees 视图 `Space` / `Enter` 切换、`o` 新增、`dd` / `x` 删除、`F` fetch 全部仓库、`p` pull 全部仓库，并显示每个仓库的分支 / ahead-behind / 脏状态
- 冲突文件三栏视图中，详情焦点下 `[` / `]` 切换冲突块，`o` / `t` / `b` 取 Ours / Theirs / Both，`e` 编辑 Result 全文（`Ctrl+S` 保存）
- `:r` / `:refresh`：刷新仓库状态
- `:commit` / `:commit <消息>`：打开提交弹窗或直接提交
- `:branch <名称>`：创建并切换到新分支（Branches 视图也可按 `o`）
- `:pull` / `:push` / `:fetch`：拉取 / 推送 / 拉取远端更新（`--all --prune`）
- `:undo`：撤销最近一次提交（软重置到 `HEAD~1`）
- `:graph` / `:g`：切到 Log 视图并切换为 Graph 显示方式；`:log` / `:lg`：切到 Log 视图；`:log <关键词>`：按提交消息过滤；`:log-clear`：清除 Log 作用域与过滤；`:worktrees` / `:wt`：切到 Worktrees 视图
- `:ai explain` / `:ai review` / `:ai pr`：AI 解释 / 代码审查 / 生成 PR 描述
- `:repo <路径>`、`:worktree switch <路径>`：切换仓库 / worktree
- `:worktree <路径> [分支]` / `:worktree remove <路径>`：新增 / 删除 worktree
- `:blame [路径]` / `:hunk [路径]`：行级 blame / 行级暂存
- `:rebase` / `:rebase -i` / `:rebase <hash>`：交互式 rebase
- `:cherry-pick [hash]` / `:revert [hash]`：cherry-pick / revert

> Git 模块完整键位（lazygit 风格 `Space` 选择 / `c` 提交 / `p` `P` 同步、行级暂存、blame、rebase todo 弹窗、冲突按块解决、AI 解释 / 审查 / PR）见 [Git 使用说明](modules/git.md)。

### Utils (`5`)

- `[` / `]` 切换工具；`i` 编辑，`y` 复制，`Space c` 清空
- JSON：`=` 格式化、`Space m` 压缩
- Base64：`Space e` 编码、`Space d` 解码、`Space u` 切换 URL-safe
- Diff / JWT / KillPort：`Space r` 重新计算 / 解码 / 刷新；KillPort `/` 过滤、`x` 结束选中进程、`Space X` 强制结束、`Space K` 按端口 Kill
- `:fmt` / `:json` / `:min`：JSON 格式化 / 切到 JSON / 压缩
- `:enc` / `:dec`：Base64 编码 / 解码
- `:diff`：文本 Diff
- `:jwt`：JWT 解码
- `:port` / `:ports` / `:killport <端口>`：查看监听端口或直接清理指定端口
