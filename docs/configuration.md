# 配置与数据文件

## 外观与主题

- 界面不绘制整屏底色（`theme::BG_SURFACE = Color::Reset`），终端自身的背景色 / 透明度会直接透出来；边框、选中行、胶囊标签、状态栏胶囊和弹窗仍保留各自配色。
- 支持深色（TokyoNight 暗色）与浅色两套配色，浅色终端下使用深色前景与高对比度强调色。

## 配置文件

配置文件：`~/.xdeck/config.json`（也可用环境变量 `XDECK_CONFIG` 指定路径），缺失或字段不全时使用默认值：

```json
{
  "theme": "dark",
  "tick_ms": 250,
  "auto_archive_check_secs": 60,
  "reminder_check_secs": 1,
  "session_save_secs": 5,
  "http_work_dir": null,
  "http_workspaces": [],
  "code_repo": null,
  "check_updates": true,
  "update_check_interval_hours": 24,
  "keymap": {
    "telescope": "Ctrl+P",
    "command": ":",
    "help": "?",
    "quit": "q",
    "tabs": ["1", "2", "3", "4", "5", "6", "7"]
  },
  "git_branch_prefixes": ["feat", "fix", "hotfix", "refactor", "docs", "chore", "test", "perf", "style", "build", "ci", "revert"],
  "ai_command": ["opencode", "run", "--format", "json", "--title", "xdeck AI 草稿", "--model", "{model}", "{prompt}"],
  "ai_model": null,
  "ssh_hosts": []
}
```

每项均可用环境变量覆盖：

| 配置项 | 环境变量 | 默认值 | 说明 |
| --- | --- | --- | --- |
| `theme` | `XDECK_THEME` | `dark` | 配色：`dark` / `light` |
| `tick_ms` | `XDECK_TICK_MS` | `250` | 主事件循环刷新间隔（毫秒，限制 50–60000） |
| `auto_archive_check_secs` | `XDECK_AUTO_ARCHIVE_CHECK_SECS` | `60` | 检查是否到达每周一 00:00 自动归档时点的轮询间隔（秒，限制 1–86400） |
| `reminder_check_secs` | `XDECK_REMINDER_CHECK_SECS` | `1` | Todo 提醒轮询间隔（秒） |
| `session_save_secs` | `XDECK_SESSION_SAVE_SECS` | `5` | 会话自动保存间隔（秒） |
| `http_work_dir` | `XDECK_HTTP_WORK_DIR` | `null`（自动发现，兜底为系统临时目录下 `x-http`） | HTTP 固定工作目录，支持 `~` 前缀；**配置后启动时直接使用该目录，不再按当前目录自动发现**，可从任意目录启动 `x`。未配置时才自动发现当前目录 / 上级目录的集合，均不命中时使用 `<系统临时目录>/x-http`；只有真正回退到临时目录且常用工作区列表非空时才弹出选择器 |
| `http_workspaces` | `XDECK_HTTP_WORKSPACES`（逗号分隔） | `[]` | 常用 HTTP 工作区目录列表（支持 `~`，最多 20 项、去重），与自动记录的「最近打开」工作区合并展示在 `:workspaces` 选择器中；最近记录按「近期优先 + 使用次数加权」排序，上次会话工作区置顶标记 `[last]`、当前工作区标记 `[current]`，支持模糊过滤与滚动状态提示；仅回退到临时目录且列表非空时启动自动弹出 |
| `code_repo` | `XDECK_CODE_REPO` | `null`（向上查找 Gradle / `.git`） | 代码仓库根目录，用于解析请求 `docs` 末尾的 `x-code` 源码绑定并作为 `gl` 源码选择器的扫描根，支持 `~`；未配置时从 HTTP 工作区向上查找 `settings.gradle.kts` / `settings.gradle` / `.git` |
| `check_updates` | `XDECK_CHECK_UPDATES` | `true` | 启动时后台检查 GitHub 新版本；设为 `0` / `false` 关闭 |
| `update_check_interval_hours` | `XDECK_UPDATE_CHECK_INTERVAL_HOURS` | `24` | 更新检查缓存有效期（小时，限制 1–8760） |
| `keymap.telescope` | `XDECK_KEYMAP_TELESCOPE` | `Ctrl+P` | 打开 Telescope 全局模糊搜索 |
| `keymap.command` | `XDECK_KEYMAP_COMMAND` | `:` | 进入命令行模式 |
| `keymap.help` | `XDECK_KEYMAP_HELP` | `?` | 打开 / 关闭帮助浮窗 |
| `keymap.quit` | `XDECK_KEYMAP_QUIT` | `q` | 退出应用 |
| `keymap.tabs` | `XDECK_KEYMAP_TABS`（逗号分隔） | `["1","2","3","4","5","6","7"]` | 依次切换 Todo / Docker / HTTP / Git / GitHub / Utils / SSH |
| `git_branch_prefixes` | `XDECK_GIT_BRANCH_PREFIXES`（逗号分隔） | `["feat","fix","hotfix","refactor","docs","chore","test","perf","style","build","ci","revert"]` | Todo 一键生成 Git 分支名时可选的前缀，按顺序去重、统一小写，仅保留 `[a-z0-9_-]`；全部非法时回退默认列表。第一项是一键 `b` 的默认前缀 |
| `ai_command` | `XDECK_AI_COMMAND`（JSON 数组或空白分隔，数组可保留含空格参数） | `["opencode","run","--format","json","--title","xdeck AI 草稿","--model","{model}","{prompt}"]` | **TUI 内 AI 草稿**（提交信息 / 分支名生成）调用的命令模板，数组第一项为可执行文件或包装脚本（支持 `~/` 展开）；`{prompt}` 替换为完整提示词（未出现时自动追加到末尾），`{model}` 替换为 `ai_model`（未配置时独立的 `{model}` 及其前一个 `--` 标志一并省略）。可换成任意 CLI，例如 `["claude","-p","{prompt}"]`；输出优先按 OpenCode JSONL 提取文本，否则直接使用纯文本 stdout。模板为空、首项以 `-` 开头、含空项/控制字符、超过 32 项或单项超过 1024 字符时回退默认值；仅当可执行文件名为 `opencode` 时才执行临时 session 清理 |
| `ai_model` | `XDECK_AI_MODEL` | `null`（跟随 OpenCode 默认模型） | 替换 `ai_command` 中 `{model}` 占位符的模型名，格式 `provider/model#variant`（如 `magpie/grok/grok-4.7`）；仅允许字母数字与 `/ . _ - + @ : #`、首字符为字母数字且不超过 128 字符，非法值回退 `null`。默认命令模板中对应 `opencode run --model`，仅影响 TUI 内 AI 草稿，不影响终端里直接运行的 `opencode` 及其默认模型 |
| `ssh_hosts` | `XDECK_SSH_HOSTS`（逗号分隔） | `[]` | 补充到 SSH 模块主机列表的别名（支持 `user@host`），与 `~/.ssh/config` 合并并去重；仅允许 `[A-Za-z0-9._@-]`、长度 ≤ 128 且不能以 `-` 开头，最多 200 项 |

