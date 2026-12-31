# Git（`4`）

基于启动时所在的工作目录读取当前 Git 仓库：启动目录位于某个仓库内时始终优先使用该仓库（即使会话中保存过其他仓库），仅当启动目录不在任何 Git 仓库内时才恢复上次使用的仓库；可在运行期切换仓库与 worktree，切换结果会写入会话并在下次启动时恢复。界面尽量对齐 **IntelliJ IDEA 的 Git 工具窗口**：Log 视图以分支拓扑图 + 引用标签 + 作者/日期展示提交历史，右侧详情包含提交信息头部、变更文件列表与 IDEA 式两栏对比；Files 视图即 IDEA 的 Commit 窗口，右侧上方为 diff、下方为常驻的提交信息编辑框；Branches 视图按 Local / Remote / Tags 分组并显示相对当前分支的 ahead/behind。同时保留 lazygit 风格键位：`Space` 用于选择当前项（Files 暂存 / 取消暂存，Branches 检出，Stashes 应用，Worktrees 切换），`c` 打开提交弹窗（输入消息 `Enter` 即提交），`p` / `P` 拉取 / 推送，`F` 拉取全部远端（fetch），`dd` / `x` 丢弃或删除、`gg` / `G` 首尾与 `[` / `]` 切视图。

## 功能

