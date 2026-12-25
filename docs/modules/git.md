# Git（`4`）

基于启动时所在的工作目录读取当前 Git 仓库。

## 功能

- 四个子视图：Files（`F`）、Branches（`B`）、Log（`L`）、Stashes（`S`），`[` / `]` 循环切换
- 暂存 / 取消暂存（`Space`）、全部暂存（`a`）、重置（`u`）、提交（`c`）、放弃修改（`X`）
- 分支检出（`Enter`）、新建并切换分支（Branches 视图按 `n` 或 `:branch <name>`）、Pull（`p`）/ Push（`P`）
- Diff / Branch Info / Commit Show / Stash Diff 详情面板：**diff 分页**（详情窗格 `n` 下一页、`p` 上一页，标题栏显示 `page x/y`），**语法高亮**（按文件区块区分 `diff --git`、`index`、`---`/`+++`、`@@` hunk、增删行，并对代码做 token 级着色：字符串、数字、注释、关键字、类型名）
- **Stash 管理**：`S` 进入 Stashes 视图并选择某个 stash 查看完整 diff；`s` 暂存当前改动（可填备注），`Enter` 应用（apply），`u` 弹出（pop），`d` 丢弃（drop，先确认 `y`/`n`）
- **冲突解决入口**：存在未合并文件（`UU`/`AA`/`DD` 等）时文件列表以红色 `conflict` 标记，顶部显示 `⚠ N conflicts` 徽标；在冲突文件上按 `Enter` 或按 `C` 打开冲突解决弹窗，可选 **Accept Ours**（`o`/`1`）、**Accept Theirs**（`t`/`2`）、**Mark Resolved**（`m`/`3`，仅 `git add`）、**Abort**（`a`，合并 / rebase 中止）；存在 MERGE_HEAD / rebase 目录时顶部显示 `merging` / `rebasing` 徽标
- `Ctrl+h/j/k/l` 在列表与详情之间切换

## 键位

| 按键 | 作用 |
| --- | --- |
| `F` / `B` / `L` / `S` | Files / Branches / Log / Stashes（`[` / `]` 循环切换） |
| `Space`、`a` / `u` | 暂存选中文件、全部暂存 / 取消暂存 |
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

## 常用命令

- `:r` / `:refresh`：刷新仓库状态
- `:commit` / `:commit <消息>`：打开提交弹窗或直接提交
- `:branch <名称>`：创建并切换到新分支（Branches 视图也可按 `n`）
- `:pull` / `:push`：拉取 / 推送
