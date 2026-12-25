# devbox-tui

一个用 Rust 写的开发者一站式终端工作台（TUI）：**Todo 待办与集合、Docker、HTTP 客户端、Git、常用工具**五个模块放在同一个界面里，Neovim 风格键位，单文件约 2.5 MB，常驻内存约 9 MB。

![Todo 看板](docs/screenshots/todo.png)

## 目录

- [功能](#功能)
- [截图](#截图)
- [安装](#安装)
- [使用](#使用)
- [数据与状态文件](#数据与状态文件)
- [开发](#开发)
- [参与贡献](#参与贡献)
- [已知限制](#已知限制)

## 功能

### 1. Todo（`1`）

- lazygit 风格布局：左侧集合栏（顶部固定 **All**，中间自定义集合，底部 **归档**），右侧是 **未开始 / 进行中 / 已完成** 三竖列看板；归档视图为平铺列表
- 集合：`Tab` 在集合栏与看板间切换，`j`/`k` 选择集合，`Enter`/`l` 进入看板；集合栏中 `n` 新建集合、`e` 重命名、`d` 删除（集合内待办会移到 All，不删除待办）
- 看板：`h`/`l` 切换列，`j`/`k` 移动选中，`Space` 前缀 + `h`/`l` 把选中待办移到左 / 右列（焦点跟随），`Space` 前缀 + `j`/`k` 在当前列内上下拖拽排序，也可以用鼠标按住待办拖到任意位置 / 列（跨列时显示插入标记），`n` 新建（自动归属当前集合，All 下为未分类）、`e`/`Enter` 编辑标题、`d` 删除（先确认）
- 搜索过滤：`/` 输入关键词（大小写不敏感、实时匹配标题，看板 / 归档视图均可用），`Enter` 保留过滤，`Esc` 取消编辑并恢复原过滤；正常模式下 `Esc` 清除过滤。过滤时右侧标题栏显示 `⌕ /关键词` 胶囊，集合栏计数仍显示总数
- 标签：标题中直接写 `#标签`（如 `写周报 #工作 #本周`，创建 / 编辑标题时自动识别并归档为标签），或在选中待办后按 `t` 输入标签（逗号或空格分隔）；看板条目下方以青色胶囊显示标签。`T` 打开标签选择器按标签过滤（再次选择取消），`/` 搜索框输入 `#标签` 同样可过滤
- 归档：`a` 归档选中的已完成项，`A` 归档当前集合（All 下为全部）的已完成项，`v` 进入/退出归档视图（也可在集合栏选择归档）；归档中 `Enter`/`u` 恢复、`d` 删除、`C` 清空（先确认）
- 提醒：选中待办按 `r` 选择提醒时间（10 分钟后 / 30 分钟后 / 1 小时后 / 3 小时后 / 明天 09:00 / 自定义 `YYYY-MM-DD HH:MM` 或 `HH:MM` / 清除提醒），待办下方显示 `⏰ 时间`；到点弹出系统通知（macOS 用 `osascript`，Linux 用 `notify-send`）和应用内提示，已完成或已归档的待办不会提醒，同一提醒只触发一次
- 重复提醒：提醒选择器中可把提醒设为 **每天** 或 **每周**（`R` 快速循环 不重复 → 每天 → 每周），到点通知后自动推进到下一次，列表显示 `↻每天` / `↻每周` 标记
- 导出 Markdown：`E` 打开导出弹窗，把所有待办按状态 / 归档分组导出为 `- [ ]` / `- [x]` 清单（含标签、集合、提醒与重复标记），可复制到剪贴板或保存为 `.md` 文件
- 自动归档：完成超过 **7 天** 的待办在启动时和每 60 秒自动移入归档
- 数据保存在 `~/.devbox-tui/todos.json`（兼容旧版数据：旧待办默认未分类，只在 All 显示）

### 2. Docker（`2`）

- 容器：状态列表、实时日志跟随（`l` / `f`，`logs -f` 流式追加，`f` 开关自动跟随）、日志搜索（`/`）、Inspect（`I`）、资源统计（`S`，CPU/内存仪表 + 历史 Sparkline）、启动/停止/暂停/重启/删除、进入 Shell（`e`，交互式 `docker exec -it <id> <shell>`，退出后回到 TUI 并自动刷新）与执行命令（`E`）
- **Compose 项目视图**：`o` 按 `com.docker.compose.project` 分组排序，列表增加 Project 列，顶部显示项目数
- **清理（Prune）**：`X` 对当前子标签执行清理（已停止容器 / 悬空镜像 / 未使用卷 / 未使用网络），带确认弹窗并提示回收空间
- **网络 / 卷列表**：`n` 查看网络（Driver、Scope、Subnet、Gateway、Internal、容器数），`v` 查看卷（Driver、Size、Refs、Created、Mountpoint），`x` 删除
- **从容器拷文件**：`y` 输入容器内路径（如 `/etc/hosts`），文件被拷到当前工作目录（解析容器返回的 tar 流，取第一个普通文件）
- **创建并运行容器表单**：`N` 填写镜像、名称、端口映射（`8080:80`）、环境变量（`K=V,K2=V2`）、命令，回车即创建并启动
- 镜像：`i` 查看镜像列表与详情、`p` 拉取镜像（顶部显示实时拉取进度 `⇣`）、`x` 删除
- 子标签切换：`c` 容器、`i` 镜像、`n` 网络、`v` 卷

### 3. HTTP（`3`）

- **直接读写文件夹**：采用 OpenCollection 1.0 规范的 `.yml` 格式（每个请求一个 `.yml` 文件，根有 `opencollection.yml`，目录有 `folder.yml`，环境在 `environments/*.yml`），**无导入/导出、不与 Bruno 同步**
- **自动发现**：在请求仓库（或其任意子目录）运行 `x` 自动列出全部 HTTP 请求；在包含多个集合的目录（如 `requests/`）运行则聚合列出所有子集合的请求（以集合名作为顶层目录）；其他位置则读取 HTTP 工作目录中的请求，没有则为空
- **工作目录**：默认 `<系统临时目录>/x-http`，可在 `~/.devbox-tui/config.json` 配置 `http_work_dir` 或设置环境变量 `DEVBOX_TUI_HTTP_WORK_DIR`；URL 栏右下角始终显示当前请求所在工作目录
- `:workspace <dir>` 打开其他集合目录（自动向上查找 `opencollection.yml`），`:reload` 从磁盘重新加载
- Collections / History 侧栏（`H` 切换），支持保存（`w`）、新建（`n`）、重命名（`r` / `:rename`）、删除（`x`）
- 侧栏搜索过滤：侧栏焦点按 `/` 输入关键词实时过滤集合 / 请求 / 历史，`Esc` 清除过滤
- Collections 支持目录树：`N` 新建目录（输入 `a/b` 可一次建多层，同时生成 `folder.yml`），`Enter` 折叠/展开目录，`x` 删除目录（连同其中的请求）
- 新建请求或保存时，会归入当前选中的目录；`n` 在任意窗格都可用（Response 窗格除外）
- 请求构建：Params（含 `path` 参数替换）、Headers、Body（None / JSON / Text / XML / SPARQL / Form URL Encoded / Multipart Form / File）、Auth（None / Inherit / Bearer / Basic / API Key）
- Body 标签按 `B` 循环切换类型（`Shift+B` 反向），表单模式下 `a` 新增字段、`Enter` 编辑、`f` 切换普通字段 / 文件字段（文件字段填本地路径，发送时作为文件上传）、`Space` 启用/禁用、`x` 删除
- 环境变量：`E` 打开环境管理，支持 `{{var}}` 替换，多环境切换；请求级 `runtime.variables` 可覆盖环境值
- 发送与取消（`s` / `Esc`），响应 JSON 高亮、状态码/耗时/大小、搜索（`/`）、Headers 查看；`y` 复制响应体到剪贴板
- 保存响应：Response 窗格按 `W`（或 `:saveresponse`）把原始响应体保存到文件
- 响应变量提取：`:extract <json.path> [env_var]` 自动从最新 JSON 响应中提取字段（如 `data.access_token`）写入当前激活环境的 `{{var}}`
- 四窗格导航：`Ctrl+h/j/k/l`

### 4. Git（`4`）

- 四个子视图：Files（`F`）、Branches（`B`）、Log（`L`）、Stashes（`S`），`[` / `]` 循环切换
- 暂存 / 取消暂存（`Space`）、全部暂存（`a`）、重置（`u`）、提交（`c`）、放弃修改（`X`）
- 分支检出（`Enter`）、新建并切换分支（Branches 视图按 `n` 或 `:branch <name>`）、Pull（`p`）/ Push（`P`）
- Diff / Branch Info / Commit Show / Stash Diff 详情面板：**diff 分页**（详情窗格 `n` 下一页、`p` 上一页，标题栏显示 `page x/y`），**语法高亮**（按文件区块区分 `diff --git`、`index`、`---`/`+++`、`@@` hunk、增删行，并对代码做 token 级着色：字符串、数字、注释、关键字、类型名）
- **Stash 管理**：`S` 进入 Stashes 视图并选择某个 stash 查看完整 diff；`s` 暂存当前改动（可填备注），`Enter` 应用（apply），`u` 弹出（pop），`d` 丢弃（drop，先确认 `y`/`n`）
- **冲突解决入口**：存在未合并文件（`UU`/`AA`/`DD` 等）时文件列表以红色 `conflict` 标记，顶部显示 `⚠ N conflicts` 徽标；在冲突文件上按 `Enter` 或按 `C` 打开冲突解决弹窗，可选 **Accept Ours**（`o`/`1`）、**Accept Theirs**（`t`/`2`）、**Mark Resolved**（`m`/`3`，仅 `git add`）、**Abort**（`a`，合并 / rebase 中止）；存在 MERGE_HEAD / rebase 目录时顶部显示 `merging` / `rebasing` 徽标
- `Ctrl+h/j/k/l` 在列表与详情之间切换

### 5. Utils（`5`）

- JSON：格式化 / 压缩、语法错误提示、结果高亮、复制
- Base64：编码 / 解码、URL-safe 变体切换
- Diff：左右文本对比，统一 diff 输出、增删计数
- JWT：解码 Header / Payload，显示过期状态与签发时间
- KillPort：列出本机监听端口与进程，按端口过滤，`x` / `X` / `K` 结束进程（带确认）

### 会话恢复

退出后再次启动会回到上次的状态：

- 停留在哪个标签页（`1`–`5`）
- Todo：当前集合、焦点、选中列与列表选中项
- Docker：选中的容器、当前子标签、是否开启 Compose 分组
- HTTP：侧栏选中的集合请求、当前请求的方法与 URL、侧栏焦点与折叠目录（如可用）
- Git：当前子视图（Files / Branches / Log / Stashes）与焦点
- 命令行历史（在 `:` 模式下按 `↑` / `↓` 回溯）

会话在退出时保存，并按 `session_save_secs` 自动落盘一次（`~/.devbox-tui/session.json`），意外退出也能恢复大部分状态。

### 外观与配置

- 界面不绘制整屏底色（`theme::BG_SURFACE = Color::Reset`），终端自身的背景色 / 透明度会直接透出来；边框、选中行、胶囊标签、状态栏胶囊和弹窗仍保留各自配色。
- 支持深色（TokyoNight 暗色）与浅色两套配色，浅色终端下使用深色前景与高对比度强调色。
- 配置文件：`~/.devbox-tui/config.json`（也可用 `DEVBOX_TUI_CONFIG` 指定路径），缺失或字段不全时使用默认值：

```json
{
  "theme": "dark",
  "tick_ms": 250,
  "auto_archive_days": 7,
  "auto_archive_check_secs": 60,
  "reminder_check_secs": 1,
  "session_save_secs": 5
}
```

- 每项均可用环境变量覆盖：`DEVBOX_TUI_THEME`（`dark` / `light`）、`DEVBOX_TUI_TICK_MS`、`DEVBOX_TUI_AUTO_ARCHIVE_DAYS`、`DEVBOX_TUI_AUTO_ARCHIVE_CHECK_SECS`、`DEVBOX_TUI_REMINDER_CHECK_SECS`、`DEVBOX_TUI_SESSION_SAVE_SECS`。

## 截图

| Docker Compose 分组视图 | Docker 运行容器表单 |
| --- | --- |
| ![Docker Compose](docs/screenshots/docker.png) | ![Docker Run](docs/screenshots/docker-run.png) |

| Docker 网络列表 | Docker 卷列表 |
| --- | --- |
| ![Docker Networks](docs/screenshots/docker-networks.png) | ![Docker Volumes](docs/screenshots/docker-volumes.png) |

| HTTP 客户端 | Git |
| --- | --- |
| ![HTTP](docs/screenshots/http.png) | ![Git](docs/screenshots/git.png) |

| Utils | Todo 集合 | Todo 归档 |
| --- | --- | --- |
| ![Utils](docs/screenshots/utils.png) | ![Todo Collection](docs/screenshots/todo-collection.png) | ![Todo Archive](docs/screenshots/todo-archive.png) |

## 安装

### 环境要求

- macOS 或 Linux
- Rust **1.85+**（使用 edition 2024，`cargo install` / `cargo build` 需要）
- Docker 标签页需要本机可用的 Docker daemon（其余模块不依赖 Docker）

### 方式一：安装脚本（推荐）

```bash
./install.sh                 # 构建 release，安装 ~/.local/bin/devbox-tui 并创建短命令 ~/.local/bin/x
./install.sh /usr/local/bin  # 或指定目录
INSTALL_DIR=/opt/bin ./install.sh
DEVBOX_ALIAS="" ./install.sh # 只装 devbox-tui，不创建 x 短命令
```

脚本会创建软链接 `x -> devbox-tui`，因此装好后直接输入 `x` 即可启动；如果目标目录里已有同名的 `x`（且不是本项目的链接），会先备份为 `x.bak-<时间戳>`。

请确保目标目录在 `PATH` 中，例如在 `~/.zshrc` 里加上：

```bash
export PATH="$HOME/.local/bin:$PATH"
```

### 方式二：cargo install

在仓库目录内直接安装到 Cargo 的 bin 目录（默认 `~/.cargo/bin`）：

```bash
cargo install --path . --locked
```

`cargo install` 只会生成 `devbox-tui`，想用 `x` 启动再补一条软链接：

```bash
ln -sf "$(command -v devbox-tui)" ~/.local/bin/x
```

（若 `~/.cargo/bin` 里有其他名为 `x` 的程序，且 `~/.local/bin` 在 `PATH` 中更靠前，`x` 会优先指向 devbox-tui；删掉该软链接即可恢复。）

换机器时，把仓库拷过去执行上面两条之一即可；如果推到自己的 Git 仓库，也可以：

```bash
cargo install --git <你的仓库地址> --locked
```

### 方式三：手动构建

```bash
cargo build --release
cp target/release/devbox-tui ~/.local/bin/
```

## 使用

启动（支持直接指定初始工作区）：

```bash
devbox-tui              # 恢复上次会话（若已安装为 devbox，也可直接运行 devbox）
devbox-tui docker       # 直接进入 Docker 模块（支持 todo|docker|http|git|utils）
devbox-tui --help       # 查看命令行帮助
```

> 更多文档：[架构说明](docs/architecture.md) · [完整键位与命令手册](docs/keybindings.md) · [HTTP 客户端进阶指南](docs/http-guide.md)

### 全局键位

| 按键 | 作用 |
| --- | --- |
| `1`–`5` | 切换标签页：todo / docker / http / git / utils |
| `Ctrl+P` | 打开 Telescope 全局模糊搜索（跨 Tabs / HTTP 请求 / Docker 容器 / Git 分支 / Utils 工具跳转） |
| `:` | 命令模式（如 `:q`、`:add 标题`、`:pull nginx`、`:send`、`:commit msg`），`↑`/`↓` 回溯历史命令 |
| `?` | 打开 / 关闭帮助浮窗（按当前标签 + 焦点动态显示可用键位） |
| `q` / `Ctrl+C` | 退出（自动保存会话） |
| `Ctrl+h/j/k/l` | 在模块内窗格之间移动焦点 |
| `Esc` | 取消当前输入 / 弹窗 / 过滤（Todo 正常模式下清除标题过滤） |

### 鼠标操作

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
| **Git** Files/Branches/Log/Stashes 标签 / 列表行 / 详情窗格 | 切换子标签、选中并加载 Diff、切换焦点 | 分支：Checkout；文件：冲突菜单 |
| **Utils** 顶部工具标签 / 输入与输出窗格 / 端口列表 | 切换工具、切换焦点、选中端口 | 输入窗格进入编辑；端口列表触发 Kill 确认 |
| 各模块确认 / 输入弹窗 | 点击按钮即确认或取消 | — |

看板中的待办仍支持按住左键拖拽到任意位置 / 列。

### 模块键位速查

**Todo**

| 按键 | 作用 |
| --- | --- |
| `Tab` | 在集合栏与右侧看板 / 归档列表之间切换焦点 |
| 集合栏 `j`/`k`、`g`/`G` | 选择 All / 自定义集合 / 归档 |
| 集合栏 `Enter` / `l` | 进入右侧看板 |
| 集合栏 `n`、`e`、`d` | 新建集合、重命名集合、删除集合（需确认） |
| 看板 `h`/`l`、`j`/`k`、`g`/`G` | 切换列 / 在列内移动选中 |
| 看板 `Space` 然后 `h`/`l` | 把选中待办移到左 / 右列（焦点跟随，`Space`/`Esc` 取消） |
| 看板 `Space` 然后 `j`/`k` | 在当前列内上移 / 下移选中待办（排序），也可用鼠标拖拽到任意位置 / 列 |
| 看板 `/` | 标题搜索过滤（实时匹配，Enter 保留，Esc 取消 / 清除） |
| 看板 `n` | 在当前集合中新建待办（All 下为未分类） |
| 看板 `e` / `Enter` | 编辑标题（可内联 `#标签`） |
| 看板 `t` / `T` | 编辑选中待办标签 / 打开标签选择器按标签过滤 |
| 看板 `r` | 选择提醒时间（预设 / 自定义 / 清除），到点弹出系统通知 |
| 看板 `R` | 循环重复提醒：不重复 → 每天 → 每周 |
| 看板 `E` | 导出 Markdown（按状态 / 归档分组，可复制或写文件） |
| 看板 `a` / `A` | 归档选中已完成项 / 归档当前集合（All 下全部）的已完成项 |
| 看板 `d` / `Delete` | 删除（弹出确认，`y`/`Enter` 确认，`n`/`Esc` 取消） |
| 看板 `v` | 进入归档视图 |
| 归档视图 `Enter`/`u`、`d`、`C` | 恢复、删除、清空归档（需确认） |
| 归档视图 `v` | 返回 All |

**Docker**

| 按键 | 作用 |
| --- | --- |
| `c` / `i` / `n` / `v` | 容器 / 镜像 / 网络 / 卷 |
| `j` / `k`、`g` / `G` | 移动选中 |
| `s` / `R` / `P` | 启动或停止 / 重启 / 暂停或恢复 |
| `x` / `X` | 删除选中项 / Prune 清理当前子标签 |
| `o` | 切换 Compose 分组视图（容器） |
| `y` | 从选中容器拷文件到当前目录 |
| `N` | 创建并运行容器表单 |
| `e` / `E` | 进入容器交互式 Shell / 执行单条命令（`sh -c`） |
| `l` / `I` / `S` | 日志 / Inspect / 资源统计 |
| `f`、`/` | 日志跟随开关（`logs -f` 流式）、日志搜索 |
| `p` | 拉取镜像（镜像子标签，显示进度） |
| `C-h` / `C-l` | 焦点切到列表 / 详情 |

**HTTP**

| 按键 | 作用 |
| --- | --- |
| `Ctrl+h/j/k/l` | 在侧栏 / URL / 请求 / 响应之间移动 |
| `s` | 发送请求（发送中按 `Esc` 取消） |
| `u` / `m` | 编辑 URL / 切换方法 |
| `w` / `n` / `x` | 保存到集合 / 新建请求 / 删除 |
| `N` | 新建目录（Collections 侧栏，支持 `a/b` 嵌套） |
| `Enter` | 在目录上折叠/展开，在请求上打开 |
| `E` | 环境变量管理（`{{var}}` 替换） |
| `y` | 复制响应体到剪贴板 |
| `r` | 重命名当前请求（侧栏选中请求时重命名该请求） |
| `H` | 切换 Collections / History |
| `/` | 侧栏搜索过滤 / 搜索响应 |
| `W` | 把当前响应体保存到文件（也可用 `:saveresponse`） |
| Body 标签 `B` / `Shift+B` | 循环切换 OpenCollection Body 类型（表单下 `a` 新增、`Enter` 编辑、`f` 切换文件字段、`Space` 启用、`x` 删除） |

**Git**

| 按键 | 作用 |
| --- | --- |
| `F` / `B` / `L` / `S` | Files / Branches / Log / Stashes（`[` / `]` 循环切换） |
| `Space`、`a` / `u` | 暂存选中文件、全部暂存 / 取消暂存 |
| `c` | 提交（弹窗输入消息） |
| `s` | 暂存当前改动（Stash push，可填备注） |
| `Enter` | 分支：检出；Stash：应用（apply）；冲突文件：打开冲突解决弹窗 |
| `u` / `d`（Stashes） | 弹出（pop） / 丢弃（drop，需确认） |
| `n` / `p`（详情窗格） | Diff 下一页 / 上一页（多页时） |
| `C` | 打开冲突解决弹窗（有冲突时） |
| `X` | 放弃修改（需确认） |
| `p` / `P`（列表焦点） | Pull / Push |
| `Ctrl+h/j/k/l` | 列表 / 详情切换 |

**Utils**

| 按键 | 作用 |
| --- | --- |
| `[` / `]` | 切换工具（JSON / Base64 / Diff / JWT / KillPort） |
| `i` | 编辑输入（`Esc` 完成并计算） |
| `f` / `m` | JSON 格式化 / 压缩 |
| `e` / `d`、`u` | Base64 编码 / 解码、URL-safe 切换 |
| `y` / `C` | 复制结果 / 清空 |
| `r` | Diff 重新计算 / JWT 解码 / 刷新端口列表 |

### 常用命令

| 命令 | 说明 |
| --- | --- |
| `:q` / `:quit` | 退出 |
| `:1`…`:5` 或 `:todo`…`:utils` | 切换标签页 |
| `:add <标题>`、`:archive` | Todo 新建、归档全部已完成 |
| `:pull [镜像]`、`:exec [命令]`、`:cp [路径]` | Docker 拉取、执行、拷文件 |
| `:networks`、`:volumes`、`:compose`、`:run`、`:prune`、`:r` | Docker 网络、卷、分组、运行表单、清理、刷新 |
| `:env [名称]`、`:workspace <dir>`、`:reload`、`:rename [名称]`、`:extract <路径> [变量]`、`:mkdir <目录>`、`:w`、`:send`、`:fmt` | HTTP 环境、打开集合目录、重载磁盘、重命名、响应变量提取、新建目录、保存、发送、格式化 |
| `:commit <消息>`、`:commit`、`:branch <名称>`、`:pull`、`:push` | Git 提交、新建分支、Pull、Push |
| `:saveresponse` | HTTP 把当前响应体保存到文件 |
| `:fmt`、`:json`、`:port <端口>`、`:killport <端口>` | Utils 格式化、切到 JSON、端口查询 |

## 数据与状态文件

全部位于 `~/.devbox-tui/`，均为普通 JSON，可直接备份或删除：

| 文件 | 内容 |
| --- | --- |
| `todos.json` | Todo 列表、集合、归档与提醒 |
| `http_history.json` | HTTP 请求历史 |
| `http_active_env.json` | HTTP 当前激活环境索引 |
| `session.json` | 会话恢复：当前标签页、各模块选中状态与焦点 |
| `config.json` | 主题色、刷新间隔、自动归档天数、提醒轮询间隔、HTTP 工作目录 `http_work_dir` |

写入采用「临时文件 + rename」的原子写入方式，避免中途退出写坏文件。

## 开发

```bash
cargo test                 # 单元测试（76 个通过，1 个需本机 Docker 的测试默认 ignored）
cargo build                # debug 构建
cargo build --release      # release 构建（opt-level=z + LTO + strip，约 2.5 MB）
cargo run --release
```

目录结构：

```
src/
  main.rs          事件循环（tokio current_thread 单线程运行时）
  app.rs           标签页、全局键位、状态栏、帮助、Toast、会话读写
  config.rs        主题与刷新间隔配置（~/.devbox-tui/config.json）
  session.rs       会话恢复数据结构与持久化
  storage.rs       ~/.devbox-tui 路径与原子写入
  theme.rs         TokyoNight 配色与圆角面板 / 胶囊等公共样式
  tui.rs           终端初始化 / 恢复、panic hook
  modules/
    todo/          集合侧栏 + 三列状态看板 + 归档
    docker/        容器 / 镜像 / 网络 / 卷 / Compose / Prune / 拷文件 / 运行表单
    http/          请求构建、OpenCollection YAML 解析、工作目录、环境、历史
    git/           状态 / 分支 / 日志 / diff
    utils/         JSON / Base64 / Diff / JWT / KillPort
```

## 参与贡献

欢迎提交 Issue、改进文档或发起 Pull Request！开发环境、代码约定、提交规范与 PR 检查清单见 [CONTRIBUTING.md](CONTRIBUTING.md)。

## 已知限制

- Docker 模块需要本机 Docker daemon 可访问；daemon 未启动时页面会显示 Disconnected，按 `r` 重试。
- 从容器拷文件（`y`）只取 tar 流中的第一个普通文件，不递归目录；目标为启动时所在的工作目录。
- 运行容器（`N`）不会自动拉取镜像，镜像不存在时请先用 `p` 拉取。
- Git 的 Pull / Push 依赖本机已配置好的 git 凭据与远端。