## 全局键位配置

`keymap` 只覆盖 Normal 模式下的全局键位，模块内键位不受影响。键位写法支持组合键（不区分大小写，如 `ctrl+p`、`Ctrl+Space`、`Alt+F2`、`Super+Enter`）与单键（`:`、`?`、`F1`、`space`、单个字符）；`Ctrl+C` 固定为保底退出键，不可覆盖。

```json
{
  "keymap": {
    "telescope": "Ctrl+Space",
    "command": ";",
    "help": "F1",
    "quit": "Z",
    "tabs": ["F2", "F3", "F4", "F5", "F6", "F7", "F8"]
  }
}
```

- 未填写的项使用默认值；单项写法无效时仅该项回退到默认值，不影响其他配置
- 同一按键被多项占用时按 `telescope` → `command` → `help` → `quit` → `tabs` 的优先级生效，建议避免与模块内键位冲突
- `tabs` 可按顺序填入少于 7 个键位，未覆盖的工作区改用 `:1`–`:7` 或 `:todo`–`:ssh` 命令切换
- 帮助浮窗（`?`）标题和 Telescope 标题都会显示当前生效的键位

## 数据与状态文件

状态文件位于 `~/.xdeck/`，均为普通 JSON，可直接备份或删除。目录权限为 `0700`、文件权限为 `0600`（仅当前用户可读写），写入采用唯一临时文件 + `fsync` + rename 的原子方式；同一时间只允许一个 xdeck 实例持有 `~/.xdeck/.lock`，第二个实例启动时会提示并退出，避免相互覆盖状态：

| 文件 | 内容 |
| --- | --- |
| `todos.json` | Todo 列表、集合与集合样式（图标 / 颜色）、仓库子集合（`repo_sub_collections`）、归档、提醒、优先级、截止日期、备注、子任务、任务重复及限制（截止日期 / 次数）、分支关联、保存的过滤视图与每周自动归档执行时间 `last_auto_archive`（带 `version` 字段；写入采用 500ms 防抖并原子落盘；每次写入前上一版备份为 `todos.json.bak`；解析失败时备份为 `todos.json.corrupt-<时间戳>` 并以空库启动；版本高于当前程序时备份为 `todos.json.future-<时间戳>` 并进入只读模式） |
| `http_history.json` | HTTP 请求历史（按工作区根路径隔离，每个工作区最近 50 条，并标注来源集合；兼容旧版扁平数组自动迁移） |
| `http_active_env.json` | HTTP 当前激活环境（按工作区根路径保存环境名称，避免切换集合后索引串环境；兼容旧版全局索引自动迁移） |
| `http_recent_workspaces.json` | HTTP 最近打开的工作区（路径、使用次数、最近使用时间，最多 20 条；用于常用工作区选择列表） |
| `session.json` | 会话恢复：当前标签页、Docker 子视图与当前连接（context / Podman / 远程后端）、HTTP 工作区与请求编辑状态（按 `http_workspace` 隔离）、Git 子视图与仓库列表、GitHub 子视图（Summary / Pulls / Issues / Actions）与 Pulls / Issues 过滤条件、Todo 集合与看板选中项、Todo 搜索 / 标签过滤条件、SSH 选中主机、最近连接别名、主机集合与当前集合、主机备注、命令行历史；不保存密码或密钥内容 |
| `ssh_hosts.json` | SSH 模块手动添加的连接（别名、主机、用户、端口、密钥路径；不保存密码或密钥内容，详见 [SSH 使用说明](modules/ssh.md#主机来源)） |
| `update_check.json` | 最近一次更新检查时间与最新版本 tag 缓存 |
| `config.json` | 主题色、刷新间隔、自动归档检查间隔、提醒轮询间隔、会话保存间隔、HTTP 工作目录 `http_work_dir`、常用工作区 `http_workspaces`、更新检查配置、全局键位 `keymap`、Git 分支前缀 `git_branch_prefixes`、AI 命令模板 `ai_command`、AI 草稿模型 `ai_model`、SSH 补充主机 `ssh_hosts` |

HTTP 请求本身和环境变量直接保存在 OpenCollection 工作区目录中（`opencollection.yml`、`folder.yml`、`environments/*.yml` 与请求 `.yml` 文件），不会写入 `~/.xdeck/`。