- 子视图：Files、Branches、Log、Stashes、Worktrees；Log 列表常驻左侧底部（进入 Git 即显示，无需先切标签），顶部标签只有 Files / Branches / Stashes / Worktrees 四个，Stashes / Worktrees 激活时临时占用底部槽位。按 `3` 聚焦常驻的 Log 列表，`[` / `]` 循环切换，或按数字键 `1`–`5` 直达；顶部徽标显示当前仓库名、分支、ahead/behind（`↑n ↓n`）、上次 fetch 时间、冲突数与进行中的操作（merging / rebasing / cherry-picking / reverting）
- **IDEA 式 Log 视图**：默认 Local 视图，以 `git log --graph --decorate --exclude=refs/remotes/* --all` 分支拓扑展示本地分支 / 标签 / HEAD 的提交（含合并线 `|\`、`|/`），每行两行式排布：图道 + 引用标签药丸（当前分支绿色、远程分支青色、标签黄色、其他分支品红）+ 提交主题，下一行为短哈希与 `作者 · 日期`；按 `v` 在 Local（本地分支）与 Remote（`git log --remotes` 远程跟踪分支）间切换，标题右侧常驻显示当前侧与切换提示（`Local · v Remote` / `Remote · v Local`）；按 `m` 切换 Graph 拓扑与紧凑平铺提交列表（保持同一提交选中）。右侧详情最上方是**提交信息头部**（哈希、引用、作者、日期与完整提交消息，最多展示 3 行消息并在超出时以 `…` 截断），下方分成 `Commit Files` 变更文件列表（状态徽章 `A`/`M`/`D`/`R`/`C` + 路径）与对比面板两栏；**点击任一变更文件**（或详情焦点下 `j`/`k`、鼠标滚轮）即可在右侧显示该文件的 Before / After 两栏对比；Log 视图支持 cherry-pick（`y`）、revert（`R`）与交互式 rebase（`i`）
- **Log 过滤与作用域**：`/` 按提交消息实时过滤（`Esc` 清空，`Enter` 提交过滤并提示）；`v` 在 Local / Remote 跟踪分支间切换（Remote 用 `git log --remotes`，切换时重置到全部分支作用域，可用 `F` 抓取最新远端）；`a` 切换仅看当前用户提交，`b` 切换仅看当前分支历史，`H` 切换 `git reflog` 时间线（可浏览并 `Enter` 回到任意历史位置），在详情里把选中文件按 `f` 查看该文件的完整历史（`git log --follow -- <path>`）；`:log <关键词>` 直接过滤、`:log-clear` 清除作用域、过滤与 Local/Remote 侧。提交列表滚动到底部时自动按步长加载更多（不再固定 `-n 100`）
- **Log 提交操作**：`U` 打开重置菜单（`s` soft / `m` mixed / `h` hard 重置到选中提交），`u` 撤销最近一次提交（`Undo Last Commit`，软重置到 `HEAD~1`），`o` 从选中提交新建分支，`t` 在选中提交上打 tag，`W` 查看该提交与当前工作区的差异，`V` 查看该提交与当前分支的差异（均在可滚动查看器中打开），`Enter`（列表焦点）检出该提交指向的 rev
- **Branches 视图**：按 `Local` / `Remote` / `Tags` 三组展示，当前分支标 `●` 与 `current`，本地/远程分支显示相对当前分支的 `↑ahead ↓behind`，上游已删除时标 `(gone)`；在其它 worktree 中检出的本地分支在名称后标 `(worktree)`；Remote 组隐藏 `dependabot/*` 自动 PR 分支（如 `origin/dependabot/...`）以免占满列表；光标停在远程分支上时右侧 Branch Info 显示所属 remote、URL 与协议（SSH / HTTPS / HTTP / Git / Local，若 push URL 与 fetch URL 不同也一并显示）；名称超出面板宽度时做中段省略（保留开头命名空间与末尾路径段，如 `github/…/actions/checkout-5`）；`/` 按名称实时过滤；`Enter` / `Space` 检出（远程分支自动创建并切换到同名跟踪分支，标签则 detached checkout），`n` 打开新建菜单（`b` 新建并切换分支，弹窗内 `Ctrl+G` 调用 AI 生成分支名；`w` 新建 worktree，输入路径后添加），`m` 合并选中分支到当前分支（有冲突时自动切到 Files 并打开三栏合并视图），`i` 以选中分支为基底交互式 rebase 当前分支，`d` 删除选中本地分支 / 远程分支 / 标签（当前分支拒绝删除；被其它 worktree 检出的本地分支会弹出确认框，按 `y` 先删除该 worktree 再 `git branch -D` 删除分支，未合并或其它失败弹窗说明原因），`F2` 重命名本地分支，`t` 以选中分支为基创建 tag
- **同步与远端**：`F` 执行 `git fetch --all --prune`（Worktrees 视图下对全部已注册仓库执行 fetch，`p` 对全部仓库执行 pull），`p` 拉取当前分支、`P` 推送当前分支；push / pull 执行前会在左下角命令预览显示 `git push` / `git pull`，执行期间不弹 `Running git push...` 提示，而是在标题栏分支徽标右侧显示旋转的盲文 spinner，操作结束（成功或失败）后自动消失；操作后的自动刷新与只读查询（快照、ahead/behind、diff、log、commit show、blame、stash/冲突内容等）为静默执行，不会用内部查询命令覆盖 `git pull` / `git push` 等用户动作预览；Push 被拒绝时提示并询问是否改用 `--force-with-lease`，没有 upstream 时引导设置上游（确认后执行 `git push -u origin <branch>`）；所有 git 子进程以非交互模式运行（`GIT_TERMINAL_PROMPT=0`、`GCM_INTERACTIVE=never`），需要凭据时不会卡在终端输入，而是弹出「Git Authentication Failed」原因弹窗，显示远端地址、解决提示与原始错误（`y` 复制、`Enter` / `Esc` 关闭）
- **提交视图（Files）**：右侧上方是选中文件的 diff（或冲突三栏），下方仍保留常驻的 `Commit Message` 编辑框（`Tab` 循环或点击该框聚焦，`Enter` 换行、`Backspace` 删除，`Ctrl+E` 在外部编辑器中编辑当前草稿（`$EDITOR` / 宿主 Neovim，保存后回写），`Ctrl+S` / `Ctrl+Enter` 提交，`Ctrl+P` 提交并推送，`↑` / `↓` 回溯最近提交消息，`Ctrl+G` 调用 AI，`Esc` 返回列表）；按 `c`（任意子视图与焦点下）打开居中的提交弹窗，`Enter` 确认提交（空消息会提示错误）、`Esc` 取消，弹窗内 `Ctrl+E` 同样可交给外部编辑器编辑草稿（保存后回写，弹窗保持打开）、`Ctrl+G` 同样可让 AI 生成草稿，进入时若已有草稿或配置了 `.gitmessage` / `commit.template` 会自动预填；按 `A` 切换 Amend（提交时使用 `--amend`，标题栏显示 `AMEND` 徽标）；提交成功后提示是否推送
- 文件列表采用 lazygit 风格分为 `Unstaged changes` 与 `Staged changes` 两个分区（有改动时始终显示两个分区标题，目录分组与折叠在各分区内独立生效；冲突文件归入 `Unstaged changes`）：`Space` 暂存 / 取消暂存选中文件（选中目录行时暂存 / 取消暂存整个目录），`a` 全部暂存，`u` 全部取消暂存，`i` 将选中文件或目录加入 `.gitignore`，`c` 打开提交弹窗提交（或 `:commit`），放弃修改 `dd` / `x`；分区标题不参与光标停留，`j` / `k` / `gg` / `G` 自动跳过；文件行只显示 Git 状态徽章（如 `M `、`A `、`??`），不额外附加文字标签；`T` 在平铺与目录分组间切换，目录行 `Enter` 折叠或展开
- **Diff 视图增强**：`F7` / `Shift+F7` 在变更块间向后 / 向前跳转（IDEA 式），`w` 切换忽略空白差异（`git diff -w`），`E` 在默认 3 行与扩展 10 行上下文间切换，`B` 切换光标所在行的内联 blame（diff 上方显示一行 `hash · author · date · 行号 · summary`），标题栏显示对应开关徽标；行级暂存视图里 `R` 将当前 hunk / 行反向应用到工作区（回滚该块或该行修改），也支持整文件放弃修改
- **lazygit 风格提交/同步键位**：`c` 打开提交弹窗提交、`p` 拉取（Pull）、`P` 推送（Push），在任意焦点下固定生效；在 Branches 视图用 `Space`（或 `Enter`）选择并检出分支，之后再 `p` / `P` 同步当前分支；新建按 `n` 选择 `b` 新建分支或 `w` 新建 worktree，也可用 `:branch <name>`
- **AI 辅助（可选）**：提交信息编辑框（Files 视图 `Tab` / 点击）、提交弹窗（任意视图 `c`）与新建分支弹窗（Branches 视图 `n` → `b`）内按 `Ctrl+G`，通过子进程调用配置的 AI 命令（默认 `opencode run`）分析当前 diff（优先暂存区，其次工作区，并参考最近 5 条提交主题），把生成的提交信息 / 分支名草稿填入输入框，仍可继续编辑并手动确认，不会自动提交或创建分支。提交信息草稿只保留一行摘要（不写正文，超出 56 个显示列按字符边界截断），分支名的每段路径最多 40 个字符（按连字符词边界截断），避免草稿过长；弹窗输入行在内容超出宽度时保留末尾并前置 `…`，光标始终可见、可继续输入。未安装配置的 AI 命令或调用失败时以 Toast 报错，不影响手动输入。默认模板每次生成都是独立的一次性 `opencode run`（带 `--archived`，会话直接归档、不会出现在 OpenCode 会话列表中），自定义命令未带 `--archived` 时会在后台按返回的 `sessionID` 清理临时会话，不阻塞结果返回。调用命令由 `config.json` 的 `ai_command`（或 `XDECK_AI_COMMAND`）配置，默认是 `opencode run --format json --title ... --model {model} {prompt}`，可替换为任意 CLI（如 `["claude","-p","{prompt}"]`）；AI 草稿使用的模型由 `ai_model`（或 `XDECK_AI_MODEL`）替换 `{model}` 占位符，未配置时独立的 `{model}` 与前面的 `--model` 一并省略，沿用 OpenCode 默认模型；这些只影响 TUI 内的 AI 草稿，不改变终端里直接运行 `opencode` 的默认模型。Log 视图另支持 **AI 解释 diff**（`e`）、**AI 代码审查**（`E`）与 **AI 生成 PR 描述**（`D`），结果在可滚动查看器中展示（`j`/`k`、`Ctrl+d`/`Ctrl+u`、`PageUp`/`PageDown`，`Esc`/`q` 关闭），也可用 `:ai explain` / `:ai review` / `:ai pr`
- **在编辑器打开文件**：Files 视图选中文件、Blame 选中行、Hunk 视图及 Log 详情中的变更文件上按 `e` 打开对应工作区文件（Blame 定位到选中行）；独立运行时调用 `$EDITOR`（默认 `nvim`），在 `xdeck.nvim` 浮窗中运行时读取 `XDECK_NVIM_SOCKET`，通过 `nvim --server <socket> --remote-expr` 在宿主 Neovim 的窗口打开文件并定位，不嵌套启动新的 Neovim；编辑返回后自动刷新 Git 状态（独立运行时挂起终端）
- **IDEA 式两栏对比**：Files / Log（选中变更文件）/ Stashes 的 diff 默认渲染为左右两栏（Before / After），删除块与新增块按 token 相似度单调配对；显示行号与变更标记（`≠` 修改、`-` 删除、`+` 新增、`~` 占位），Modified 行只高亮真正变化的词段（公共前后缀与未变 token 保持普通前景色），语法着色保留，代码保持 token 级着色；`@@` 与 `diff --git` 作为跨栏分隔标题；两栏支持同步**横向滚动**（行号槽固定，代码区左右滑动），标题栏显示当前列与左右可滚动指示，长行内容可完整查看
- **冲突三栏视图**：选中未合并文件（或合并 / rebase / cherry-pick 产生冲突后自动切到 Files 并选中首个冲突文件）时加载 `git show :2:`（左侧 Ours）、工作区文件（中间 **Final Result 最终结果**）与 `git show :3:`（右侧 Theirs），三栏同步滚动（含横向滚动），且**三栏均可编辑**（`Tab` / 点击切换焦点后按 `e` 打开当前栏全文编辑，编辑弹窗内 `Ctrl+E` 可改用外部编辑器编辑该栏、保存后回写弹窗，`Ctrl+S` 保存到该栏，`Esc` 取消；Ours / Theirs 的修改只保留在当前会话，刷新不会覆盖已编辑过的一侧）；Final Result 栏先显示未解决的 `<<<<<<<` / `=======` / `>>>>>>>` 高亮标记，支持**逐个 hunk 合并**：详情焦点下 `[` / `]` 切换冲突块（标题显示 `[ HUNK cur/total ]` 与 `Tab Pane · e Edit · u Undo · Enter` 提示），`h`（或 `o`）只取左边 Ours、`l`（或 `t`）只取右边 Theirs、`b` 两边都保留，选择后中间 Final Result 立即更新（其余冲突块继续保留标记）；每处冲突块在中间 Final Result 栏左右边框（与 Ours / Theirs 的间隔处）按所在行显示 `→`（取左边 Ours）与 `←`（取右边 Theirs）两个可点击箭头，像 IDEA 一样点多处冲突时可在每处分别点击箭头把左边或右边的内容送入中间（与鼠标点击箭头等价的键位是 `h` / `l`）；已选择的冲突块仍保留这对箭头且已选侧高亮，再点另一侧箭头会把另一侧也合并进来（两边都要，按点击顺序拼接：先 `→` 后 `←` 为 Ours→Theirs，先 `←` 后 `→` 为 Theirs→Ours），再点已高亮的箭头会移除该侧、两侧都移除则恢复未解决的冲突块；误选后按 `u` 可多步撤销（恢复冲突标记、三栏内容与当前 hunk 选择，重新选择即可）。`Tab` / `Shift+Tab` 在 Ours / Final Result / Theirs 三栏间切换焦点（当前栏边框高亮），`j` / `k` 移动行光标；也可鼠标点击任一栏的任一行聚焦该栏并定位光标（点击 Final Result 行会同时定位到该行所在的冲突块）。全部冲突块解决后标题显示 `Ready`，按 `Enter` 才把 Final Result 写回文件并 `git add`（仍有未解决冲突块时 `Enter` 会提示剩余数量并拒绝写入）；当此文件是最后一个冲突文件时，暂存后会自动结束进行中的操作（合并执行 `git commit --no-edit` 生成合并提交，cherry-pick / revert / rebase 执行对应的 `--continue`），不会停留在未完成的合并状态；配合 `C` 冲突解决弹窗（Accept Ours / Accept Theirs / Accept Both / Mark Resolved / Continue / Abort）
- **左侧堆叠列表**：Files、Branches 与底部常驻的 Log 列表自上而下排列，右侧为占满高度的对比视图；切换到 Stashes / Worktrees 时底部槽位临时由它们替代 Log；Log 为当前视图时左侧宽度保持不变（24%），切换视图不会跳动；点击左侧任一列表、按数字键 `1`–`5`，或按 `[` `]` 切换活动列表
- **目录分组**：Files 视图按目录层级分类展示（`T` 或 `:tree` / `:flat` 切换），目录行用 `▾` / `▸` 标记并可 `Enter` 折叠 / 展开（`Space` 则对整个目录暂存 / 取消暂存）；分组开关与折叠目录写入会话，重启后恢复
- Diff / Branch Info / Commit Show / Stash Diff 详情面板：**diff 分页**（详情窗格 `n` 下一页、`N` 上一页，也支持 `PageDown` / `PageUp`；标题栏显示 `page x/y`），**语法高亮**（按文件区块区分 `diff --git`、`index`、`---`/`+++`、`@@` hunk、增删行，并对代码做 token 级着色：字符串、数字、注释、关键字、类型名）
- **Stash 管理**：按 `4` 进入 Stashes 视图并选择某个 stash 查看完整 diff；`S` 暂存当前改动（可填备注，弹窗内 `Ctrl+U` 切换是否包含未跟踪文件 `-u`），`Space` 或 `Enter` 应用（apply），`u` 弹出（pop），`dd` / `x` 丢弃（drop，先确认 `y`/`n`）；选中 stash 时详情左侧分栏显示其变更文件树，详情焦点下 `j` / `k` 切换文件并查看单文件 diff，`Space` 仅应用选中文件的改动（局部 apply）
- **冲突解决入口**：存在未合并文件（`UU`/`AA`/`DD` 等）时文件列表以红色 `conflict` 标记，顶部显示 `⚠ N conflicts` 徽标；合并（`m`）、rebase、cherry-pick 等操作遇到冲突时会自动刷新并打开三栏合并视图；在冲突文件上按 `Enter` 或按 `C` 打开冲突解决弹窗，可选 **Accept Ours**（`o`，整个文件取左边）、**Accept Theirs**（`t`，整个文件取右边）、**Accept Both**（`b`，整个文件保留左右两侧）、**Mark Resolved**（`m`，仅 `git add`）、**Continue**（`c`，继续合并 / cherry-pick / revert / rebase）、**Abort**（`a`，中止对应操作）；通过三栏视图或冲突弹窗解决最后一个冲突文件后会自动 commit / continue 完成当前操作；若仍存在未完成的合并（如所有冲突已暂存但未提交），再次按 `m` 会先自动完成上一次合并再执行本次合并，存在未解决冲突时会重新打开冲突视图
- **图形化 log**：Log 默认即 Graph 布局，Local 侧按 `git log --graph --decorate --exclude=refs/remotes/* --all`、Remote 侧按 `git log --remotes` 渲染分支拓扑（含合并线 `|\`、`|/`）、引用标签药丸、作者/日期与提交主题，选中提交同样展示提交信息头部、变更文件列表并可点击文件查看对比；`v` 切换 Local / Remote（标题右侧显示 `Local · v Remote` / `Remote · v Local`），`m` 切换 Graph / 单行紧凑列表（哈希、主题、作者与日期显示在同一行，超出面板宽度部分不显示）
- **行级暂存**：在 Files 视图按 `h` 打开 hunk 视图，解析 unified diff 后逐行选择，用 `git apply --cached` 只暂存/取消暂存单行或单个 hunk；`s` 在已暂存与未暂存 diff 间切换；`R` 反向应用（回滚）当前行或 hunk 到工作区
- **行级 blame**：Files 视图按 `b` 打开 `git blame --line-porcelain` 结果，按提交哈希着色分组，显示作者、日期、摘要与源码行
- **交互式 rebase**：在 Log 选中当前分支上的提交后按 `i`，弹出 todo 编辑弹窗，支持 pick / reword / squash / fixup / edit / drop、上下重排与改写提交消息；执行时通过二进制自带的隐藏编辑器模式（`--git-editor sequence` / `--git-editor message`）接管 `GIT_SEQUENCE_EDITOR` 与 `GIT_EDITOR`，无需外部编辑器
- **多仓库与 worktree**：Worktrees 视图列出 `git worktree list --porcelain` 结果，同时展示每个已注册仓库的分支、ahead/behind、脏状态或错误（`dirty` 徽标），`Space` 或 `Enter` 切换当前仓库、`o` 新增 worktree（可指定分支）、`dd` / `x` 删除（确认弹窗会提示未提交改动与未跟踪文件将被丢弃，确认后以 `git worktree remove --force --force` 删除，可覆盖脏 worktree 与 locked worktree；确认弹窗内按 `d` 可同时删除该 worktree 检出的本地分支（`git branch -D`），或对检查出在其它 worktree 的分支按 `d` 触发删除 worktree + 删除分支的确认框；当前 worktree 或主 worktree 拒绝删除并弹窗说明原因，git 删除失败时同样居中弹窗展示失败原因，`Enter` / `Esc` 关闭）、`F` 一键 fetch 全部仓库、`p` 一键 pull 全部仓库；worktree 检出分支若存在未合入当前 HEAD 的提交，列表行显示橙色 `⚠ unmerged` 标记，删除确认弹窗也会以红字提醒该分支有未合并提交、删除将丢弃它们；也可用 `:repo <path>` / `:worktree switch <path>` 切换任意仓库；仓库列表与当前仓库路径写入会话持久化
- `Ctrl+h/j/k/l`、`Ctrl+w` 前缀在列表与详情之间切换

## 布局

- 顶部状态栏：仓库名、分支、ahead/behind（`↑n ↓n`）、last fetch 时间、冲突数与进行中操作徽标，右侧为 Files / Branches / Stashes / Worktrees 四个子视图标签（Log 列表常驻左侧底部，不占标签）
- 主体：左侧窄面板（固定 24%，切换 Log 视图也不会变宽）自上而下堆叠 Files（30%）、Branches（30%）与底部槽位（40%）：默认常驻 Log，激活 Stashes / Worktrees 时临时由它们替代；右侧主面板占满高度：Files 视图再垂直分为 diff（上方）与 `Commit Message` 编辑框（下方 5 行），冲突文件为三栏对比；Log 视图右侧自上而下为提交信息头部、`Commit Files` 变更文件列表（30%）与对比面板（70%）并行排列；Stashes 视图选中含变更文件的 stash 时，右侧详情左侧分栏显示文件树；活动列表、活动编辑框与详情边框高亮
- 界面不常驻显示快捷键提示（仅 Log 标题右侧保留当前 Local/Remote 侧与 `v` 切换提示 `Local · v Remote` / `Remote · v Local`）；在 Normal 模式下按 `?` 打开右下角帮助浮窗，合并显示全局键位、`Space` 键位与当前子视图/焦点（Files 列表/详情/提交框、Branches、Log、Stashes、Worktrees）键位，内容超出时可用 `↑` / `↓` / `j` / `k` 滚动；Git 中 `Space` 为选择/暂存等直接动作，`c` 才是提交
- 详情分页按终端实际高度自适应；按页缓存高亮后的代码行，滚动时不再重复执行语法与词元着色；会话退出时保存当前活动列表、次级视图槽、各列表选中项及详情滚动/分页位置；`Ctrl+h` 在详情焦点下回到左侧列表、在列表焦点下依次循环 Files → Branches → 次级视图

## 键位

### 通用

| 按键 | 作用 |
| --- | --- |
| `Space` | 选择当前项：Files 暂存 / 取消暂存（目录行对整个目录执行 `git add -A -- <dir>` / `git reset HEAD -- <dir>`）、Branches 检出分支、Stashes 应用（详情文件树中为仅应用选中文件）、Worktrees 切换；Log 无操作 |
| `1`–`5` | 直达 Files / Branches / Log（聚焦底部常驻 Log 列表）/ Stashes / Worktrees |
| `[` / `]` | 上一个 / 下一个子视图 |
| `j` / `k`、`gg` / `G` | 上下移动列表或在详情窗格滚动（`gg` 首、`G` 尾） |
| `Ctrl+d` / `Ctrl+u` | 详情或列表半页滚动 |
| `Tab`、`Ctrl+h/j/k/l`、`Ctrl+w` + `h/j/k/l/w` | 焦点切换；Files 视图 `Tab` 在列表 → 详情 → 提交信息编辑框间循环；`Ctrl+h` 在列表焦点下循环左侧堆叠窗格 |
| `c` | 打开提交弹窗（`Enter` 确认提交 / `Esc` 取消；弹窗内 `Ctrl+G` 调用 AI 生成；会预填已有草稿或 `.gitmessage` / `commit.template` 模板） |
| `p` / `P` | Pull / Push（任意焦点下固定生效；在 Branches 用 `Space` 检出分支后即对当前分支生效；Worktrees 视图下 `p` 为 pull 全部仓库） |
| `F` | Fetch 全部远端（`git fetch --all --prune`）；Worktrees 视图下对全部已注册仓库执行 fetch |
| `S` | 暂存当前改动（Stash push，可填备注；弹窗内 `Ctrl+U` 切换包含未跟踪文件） |
| `r` | 刷新仓库状态 |
| `C` | 打开冲突解决弹窗（有冲突时） |
| `i` | 交互式 rebase（在 Log 基于选中提交；在 Branches 以选中分支为基底 rebase 当前分支） |
| `y` / `R` | Cherry-pick / Revert（在 Log 基于选中提交） |
| `u`（Log） | 撤销最近一次提交（软重置到 `HEAD~1`，需确认） |

### Files

| 按键 | 作用 |
| --- | --- |
| `Space` | 暂存 / 取消暂存选中文件；选中目录行时暂存 / 取消暂存整个目录（目录内全部已暂存则取消暂存，否则 `git add -A -- <dir>`；含冲突文件时提示逐个解决） |
| `a` / `u` | 全部暂存 / 全部取消暂存 |
| `h` | 打开行级暂存视图 |
| `b` | 打开行级 blame |
| `B` | 切换 diff 内联 blame 行（显示选中行的 `hash · author · date · 行号 · summary`） |
| `w` | 切换忽略空白差异（`git diff -w`） |
| `E` | 切换扩展上下文（默认 3 行 ↔ 10 行） |
| `A` | 切换 Amend 开关（提交时使用 `--amend`） |
| `e` | 在编辑器中打开选中文件（Neovim 嵌入模式通过 RPC 打开） |
| `T` | 在目录分组（Dirs）与扁平列表（Flat）间切换，会话持久化 |
| `Enter`（目录行） | 折叠 / 展开该目录 |
| `Enter`（冲突文件行） | 打开冲突解决弹窗 |
| `i` | 将选中文件（或目录行的 `dir/`）追加到仓库根目录的 `.gitignore`，已存在时提示；写入后自动刷新列表 |
| `dd` / `x` | 放弃选中文件修改（需确认） |
| `n` / `N` | 详情下一页 / 上一页（多页时；也可用 `PageDown` / `PageUp`） |
| `←` / `→` | 详情对比内容横向滚动（每次 4 列；`Shift` + 方向键每次 16 列；鼠标横向滚轮同样生效） |
| `0` / `Home` | 横向滚动复位到行首 |
| `$` / `End` | 横向滚动到当前最长行末尾 |
| `F7` / `Shift+F7` | 详情焦点下跳到下一个 / 上一个变更块（hunk） |

### Branches

| 按键 | 作用 |
| --- | --- |
| `Space`（或 `Enter`） | 检出选中分支（远程分支自动创建跟踪分支，标签 detached checkout） |
| `n` | 打开新建菜单：`b` 新建并切换分支（弹窗内 `Ctrl+G` 调用 AI 生成分支名），`w` 新建 worktree（输入 worktree 路径） |
| `m` | 合并选中分支到当前分支（冲突时自动打开三栏合并视图；若上一次合并已解决完冲突但未提交，会先自动完成上一次合并再合并选中分支） |
| `i` | 以选中分支为基底交互式 rebase 当前分支 |
| `d` | 删除选中本地分支 / 远程分支 / 标签（当前分支拒绝删除；被其它 worktree 检出或未合并的本地分支弹窗说明原因） |
| `F2` | 重命名本地分支 |
| `t` | 以选中分支（或提交）为基创建 tag |
| `/` | 实时过滤分支 / 标签（`Esc` 清空，`Enter` 确认，`Ctrl+U` 清空输入） |

### Log

| 按键 | 作用 |
| --- | --- |
| `v` | 在 Local（默认，本地分支 / 标签 / HEAD）与 Remote（远程跟踪分支 `--remotes`）两种日志范围间切换；标题右侧显示当前侧与切换提示；切换时回到全部分支作用域，可用 `F` fetch 最新远端 |
| `m` | 在分支拓扑（Graph，默认，IDEA 风格）与紧凑平铺提交列表（List）两种显示方式间切换，保持同一提交选中 |
| `/` | 按提交消息实时过滤（`Esc` 清空，`Enter` 确认，`Ctrl+U` 清空输入） |
| `a` / `b` | 切换仅看当前用户提交 / 仅看当前分支历史（再按一次取消） |
| `H` | 切换 `git reflog` 时间线，按 `Enter` 可回到选中的历史位置 |
| `f`（详情焦点） | 只看选中变更文件的完整历史（`git log --follow -- <path>`） |
| 点击变更文件 | 在右侧详情 `Commit Files` 列表点击某个文件，显示该文件的 Before / After 对比 |
| `e`（详情焦点） | 在编辑器中打开选中的变更文件（仅工作区存在的文件） |
| `j` / `k`（详情焦点） | 切换选中提交的下一个 / 上一个变更文件并刷新对比；对比滚动使用 `Ctrl+d` / `Ctrl+u`、`n` / `N` 与鼠标滚轮 |
| `h` / `l`（详情焦点） | 横向滚动 `Commit Files` 列表（面板较窄时查看长路径；`Alt+←` / `Alt+→` 与鼠标横向滚轮同样生效） |
| `y` / `R` | Cherry-pick / Revert 选中提交 |
| `i` | 对选中提交执行交互式 rebase |
| `U` | 重置菜单：`s` soft / `m` mixed / `h` hard 重置到选中提交（`Esc` / `q` 关闭） |
| `u` | 撤销最近一次提交（确认后软重置到 `HEAD~1`） |
| `o` | 从选中提交新建分支并切换（弹窗输入分支名） |
| `t` | 在选中提交上创建 tag（弹窗输入 tag 名） |
| `Enter`（列表焦点） | 检出选中提交（`git checkout <hash>`） |
| `W` | 查看选中提交与当前工作区的差异（可滚动查看器） |
| `V` | 查看选中提交与当前分支的差异（可滚动查看器） |
| `e` / `E` / `D` | AI 解释该提交（或当前 diff） / AI 代码审查 / AI 生成 PR 描述（查看器内 `j`/`k`、`Ctrl+d`/`Ctrl+u`、`PageUp`/`PageDown` 滚动，`Esc` / `q` 关闭） |

### Files 提交信息编辑框（IDEA Commit 窗口）

| 按键 | 作用 |
| --- | --- |
| `Tab` / 点击编辑框 | 聚焦底部 `Commit Message` 编辑框（出现光标）；输入框为空时若存在 `.gitmessage` / `commit.template` 自动预填 |
| 字符键 / `Enter` / `Backspace` | 输入多行提交信息（`Enter` 换行） |
| `↑` / `↓` | 在空输入框或编辑中回溯最近提交消息（`↓` 回到较新的消息 / 清空） |
| `Ctrl+S` / `Ctrl+Enter` | 提交当前草稿（提交成功后清空草稿并返回列表；空消息会提示错误） |
| `Ctrl+P` | 提交当前草稿并随即推送 |
| `Ctrl+G` | 调用配置的 AI 命令（默认 `opencode run`）生成提交信息草稿并填入编辑框，可继续编辑 |
| `Esc` | 离开编辑框返回文件列表 |

### Stashes

| 按键 | 作用 |
| --- | --- |
| `Space`（列表焦点） / `Enter` | 应用（apply）选中 stash |
| `j` / `k`（详情文件树） | 切换选中 stash 的变更文件并查看单文件 diff |
| `Space`（详情文件树） | 仅应用选中文件的改动（局部 apply） |
| `u` | 弹出（pop）选中 stash |
| `dd` / `x` | 丢弃（drop）选中 stash（需确认） |
| `Ctrl+U`（Stash 备注弹窗） | 切换是否包含未跟踪文件（`git stash push -u`） |

### Worktrees

| 按键 | 作用 |
| --- | --- |
| `Space`（或 `Enter`） | 切换到选中 worktree 所在仓库 |
| `o` | 新增 worktree（可填路径与分支） |
| `dd` / `x` | 删除选中 worktree（需确认，强制删除并丢弃未提交/未跟踪文件；当前/主 worktree 不可删除并弹窗说明原因，git 删除失败也弹窗显示原因） |
| `F` | 对全部已注册仓库执行 fetch |
| `p` | 对全部已注册仓库执行 pull |

### 行级暂存视图（Files 详情焦点）

| 按键 | 作用 |
| --- | --- |
| `j` / `k` | 上下移动选中行 |
| `[` / `]` | 切换到上一个 / 下一个 hunk |
| `t` | 在整块 hunk 模式与单行模式间切换 |
| `s` | 在已暂存 diff（取消暂存）与未暂存 diff（暂存）间切换 |
| `Enter` | 将选中行或 hunk 生成 patch 并应用到索引 |
| `R` | 将选中行或 hunk 反向应用到工作区（回滚该处修改） |
| `e` | 在编辑器中打开当前文件 |
| `Esc` / `q` / `h` | 返回普通 diff |

### 冲突详情（Files 详情焦点，三栏合并视图）

| 按键 | 作用 |
| --- | --- |
| `[` / `]` | 切换到上一个 / 下一个冲突块（标题显示 `[ HUNK cur/total ]`） |
| `Tab` / `Shift+Tab` | 在三栏间切换焦点（Ours → Final Result → Theirs），当前栏边框高亮；也可用鼠标直接点击某一栏的某一行，聚焦该栏并把光标放到点击行（点击 Final Result 行还会定位到该行所在的冲突块） |
| `j` / `k` | 在当前栏移动行光标（滚动自动跟随） |
| 鼠标点击 `→` / `←` | 点击 Final Result 栏左右边框（与两侧栏的间隔）在冲突块所在行显示的 `→` 取该处左边的 Ours、点击 `←` 取该处右边的 Theirs，把该部分送入中间；已合并的冲突块箭头仍保留且已选侧的箭头高亮，再点另一侧箭头会把另一侧也合并进去（两边都要，先后顺序按点击顺序：先 `→` 后 `←` 为 Ours→Theirs，先 `←` 后 `→` 为 Theirs→Ours），再次点击已高亮的箭头会移除该侧，两侧都移除则恢复成未解决的冲突块（多处冲突可逐处分别选择左右） |
| `h` / `l` / `b`（兼容 `o` / `t`） | 当前冲突块只取左边（Ours）/ 只取右边（Theirs）/ 左右都要（Both），中间 Final Result 实时更新；与点击该冲突块的 `→` / `←` 箭头等价 |
| `u` | 撤销上一次冲突块选择或分栏编辑（多步撤销，恢复冲突标记、三栏内容后可重新选择；冲突三栏视图显示时无论焦点在文件列表还是详情栏都走冲突撤销，不会触发全量取消暂存），刷新（`r` / `:refresh`）也会保留已做的冲突选择与已编辑的 Ours / Theirs |
| `Enter` | 应用 Final Result：全部冲突块解决后（标题显示 `Ready`）写回文件并暂存；若这是最后一个冲突文件，会同时完成进行中的合并（`git commit --no-edit`）或继续 cherry-pick / revert / rebase；仍有未解决冲突块时提示剩余数量并拒绝写入 |
| `e` | 编辑当前焦点栏全文（Ours / Final Result / Theirs 均可编辑，弹窗标题标明所编辑的栏；`Ctrl+S` 保存到该栏、`Esc` 取消，仍需 `Enter` 应用 Final Result） |

### blame 视图

`j` / `k` 滚动，`e` 在编辑器中打开当前文件并定位到选中行，`Esc` / `q` 返回普通 diff。

### 交互式 rebase todo 弹窗

| 按键 | 作用 |
| --- | --- |
| `j` / `k` | 选择提交 |
| `J` / `K` | 下移 / 上移提交（重排） |
| `p` / `r` / `s` / `f` / `e` / `d` | pick / reword / squash / fixup / edit / drop |
| `w` | 编辑 reword 后的提交消息 |
| `Enter` | 执行 rebase |
| `Esc` / `q` | 取消 |

### 过滤 / 重命名 / Tag / 重置等弹窗

- **过滤弹窗**（Branches / Log 的 `/`）：字符输入实时生效，`Backspace` 删除，`Ctrl+U` 清空，`Enter` 确认并提示，`Esc` 清空并关闭
- **重命名分支**（`F2`）：输入新名称，`Enter` 确认，`Esc` 取消
- **新建 tag**（`t`）：输入 tag 名，`Enter` 确认，`Esc` 取消
- **从提交新建分支**（Log `o`）：输入分支名，`Enter` 创建并切换，`Esc` 取消
- **新建菜单**（Branches `n`）：`b` 新建分支，`w` 新建 worktree，`Esc` / `q` 关闭
- **重置菜单**（Log `U`）：`s` / `m` / `h` 选择 soft / mixed / hard，`Esc` / `q` 关闭
- **确认弹窗**（撤销提交、force-with-lease 推送、设置 upstream、丢弃文件、drop stash、删除 worktree）：`y` / `Y` / `Enter` 确认，`n` / `N` / `Esc` 取消
- **错误弹窗**（worktree 不可删除、分支被其它 worktree 占用等）：`y` 复制错误原因（弹窗保持打开），`Enter` / `Esc` / `q` / `Space` 关闭
- **非 Git 仓库错误页**：`y` 复制报错信息

### 其他

| 按键 | 作用 |
| --- | --- |
| `Ctrl+G`（提交 / 新建分支弹窗） | 调用配置的 AI 命令（默认 `opencode run`）生成提交信息 / 分支名草稿并填入输入框，不自动提交或建分支 |
| 鼠标滚轮 | 按指针位置分发：停在右侧详情区上下/左右滚动对比内容，停在左侧列表区上下滚动列表；Blame / Hunk / 纯文本详情同样支持横向滚动 |

## 常用命令

- `:r` / `:refresh`：刷新仓库状态
- `:commit` / `:commit <消息>`：打开提交弹窗或直接提交
- `:branch <名称>`：创建并切换到新分支（Branches 视图也可按 `n` 后选 `b`）
- `:pull` / `:push` / `:fetch`：拉取 / 推送 / `fetch --all --prune`
- `:undo`：撤销最近一次提交（确认后软重置到 `HEAD~1`）
- `:graph` / `:g`：切到 Log 视图并切换为 Graph 显示方式；`:log` / `:lg`：切到 Log 视图并保持当前显示方式
- `:log <关键词>`：切到 Log 视图并按提交消息过滤；`:log-clear`：清除 Log 作用域与过滤条件
- `:ai explain` / `:ai review` / `:ai pr`：对选中提交 / 当前变更执行 AI 解释、代码审查、生成 PR 描述
- `:worktrees` / `:wt`：切到 Worktrees 视图并刷新各仓库状态
- `:repo <路径>`：注册并切换到指定仓库
- `:worktree switch <路径>`：切换到指定 worktree；`:worktree <路径> [分支]` 新增；`:worktree remove <路径>` 删除
- `:blame [路径]` / `:hunk [路径]`：打开行级 blame / 行级暂存（省略路径时用选中文件）
- `:tree` / `:flat`：启用 / 关闭 Files 目录分组
- `:rebase` / `:rebase -i` / `:rebase <hash>`：打开交互式 rebase todo
- `:cherry-pick [hash]` / `:revert [hash]`：cherry-pick / revert（省略 hash 时用选中提交）
