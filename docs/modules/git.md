# Git（`4`）

基于启动时所在的工作目录读取当前 Git 仓库；可在运行期切换仓库与 worktree，切换结果会写入会话并在下次启动时恢复。

## 功能

- 六个子视图：Files（`F`）、Branches（`B`）、Log（`L`）、Graph（`G`）、Stashes（`S`）、Worktrees（`W`），`[` / `]` 循环切换；顶部徽标显示当前仓库名、分支、冲突数与进行中的操作（merging / rebasing / cherry-picking / reverting）
- 暂存 / 取消暂存（`Space`）、全部暂存（`a`）、重置（`u`）、提交（`c`）、放弃修改（`X`）
- 分支检出（`Enter`）、新建并切换分支（Branches 视图按 `n` 或 `:branch <name>`）、Pull（`p`）/ Push（`P`）
- Diff / Branch Info / Commit Show / Stash Diff 详情面板：**diff 分页**（详情窗格 `n` 下一页、`p` 上一页，标题栏显示 `page x/y`），**语法高亮**（按文件区块区分 `diff --git`、`index`、`---`/`+++`、`@@` hunk、增删行，并对代码做 token 级着色：字符串、数字、注释、关键字、类型名）
- **Stash 管理**：`S` 进入 Stashes 视图并选择某个 stash 查看完整 diff；`s` 暂存当前改动（可填备注），`Enter` 应用（apply），`u` 弹出（pop），`d` 丢弃（drop，先确认 `y`/`n`）
- **冲突解决入口**：存在未合并文件（`UU`/`AA`/`DD` 等）时文件列表以红色 `conflict` 标记，顶部显示 `⚠ N conflicts` 徽标；在冲突文件上按 `Enter` 或按 `C` 打开冲突解决弹窗，可选 **Accept Ours**（`o`/`1`）、**Accept Theirs**（`t`/`2`）、**Mark Resolved**（`m`/`3`，仅 `git add`）、**Continue**（`c`，继续 cherry-pick / revert / rebase）、**Abort**（`a`，中止对应操作）
- **图形化 log**：Graph 视图按 `git log --graph --oneline --decorate` 渲染分支拓扑（含合并线 `|\`、`|/`）、引用标签与提交主题，选中提交可查看详情；Log / Graph 视图支持 cherry-pick、revert 与交互式 rebase
- **行级暂存**：在 Files 视图按 `h` 打开 hunk 视图，解析 unified diff 后逐行选择，用 `git apply --cached` 只暂存/取消暂存单行或单个 hunk；`d` 在已暂存与未暂存 diff 间切换
- **行级 blame**：Files 视图按 `b` 打开 `git blame --line-porcelain` 结果，按提交哈希着色分组，显示作者、日期、摘要与源码行
- **交互式 rebase**：在 Log / Graph 选中当前分支上的提交后按 `i`，弹出 todo 编辑弹窗，支持 pick / reword / squash / fixup / edit / drop、上下重排与改写提交消息；执行时通过二进制自带的隐藏编辑器模式（`--git-sequence-editor` / `--git-message-editor`）接管 `GIT_SEQUENCE_EDITOR` 与 `GIT_EDITOR`，无需外部编辑器
- **多仓库与 worktree**：Worktrees 视图列出 `git worktree list --porcelain` 结果，`Enter` 切换当前仓库、`a` 新增 worktree（可指定分支）、`d` 删除（需确认）；也可用 `:repo <path>` / `:worktree switch <path>` 切换任意仓库；仓库列表与当前仓库路径写入会话持久化
- `Ctrl+h/j/k/l` 在列表与详情之间切换

## 键位

| 按键 | 作用 |
| --- | --- |
| `F` / `B` / `L` / `G` / `S` / `W` | Files / Branches / Log / Graph / Stashes / Worktrees（`[` / `]` 循环切换） |
| `Space`、`a` / `u` | 暂存选中文件、全部暂存 / 取消暂存 |
| `h` / `b`（Files） | 打开行级暂存视图 / 行级 blame |
| `Y` / `R` / `i`（Log、Graph） | Cherry-pick / Revert / 交互式 rebase（基于选中提交） |
| `Enter`（Worktrees） | 切换到选中 worktree 所在仓库 |
| `a` / `d`（Worktrees） | 新增 worktree（可填路径与分支）/ 删除（需确认） |
| `c` | 提交（弹窗输入消息） |
| `s` | 暂存当前改动（Stash push，可填备注） |
| `Enter` | 分支：检出；Stash：应用（apply）；冲突文件：打开冲突解决弹窗 |
| `n`（Branches 视图） | 新建并切换分支 |
| `u` / `d`（Stashes） | 弹出（pop） / 丢弃（drop，需确认） |
| `n` / `p`（详情窗格） | Diff 下一页 / 上一页（多页时） |
| `C` | 打开冲突解决弹窗（有冲突时） |
| `X` | 放弃修改（需确认） |
| `p` / `P`（列表焦点） | Pull / Push |
| `Ctrl+h/j/k/l` | 列表 / 详情切换 |

### 行级暂存视图（Files 详情焦点）

| 按键 | 作用 |
| --- | --- |
| `j` / `k` | 上下移动选中行 |
| `J` / `K` | 切换到下一个 / 上一个 hunk |
| `t` | 在整块 hunk 模式与单行模式间切换 |
| `d` | 在已暂存 diff（取消暂存）与未暂存 diff（暂存）间切换 |
| `Space` / `Enter` | 将选中行或 hunk 生成 patch 并应用到索引 |
| `Esc` / `h` | 返回普通 diff |

### blame 视图

`j` / `k` 滚动，`Esc` / `b` 返回普通 diff。

### 交互式 rebase todo 弹窗

| 按键 | 作用 |
| --- | --- |
| `j` / `k` | 选择提交 |
| `J` / `K` | 下移 / 上移提交（重排） |
| `p` / `r` / `s` / `f` / `e` / `d` | pick / reword / squash / fixup / edit / drop |
| `w` | 编辑 reword 后的提交消息 |
| `Enter` | 执行 rebase |
| `Esc` / `q` | 取消 |

## 常用命令

- `:r` / `:refresh`：刷新仓库状态
- `:commit` / `:commit <消息>`：打开提交弹窗或直接提交
- `:branch <名称>`：创建并切换到新分支（Branches 视图也可按 `n`）
- `:pull` / `:push`：拉取 / 推送
- `:graph` / `:g`：切到 Graph 视图
- `:worktrees` / `:wt`：切到 Worktrees 视图
- `:repo <路径>`：注册并切换到指定仓库
- `:worktree switch <路径>`：切换到指定 worktree；`:worktree <路径> [分支]` 新增；`:worktree remove <路径>` 删除
- `:blame [路径]` / `:hunk [路径]`：打开行级 blame / 行级暂存（省略路径时用选中文件）
- `:rebase` / `:rebase -i` / `:rebase <hash>`：打开交互式 rebase todo
- `:cherry-pick [hash]` / `:revert [hash]`：cherry-pick / revert（省略 hash 时用选中提交）
