# GitHub

GitHub 模块是独立顶层工作区 `5:github`，通过本机 [`gh` CLI](https://cli.github.com/) 浏览与操作当前仓库的 Pull Request、Issue 与 GitHub Actions 运行记录，并查看登录账号的年度贡献热力图，无需在浏览器和终端之间来回切换。进入 GitHub 页默认打开 **Summary**（汇总首页），展示当前账号的年度贡献热力图，底部附当前仓库概览（open PR / Issue 数、最近 7 天 Actions 成功率、最近一次合并）。

> 与 Git 模块共用仓库上下文：进入 GitHub 页时使用 Git 模块当前的仓库目录（默认是启动目录所在的 Git 仓库），在 Git 模块切换仓库后回到 GitHub 会自动按新仓库重新加载。

## 环境要求

- 安装 `gh` 并登录：`gh auth login`（使用 `gh auth status` 检查登录状态，token 至少具备 `repo` 权限）
- 可访问 GitHub 网络

所有 `gh` 调用都在后台异步执行（不阻塞界面），并关闭交互提示（`GH_PROMPT_DISABLED=1`、`NO_COLOR=1`）；列表与详情通过 `--json` 读取，贡献热力图通过 `gh api graphql` 查询。

- 未安装 `gh` 或未登录时，整页显示错误状态与 `Press r to retry`，修复环境后按 `r` 重试即可
- 其他普通失败（网络抖动、接口报错等）显示在对应区域：列表内联提示、详情内联提示、写操作弹出错误弹窗；按 `r` 可重新加载
- 写操作成功后通过 Toast 提示结果并自动刷新列表（checkout PR 同时通知 Git 模块刷新状态）

## 界面布局

```text
┌ GitHub · owner/repo ─────────────────────────────────────────⠋ ┐
│  Summary 833   Pulls 3   Issues 1   Actions 10  │ Filter: Open │
├────────────────────────────┬────────────────────────────────────┤
│  Pulls                      │  Details / Pull #12                │
│  ▶ ● #12 Fix login          │  # 12 Fix login                    │
│    ● #11 Add tests          │  ● OPEN  by @alice                 │
│    ✔ #9  Release 1.0        │  branch: feat/x → main             │
│                             │  checks: ✓ 3 · ✗ 0 · ◌ 1 · ⊘ 0     │
│                             │  ── Description ──                 │
│                             │  ...                               │
└────────────────────────────┴────────────────────────────────────┘
```

- **顶部标题栏**：左侧显示 ` GitHub ` 或 ` GitHub · owner/repo `，右上角在有后台请求时显示 spinner
- **子视图胶囊**：`Summary` / `Pulls` / `Issues` / `Actions` 及各项数量（`Summary` 显示当年贡献总数，且为默认首页），右侧显示当前过滤条件（`Summary` 显示 `Contribution calendar`，Actions 显示 `Latest 30 workflow runs`）
- **左侧列表** / **右侧详情**：`42% / 58%` 分栏；`Tab` / `Enter` 或点击切换焦点（`Summary` 首页改为贡献热力图：日历面板 + 右侧年份列表）
- **模态弹窗**：确认、输入与日志查看器打开时覆盖全屏并吞掉下层点击

## 子视图与过滤

| 子视图 | 列表内容 | 过滤条件（`f` / `F` 循环） |
| --- | --- | --- |
| **Summary**（默认首页） | 当前登录账号的年度贡献热力图（`viewer.contributionsCollection`） | —（按年份切换，见下文） |
| **Pulls** | 当前仓库 PR，按更新排序（最多 30 条） | `Open`（默认）/ `Review requested`（`--search review-requested:@me`）/ `All` |
| **Issues** | 当前仓库 Issue，按更新排序（最多 30 条） | `Assigned to me`（默认，`--assignee @me`）/ `Created by me`（`--author @me`）/ `All open` |
| **Actions** | 最近 30 条 workflow run | — |

列表左侧用状态图标区分条目：

- PR / Issue / Run：`●` 打开、`✔` 已完成/已合并/成功、`◐` 草稿、`✕` 关闭/失败、`◌` 进行中/等待、`⊘` 跳过/取消
- 列表选中项前显示 `▶ `；`j` / `k` / `↑` / `↓` 移动选中项并自动加载右侧详情

## 详情面板

### Pull Request

- 标题、状态（`● OPEN` / `◐ DRAFT` / `✔ MERGED` / `✕ CLOSED`）、作者、分支 `head → base`
- 审核结论 / 可合并状态 / 合并状态、变更统计 `+additions -deletions · N files`、标签、负责人、时间与链接
- **Checks 汇总**：`checks: ✓ 通过 · ✗ 失败 · ◌ 等待 · ⊘ 跳过`，最多列出 12 条检查（超出显示 `… N more checks`）
- 描述（空则 `(no description)`，最多 500 行，超出显示 `… (truncated)`）
- 评论：仅显示最新 3 条，更早的评论折叠为 `… N earlier comments hidden`

### Issue

标题、状态（`● OPEN` / `✔ CLOSED`）、作者、负责人、标签、时间与链接、描述与最新 3 条评论（规则同 PR）。

### Workflow Run

- 标题、状态（`✔ success` / `✕ failure` / `⊘ skipped` / `⊘ cancelled` / `● completed` / `◌ pending`）、workflow 名称
- 分支 / 触发事件 / 短提交 SHA（前 7 位）、时间与链接
- `── Jobs (N) ──`：最多列出 20 个 job 及其步骤状态（超出显示 `… N more jobs`），底部提示 `Press l to view run logs`

详情内容较长时，焦点在详情面板（`Tab`）后可用 `j` / `k`、`↑` / `↓`、`PgUp` / `PgDn`、`Ctrl+d` / `Ctrl+u`、`gg` / `G` 滚动。

## 贡献热力图（Summary 首页）

`Summary` 是 GitHub 页的默认首页（`1` 或 `:summary` / `:contributions` 进入），展示当前 `gh` 登录账号的 GitHub 贡献日历，按年查询（`from=YYYY-01-01T00:00:00Z` 到 `to=YYYY-12-31T23:59:59Z`，默认当前年份）：

```text
┌ Contributions ───────────────────────────────────────────┐┌ Years ────┐
│ 833 contributions in 2026                                ││ 2026      │
│      Jan   Feb   Mar   Apr   May   Jun   Jul  ...        ││ 2025      │
│ Mon  ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■    ││ 2024      │
│ Wed  ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■    ││ 2023      │
│ Fri  ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■ ■    ││ 2022      │
│                                Less ■ ■ ■ ■ ■  More      ││ 2021      │
│ 3 contributions on Jan 1, 2026                           │└───────────┘
│ h/l day · j/k week · y/Y year · gg/G first/last · ...    │             │
└──────────────────────────────────────────────────────────┘             │
├────────────────────────────────────────────────────────────────────────┤
│ Repository  PRs 3 open · Issues 1 open · Actions 7d: 92% (11/12) · ... │
└────────────────────────────────────────────────────────────────────────┘
```

- **年度标题**：`N contributions in YYYY`，统计该年全年贡献总数；数据加载时显示 spinner，失败在当前面板内显示错误，`r` 可重试
- **热力图网格**：7 行对应周日 → 周六（左侧标注 `Mon` / `Wed` / `Fri`），每列一周；顶部按月份首日所在周标注 `Jan`…`Dec`（空间不足时自动跳过重叠标签）
- **色块分级**：0 次贡献使用弱边框色，1–4 级依次使用由浅到深的 GitHub 绿色阶；当前选中日期改用选中色（黄色）加粗突出，与普通色块区分
- **图例与选中日期**：右下角 `Less ■ ■ ■ ■ ■ More`；下方显示选中日期信息，如 `No contributions on Jan 2, 2026`、`1 contribution on Jan 5, 2026`、`3 contributions on Jan 1, 2026`
- **年份列表**：右侧 `Years` 面板列出当年及之前 5 年（共 6 个年份），当前年份高亮；`y` / `Y` 或点击年份切换，切换后按新年份重新查询
- **选中光标**：默认选中今天（若不在当前日历内则选中该年最后一天）；`h` / `l`（或 `←` / `→`）前后移动一天，`k` / `j`（或 `↑` / `↓`）按周移动（±7 天），`gg` / `G` 跳到该年首日 / 末日；越界时保持不动
- **自适应宽度**：终端足够宽时每个色块占 2 列（色块 + 空格），空间不足时压缩为 1 列；仍不足时右侧超出部分裁剪显示
- 贡献日历按账号维度展示，与 Git 模块当前仓库无关，但同样需要 `gh` 已登录

### 仓库概览条

Summary 底部固定一行 `Repository` 面板，复用 Git 模块与 GitHub 模块共用的仓库上下文（Git 模块切换仓库后自动按新仓库重载），展示当前仓库：

- `PRs N open · Issues N open`：仓库当前打开的 PR / Issue 总数（GraphQL `pullRequests` / `issues` 的 `totalCount`，不受 Pulls / Issues 子视图过滤条件影响）
- `Actions 7d: R% (success/total)`：最近 7 天内已完成 workflow run 的成功率（取最近 100 条 run，排除 `skipped` / `neutral` 与未完成运行；无已完成运行时显示 `Actions 7d: no completed runs`）
- `Last merged: #N title · YYYY-MM-DD`：最近一次合并的 PR（按最近更新的 20 个已合并 PR 中 `mergedAt` 最大值；从未合并显示 `Last merged: none`；标题过长截断为 32 字符加 `…`）

该面板独立异步加载，失败只在面板内显示 `Failed to load: …`，不影响热力图；`r` 或 `:refresh` 同时刷新热力图与仓库概览；合并 / 关闭 / 重开等写操作成功后也会使仓库概览失效，下次进入 Summary 时重新加载。

## 键位

### 通用（Normal 模式）

| 按键 | 作用 |
| --- | --- |
| `1` / `2` / `3` / `4` | 切换子视图：Summary（首页）/ Pulls / Issues / Actions |
| `[` / `]` | 循环切换子视图 |
| `Tab` / `Enter` | 切换列表 / 详情焦点（列表为空时停留在列表） |
| `Esc` | 详情焦点回到列表（弹窗打开时为关闭弹窗） |
| `j` / `k` / `↑` / `↓` | 列表移动选中项 / 详情滚动一行 |
| `gg` / `G` | 列表跳到首项 / 末项；详情跳到顶部 / 底部 |
| `PgUp` / `PgDn`、`Ctrl+u` / `Ctrl+d` | 详情翻页 |
| `f` / `F` | 循环切换过滤条件（Pulls / Issues） |
| `o` | 在浏览器中打开选中项（PR / Issue / Run） |
| `r` | 刷新；环境错误或仓库变化时重新初始化 |

### Pulls

| 按键 | 作用 |
| --- | --- |
| `a` | 对当前 PR 详情生成流式 AI 摘要（`j`/`k` 滚动、`y` 复制、`Esc`/`q` 关闭） |
| `c` | 检出选中 PR 的分支（`gh pr checkout`，成功后刷新列表并通知 Git 模块） |
| `m` | 合并选中 PR（弹出确认框：`y` merge commit / `s` squash / `r` rebase / `Esc` 取消） |
| `x` | 关闭选中 PR（确认框内 `y` / `Y` / `Enter` 确认，`n` / `Esc` 取消） |
| `X` | 重新打开选中 PR |

### Issues

| 按键 | 作用 |
| --- | --- |
| `a` | 对当前 Issue 详情生成流式 AI 摘要（`j`/`k` 滚动、`y` 复制、`Esc`/`q` 关闭） |
| `n` | 新建 Issue（输入弹窗，需已成功识别仓库） |
| `c` | 评论选中 Issue（输入弹窗） |
| `x` | 关闭选中 Issue（确认框） |
| `X` | 重新打开选中 Issue |

### Actions

| 按键 | 作用 |
| --- | --- |
| `l` | 查看选中 run 的日志（先取失败步骤日志 `--log-failed`，为空时回退完整 `--log`） |
| `R` | 重新运行选中 run（确认框） |

### Summary（首页）

| 按键 | 作用 |
| --- | --- |
| `h` / `l`（`←` / `→`） | 选中日期前后移动一天 |
| `k` / `j`（`↑` / `↓`） | 选中日期前 / 后一周（±7 天） |
| `gg` / `G` | 跳到该年第一天 / 最后一天 |
| `y` / `Y` | 切换到更早 / 更晚的年份并重新加载 |
| `r` | 重新加载当前年份贡献数据 |

> 在 Summary 首页下，`j` / `k` / `h` / `l` 用于移动日历光标，列表相关的操作键（`Tab`、`o`、`c`、`x`、`X`、`m`、`n`、`l` 日志、`R`、`f` / `F`）不生效；`2`–`4`、`[` / `]` 仍可切换子视图。

### 弹窗内键位

| 弹窗 | 按键 |
| --- | --- |
| 确认框 | `y` / `Y` / `Enter` 确认，`n` / `N` / `Esc` 取消；合并 PR 时 `y` / `s` / `r` 选择合并方式 |
| 错误弹窗 | `y` 复制错误信息到剪贴板（成功后 Toast 提示），`Esc` / `Enter` / `q` 关闭 |
| 评论输入 | 直接输入多行评论，`Ctrl+E` 在外部编辑器（`$EDITOR` / 宿主 Neovim）中编辑正文、保存后回写，`Ctrl+S` 提交（空内容会提示必填），`Esc` 取消 |
| 新建 Issue | `Title` 与 `Body` 两个字段：`Tab` / `Enter` 从标题切到正文，正文内 `Tab` 切回标题；`Ctrl+E` 在外部编辑器中编辑正文、保存后回写；`Ctrl+S` 提交（标题为空会提示必填），`Esc` 取消 |
| Run 日志查看器 | `j` / `k`、`↑` / `↓` 滚动，`Ctrl+d` / `Ctrl+u` 或 `PgDn` / `PgUp` 翻页，`gg` / `G` 顶部 / 底部，`Esc` / `q` 关闭 |
| AI 摘要查看器 | Pulls / Issues 详情焦点按 `a`（或 `:ai`）流式生成 Issue / PR 摘要；`j` / `k`、`g` / `G` 滚动，`y` 复制，`Esc` / `q` 关闭 |

## `:` 命令

| 命令 | 说明 |
| --- | --- |
| `:refresh` | 刷新当前视图（等同于 `r`） |
| `:summary` | 切到 Summary 首页 |
| `:pulls` / `:prs` | 切到 Pulls 子视图 |
| `:issues` | 切到 Issues 子视图 |
| `:actions` / `:runs` | 切到 Actions 子视图 |
| `:contributions` / `:contrib` | 切到 Summary 首页（贡献热力图） |
| `:ai` | 对当前 Issue / PR 详情生成流式 AI 摘要（同 `a`） |

顶层切换：全局 `5`、`:5`、`:github` 或命令行 `x github`。

## 鼠标操作

| 区域 | 单击 |
| --- | --- |
| 顶部 `Summary` / `Pulls` / `Issues` / `Actions` 胶囊 | 切换子视图 |
| 贡献热力图色块 | 选中该日期并更新下方信息 |
| 右侧 `Years` 年份行 | 切换到该年份 |
| 左侧列表行 | 选中并加载该条详情 |
| 左侧列表窗格空白处 | 焦点移到列表 |
| 右侧详情窗格 | 焦点移到详情 |
| 弹窗打开时 | 点击被遮罩吞掉，不触发下层控件 |

## 会话恢复

会话会记住 GitHub 页的子视图（Summary / Pulls / Issues / Actions）以及 Pulls、Issues 各自的过滤条件，重启后自动恢复；旧会话中的 `contributions` 子视图会按 `Summary` 首页恢复。

## 已知限制

- 列表仅加载最近 30 条；更早的记录请在浏览器（`o`）或 `gh` 命令行中查看
- 依赖本机 `gh` 登录状态与网络；离线或被墙时显示对应错误，恢复后按 `r` 重试
- 合并 / 关闭 / 重新打开 / 评论 / 新建 Issue / 重跑 / 检出 PR 直接作用于真实 GitHub 仓库，需要相应权限
- 评论与 Issue 输入框为纯文本编辑，不支持 Markdown 预览
- 贡献热力图仅显示当前登录账号的数据，年份列表固定为当年及之前 5 年；每次切换年份会重新请求 GitHub GraphQL API
- 仓库概览的 Actions 成功率只统计最近 100 条 workflow run（按创建时间过滤最近 7 天），运行量特别大的仓库可能少计；最近合并取自最近更新的 20 个已合并 PR
