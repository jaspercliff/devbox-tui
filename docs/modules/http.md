# HTTP 客户端（`3`）

`3:http` 直接以 **OpenCollection 1.0** YAML 文件夹作为请求仓库，支持目录树管理、多环境变量替换、响应变量自动提取、`doc` 文档面板与后端源码绑定跳转（`gd` / `gl`）。更完整的示例与流程见 [HTTP 客户端进阶指南](../http-guide.md)。

键位遵循 Neovim 风格：`Space` 为 leader，`[` / `]` 切换标签，`dd` / `x` 删除，`gg` / `G` 首尾。

## 功能

- **直接读写文件夹**：采用 OpenCollection 1.0 规范的 `.yml` 格式（每个请求一个 `.yml` 文件，根有 `opencollection.yml`，目录有 `folder.yml`，环境在 `environments/*.yml`），**无导入/导出、不与 Bruno 同步**；新建、删除、重命名、环境修改以及 `Space w` 保存会直接写入磁盘（新建请求仍为 `.yml`）
- **doc 文档面板**：请求面板右侧的 `doc` 面板只显示当前请求的文档内容（Markdown 原文，例如 `123` / `345`），不渲染 meta / method / params / headers / body 等请求 DSL 结构；有文档即显示，无文档时显示 `No docs`
- **源码链接小框**：当请求绑定了后端源码时，`doc` 面板上方单独显示一个 `code` 小框（`⚡ SysUserController.java:36 · list`），不占用文档内容区域
- **后端源码绑定**：`docs` 末尾可用隐藏 HTML 注释 `<!-- x-code {"file":"...","line":36,"symbol":"list","manual":true} -->` 记录源码位置（不新增 OpenCollection 字段，Bruno 可正常打开与发送）；`doc` 面板上方独立 `code` 小框渲染为 `⚡ SysUserController.java:36 · list` 而不是原始标记；`gd` 用 `$EDITOR`（默认 `nvim`）跳转到对应源码行（在 `xdeck.nvim` 浮窗中运行时通过 `XDECK_NVIM_SOCKET` 回调宿主 Neovim 打开，不嵌套启动），`gl` 打开 fzf-lua 风格模糊源码选择器（类/方法过滤 + 右侧源码预览，`Enter` 绑定并写回 `.yml`）；代码仓库根用 `code_repo` / `XDECK_CODE_REPO` 指定，未配置时向上查找 Gradle / `.git`
- **OpenAPI 自动生成**：CLI 用 `x api sync`，在 TUI 内直接用 `:api sync [选项]`（读取 springdoc `/v3/api-docs` 或 `-f` 本地 JSON）按代码模块路径生成 OpenCollection 1.0 请求集合，目录镜像代码仓库，自动绑定 `x-java-handler` 对应源码并保留 `manual:true` 手工绑定；TUI 内执行为异步任务，期间显示进度并阻止重复触发，生成完成后自动重新加载输出集合；详见 [HTTP 客户端进阶指南](../http-guide.md#5-后端源码绑定与跳转gd--gl)
- **请求文档持久化**：文档保存在 OpenCollection YAML 的顶层 `docs: |-`（Markdown 原文），重新打开后自动还原；`Space w` 保存时写回磁盘
- **终端内编辑文档**：在请求窗格按 `Space R` 或双击 `doc` 面板即可在终端里直接编辑文档文本，`Esc` 应用并立即渲染到 `doc` 面板（编辑中标题显示 `doc · Editing`）
- **Neovim 中编辑 / 查看**：`Space E` 在 `$EDITOR`（默认 `nvim`，`xdeck.nvim` 浮窗内通过 `XDECK_NVIM_SOCKET` 回调宿主 Neovim）中编辑当前请求 Body，`Space D` 编辑当前请求 doc（保留隐藏 `x-code` 源码标记），保存后自动同步回 TUI；`Space Y` 打开当前请求的 `.yml` 原文件（未保存的请求会先写入工作区），保存后重新解析并更新侧栏与当前请求；`Space V` 将最新响应体写入临时文件在编辑器中查看（修改不写回）。独立运行时挂起 TUI 启动编辑器，退出后恢复；宿主 Neovim 中保存即生效
- **工作区选择**：配置了 `http_work_dir` 时始终打开该目录（即使目录为空也不会弹窗）；否则在请求仓库（或其任意子目录）运行 `x` 自动列出全部 HTTP 请求，在包含多个集合的目录（如 `requests/`）运行则聚合列出所有子集合的请求（以集合名作为顶层目录，最多向下扫描两层），只有回退到默认临时 HTTP 工作目录时，若存在配置的常用工作区或最近打开过的工作区，才会自动弹出「常用工作区」列表供选择（上次会话工作区置顶标记 `[last]`、当前工作区 `[current]`、配置目录 `[config]`，`Enter` 打开、`↑↓`/`Ctrl-j`/`Ctrl-k` 移动、模糊过滤、显示条目数与滚动位置、`Esc` 关闭并继续使用临时工作区），也可随时用 `:workspaces` 或 `:workspace`（无参数）打开

  ```text
  my-api/
  ├── opencollection.yml
  ├── environments/
  │   └── dev.yml
  └── users/
      ├── folder.yml
      └── list-users.yml
  ```

- **工作目录**：在 `~/.xdeck/config.json` 配置 `http_work_dir` 或设置环境变量 `XDECK_HTTP_WORK_DIR`（支持 `~`）后，启动时固定打开该目录，无需 `cd` 到集合目录；未配置时自动发现启动目录或其上级目录的 OpenCollection，均不命中则使用默认 `<系统临时目录>/x-http`；URL 栏右下角始终显示当前请求所在工作目录；会话按 `http_workspace` 隔离，切换集合目录后不会恢复上一个工作区的请求编辑状态
- `:workspace <dir>` 打开其他集合目录（自动向上查找 `opencollection.yml`，也支持别名 `:ws`）；`:workspace` 无参数或 `:workspaces` / `:ws` 无参数打开常用工作区列表；`:reload` 从磁盘重新加载
- Collections / History 侧栏（`[` / `]` 切换），支持保存（`Space w`）、新建请求（`Space a` 或侧栏 `a`）、新建目录（`Space A` 或侧栏 `A`）、重命名（`r` / `:rename`）、删除（`dd` / `x`，请求或目录均需确认，`u` 撤销最近一次删除）；历史按工作区隔离、各保留最近 50 条（聚合工作区标注来源集合）
- 侧栏搜索过滤：侧栏焦点按 `/` 输入关键词实时过滤集合 / 请求 / 历史，`Esc` 清除过滤
- Collections 支持目录树：`Enter` 折叠/展开目录，删除目录会连同其中的请求（可 `u` 撤销）
- 新建请求或保存时，会归入当前选中的目录；`Space a` 在任意窗格都可用（Response 窗格除外）
- 请求构建：Params（含 `path` 参数替换）、Headers、Body（None / JSON / Text / XML / SPARQL / Form URL Encoded / Multipart Form / File，File 类型从本地路径读取原始字节发送，默认 `application/octet-stream`）、Auth（None / Inherit / Bearer / Basic / API Key，API Key 可选 header 或 query 位置；`Inherit` 沿 `folder.yml` / `opencollection.yml` 的 `request.auth` 向上继承）
- Body 标签按 `Space b` / `Space B` 循环切换类型（反向），表单模式下 `a` 新增字段、`i`/`Enter` 编辑、`f` 切换普通字段 / 文件字段（文件字段填本地路径，发送时作为文件上传）、`t` 启用/禁用、`x` 删除；Body 标签按 `=` 格式化 JSON，`i`/`Enter` 进入 Raw 编辑
- 环境变量：`Space e` 打开环境管理（`h`/`l` 切换当前环境、`o` 新建环境、`r` 重命名环境、`dd` 删除环境、`j`/`k` 选择变量、`a` 新增变量、`i`/`Enter` 编辑变量、`Space` 启用/禁用变量、`x` 删除变量），支持 `{{var}}` 替换，多环境切换；请求级 `runtime.variables` 可覆盖环境值；环境定义读写当前集合的 `environments/*.yml`；激活环境按工作区保存环境名称，切换集合互不干扰
- 发送与取消（`Space s` / `Esc`），响应 JSON 高亮、状态码/耗时/大小、搜索（`/`，`n`/`N` 跳转匹配）、Headers 查看；`y` 复制响应体到剪贴板（请求失败时复制错误信息）
- **cURL 复制 / 导入**：`Space c`（或 `:curl`）将当前请求按激活环境替换变量后生成可执行的 `curl` 命令复制到剪贴板（方法、URL/查询参数、请求头、Bearer/Basic/API Key 认证以及 JSON / 文本 / 表单 / multipart / 文件 Body 都会包含）；`Space C`（或 `:curl -i`）打开输入框粘贴 `curl` 命令并导入为当前请求（支持 `-X`、`-H`、`-d`/`--data-raw`/`--data-urlencode`/`--data-binary`、`-F`、`-u`、`-b`、`-A`、`-G`、多行 `\` 续行与引号），也可直接 `:curl <命令>` 导入
- **AI 响应分析**：`Space i`（或 `:ai`）把当前请求与最新响应（状态、耗时、响应头、Body；请求失败时分析错误）交给配置的 AI 命令（默认 `opencode run`），结果以流式输出显示在可滚动查看器中（`j`/`k`、`gg`/`G` 滚动，`y` 复制，`Esc`/`q` 关闭）
- 保存响应：Response 窗格按 `Space w`（或 `:saveresponse`）把原始响应体保存到文件
- 响应变量提取：`:extract <json.path> [env_var]` 自动从最新 JSON 响应中提取字段（如 `data.access_token`）写入当前激活环境的 `{{var}}`
- 四窗格导航：`Ctrl+h/j/k/l`、`Ctrl+w` 前缀或 `Tab` / `Shift+Tab` 切换侧栏 / URL / 请求 / 响应

## 键位

### 通用

| 按键 | 作用 |
| --- | --- |
| `Ctrl+h/j/k/l`、`Tab` / `Shift+Tab`、`Ctrl+w` + `h/j/k/l/w` | 在侧栏 / URL / 请求 / 响应之间移动 |
| `Space` | leader 前缀（下表 `Space x` 表示按 `Space` 后再按 `x`） |
| `Space s` | 发送请求（发送中按 `Esc` 取消） |
| `Space w` | 保存到集合；在 Response 窗格为把当前响应体保存到文件 |
| `Space e` | 环境变量管理（`{{var}}` 替换） |
| `Space m` | 切换请求方法 |
| `Space u` | 编辑 URL |
| `Space a` / `Space A` | 新建请求 / 新建目录（支持 `a/b` 嵌套） |
| `Space b` / `Space B` | 循环切换 Body 类型（正向 / 反向） |
| `Space R` | 在请求窗格编辑当前请求的文档（右侧 `doc` 面板），`Esc` 应用并渲染 |
| `Space E` | 在 Neovim / `$EDITOR` 中编辑当前请求 Body，保存后同步回 TUI |
| `Space D` | 在 Neovim / `$EDITOR` 中编辑当前请求 doc（保留 `x-code` 标记） |
| `Space Y` | 在 Neovim / `$EDITOR` 中打开当前请求的 `.yml`（未保存请求先落盘，保存后重新解析） |
| `Space V` | 在 Neovim / `$EDITOR` 中查看最新响应体（临时文件，不写回） |
| `Space c` / `Space C` | 复制当前请求为 `curl` 命令 / 打开输入框导入 `curl` 命令 |
| `Space i` | AI 分析最新响应或请求错误（流式查看器） |
| `gd` | 跳转到当前请求绑定的后端源码（`$EDITOR`，默认 `nvim +行号`；Neovim 嵌入模式下经 RPC 打开） |
| `gl` | 打开 fzf-lua 风格源码选择器：模糊过滤类 / 方法并预览源码，`Enter` 绑定（`manual:true`）并保存，`Esc` 取消 |
| `y` | 复制响应体到剪贴板；请求失败（显示 `Error:`）时复制报错信息 |
| `r` | 重命名当前请求（侧栏选中请求时重命名该请求） |
| `Esc` | 清除侧栏过滤 / 收起响应搜索 / 关闭弹窗 |

### 侧栏（Collections / History）

| 按键 | 作用 |
| --- | --- |
| `[` / `]` | 切换 Collections / History |
| `j` / `k`、`gg` / `G` | 上下移动 / 跳到首尾 |
| `Enter` | 在目录上折叠/展开，在请求 / 历史上打开 |
| `a` / `A` | 新建请求 / 新建目录 |
| `dd` / `x` / `Delete` | 删除选中请求 / 目录（需确认）；History 中移除该条历史 |
| `u` | 撤销最近一次删除的请求或目录 |
| `/` | 侧栏搜索过滤（实时匹配，`Esc` 清除） |

### URL 栏

| 按键 | 作用 |
| --- | --- |
| `h` / `l`（或 `←` / `→`） | 切换请求方法 |
| `i` / `Enter` | 编辑 URL |

### 请求窗格

| 按键 | 作用 |
| --- | --- |
| `[` / `]`（或 `←` / `→`） | 在请求标签（Params / Headers / Body / Auth）间切换 |
| `j` / `k` | 在当前标签的列表 / 表单字段间移动 |
| `a` | 新增一行 / 一个表单字段（Auth 标签为循环切换认证类型） |
| `i` / `Enter` | 编辑选中项 |
| `t` | 启用 / 禁用选中项（Params / Headers / 表单字段） |
| `f` / `F` | 切换普通字段 / 文件字段（表单模式） |
| `x` / `Delete` | 删除选中项（列表 / 表单字段） |
| `=` | 格式化 JSON Body |
| `Space b` / `Space B` | 循环切换 Body 类型 |

### Response 窗格

| 按键 | 作用 |
| --- | --- |
| `[` / `]`（或 `←` / `→`） | 在 Body / Headers 标签间切换 |
| `/` | 搜索响应内容（输入关键词实时搜索） |
| `n` / `N` | 跳转到下一个 / 上一个搜索匹配 |
| `j` / `k`、`gg` / `G`、`Ctrl+d` / `Ctrl+u` | 滚动 / 跳到首尾 / 半页滚动 |

## 常用命令

- `:send` / `:s`：发送当前请求
- `:curl`：复制当前请求为 `curl` 命令；`:curl -i` 打开导入输入框；`:curl <命令>` 直接导入
- `:ai`：AI 分析最新响应或请求错误（流式查看器）
- `:w` / `:write`：保存当前请求到工作区
- `:env [名称|none]`：打开环境管理弹窗，或直接切换环境
- `:extract <json.path> [变量名]`：从最新 JSON 响应提取字段写入当前环境
- `:workspace <目录>` / `:ws <目录>`：打开其他 OpenCollection 集合目录
- `:workspaces` / `:workspace`（无参） / `:ws`（无参）：打开常用 / 最近工作区选择列表
- `:reload`：从磁盘重新加载当前工作区
- `:rename [名称]`：重命名当前请求
- `:mkdir <目录>` / `:folder <目录>`：新建目录（支持 `a/b` 嵌套）
- `:fmt` / `:format`：格式化 JSON Body
- `:saveresponse` / `:saveresp`：将响应体保存到本地文件
- `:api sync [选项]`：在 x 内读取 springdoc `/v3/api-docs`（或 `-f` 本地 JSON）生成 OpenCollection 请求集合并自动重新加载（选项同 `x api sync`：`-u`、`-f`、`-o`、`-r`、`-b`、`-m`、`--env`、`--name`、`--dry-run`；省略 `--repo` 时从当前 HTTP 工作区向上查找代码仓库根），异步执行、期间阻止重复触发
