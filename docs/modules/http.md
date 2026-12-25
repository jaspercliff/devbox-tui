# HTTP 客户端（`3`）

`3:http` 直接以 **OpenCollection 1.0** YAML 文件夹作为请求仓库，支持目录树管理、多环境变量替换和响应变量自动提取。更完整的示例与流程见 [HTTP 客户端进阶指南](../http-guide.md)。

## 功能

- **直接读写文件夹**：采用 OpenCollection 1.0 规范的 `.yml` 格式（每个请求一个 `.yml` 文件，根有 `opencollection.yml`，目录有 `folder.yml`，环境在 `environments/*.yml`），**无导入/导出、不与 Bruno 同步**；新建、删除、重命名、环境修改以及 `w` 保存会直接写入磁盘
- **自动发现**：在请求仓库（或其任意子目录）运行 `x` 自动列出全部 HTTP 请求；在包含多个集合的目录（如 `requests/`）运行则聚合列出所有子集合的请求（以集合名作为顶层目录，最多向下扫描两层）；其他位置则读取 HTTP 工作目录中的请求，没有则为空

  ```text
  my-api/
  ├── opencollection.yml
  ├── environments/
  │   └── dev.yml
  └── users/
      ├── folder.yml
      └── list-users.yml
  ```

- **工作目录**：默认 `<系统临时目录>/x-http`，可在 `~/.devbox-tui/config.json` 配置 `http_work_dir` 或设置环境变量 `DEVBOX_TUI_HTTP_WORK_DIR`；URL 栏右下角始终显示当前请求所在工作目录
- `:workspace <dir>` 打开其他集合目录（自动向上查找 `opencollection.yml`，也支持别名 `:ws`），`:reload` 从磁盘重新加载
- Collections / History 侧栏（`H` 切换），支持保存（`w`）、新建（`n`）、重命名（`r` / `:rename`）、删除（`x`，请求或目录均需确认，`Ctrl+Z` 撤销最近一次删除）；历史保留最近 50 条
- 侧栏搜索过滤：侧栏焦点按 `/` 输入关键词实时过滤集合 / 请求 / 历史，`Esc` 清除过滤
- Collections 支持目录树：`N` 新建目录（输入 `a/b` 可一次建多层，同时生成 `folder.yml`），`Enter` 折叠/展开目录，`x` 删除目录（连同其中的请求，可 `Ctrl+Z` 撤销）
- 新建请求或保存时，会归入当前选中的目录；`n` 在任意窗格都可用（Response 窗格除外）
- 请求构建：Params（含 `path` 参数替换）、Headers、Body（None / JSON / Text / XML / SPARQL / Form URL Encoded / Multipart Form / File）、Auth（None / Inherit / Bearer / Basic / API Key，API Key 可选 header 或 query 位置）
- Body 标签按 `B` 循环切换类型（`Shift+B` 反向），表单模式下 `a` 新增字段、`Enter` 编辑、`f` 切换普通字段 / 文件字段（文件字段填本地路径，发送时作为文件上传）、`Space` 启用/禁用、`x` 删除
- 环境变量：`E` 打开环境管理，支持 `{{var}}` 替换，多环境切换；请求级 `runtime.variables` 可覆盖环境值；环境定义读写当前集合的 `environments/*.yml`
- 发送与取消（`s` / `Esc`），响应 JSON 高亮、状态码/耗时/大小、搜索（`/`，`n`/`N` 跳转匹配）、Headers 查看；`y` 复制响应体到剪贴板
- 保存响应：Response 窗格按 `W`（或 `:saveresponse`）把原始响应体保存到文件
- 响应变量提取：`:extract <json.path> [env_var]` 自动从最新 JSON 响应中提取字段（如 `data.access_token`）写入当前激活环境的 `{{var}}`
- 四窗格导航：`Ctrl+h/j/k/l` 或 `Tab` 切换侧栏 / URL / 请求 / 响应，`Ctrl+w` 后再按 `h/j/k/l/w` 也能切换窗格

## 键位

| 按键 | 作用 |
| --- | --- |
| `Ctrl+h/j/k/l`、`Tab` / `Shift+Tab` | 在侧栏 / URL / 请求 / 响应之间移动（`Ctrl+w` 后再按 `h/j/k/l/w` 亦可） |
| `s` | 发送请求（发送中按 `Esc` 取消） |
| `u` / `m` | 编辑 URL / 切换方法 |
| `w` / `n` / `x` | 保存到集合 / 新建请求 / 删除（删除需确认） |
| `N` | 新建目录（Collections 侧栏，支持 `a/b` 嵌套） |
| `Enter` | 在目录上折叠/展开，在请求上打开 |
| `E` | 环境变量管理（`{{var}}` 替换） |
| `y` | 复制响应体到剪贴板 |
| `r` | 重命名当前请求（侧栏选中请求时重命名该请求） |
| `H` / `[` / `]` | 切换 Collections / History |
| `/` | 侧栏搜索过滤 / 搜索响应 |
| `n` / `N`（Response 窗格） | 跳转到下一个 / 上一个响应搜索匹配 |
| `W` | 把当前响应体保存到文件（也可用 `:saveresponse`） |
| `Ctrl+Z` | 撤销最近一次删除的请求或目录 |
| `g`/`G`、`gg`、`Ctrl+d`/`Ctrl+u` | 列表 / 响应滚动到首尾或半页滚动（Response 窗格） |
| Body 标签 `B` / `Shift+B` | 循环切换 OpenCollection Body 类型（表单下 `a` 新增、`Enter` 编辑、`f` 切换文件字段、`Space` 启用、`x` 删除） |
| Body 标签 `F` | 格式化 JSON Body |
| `[` / `]` | 在请求标签（Params / Headers / Body / Auth）或响应标签（Body / Headers）间切换 |

## 常用命令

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
