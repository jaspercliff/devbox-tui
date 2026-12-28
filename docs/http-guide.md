# HTTP 客户端进阶指南

`3:http` 直接以 **OpenCollection 1.0** YAML 文件夹作为请求仓库，支持目录树管理、多环境变量替换和响应变量自动提取；新建 / 删除 / 重命名、环境修改与 `w` 保存会直接写回磁盘，不提供导入 / 导出，也不与 Bruno / Postman 同步（请求面板右侧提供只显示请求文档内容的 `doc` 面板）。

## 1. 工作区结构

一个 OpenCollection 集合目录类似：

```text
my-api/
├── opencollection.yml      # 集合根标记与元数据
├── environments/
│   └── dev.yml             # 环境变量
└── users/
    ├── folder.yml          # 目录元数据
    └── list-users.yml      # 单个请求
```

启动时的工作目录选择：

- **优先**使用配置的 HTTP 工作目录（`config.json` 的 `http_work_dir` 或环境变量 `XDECK_HTTP_WORK_DIR`，支持 `~`）：一旦配置，无论从哪个目录启动 `x` 都会打开它，不必再 `cd` 到集合目录。配置指向包含多个子集合的父目录时同样会聚合，指向集合内部子目录时会自动向上找到集合根；目录里还没有集合也没关系，首次保存请求时会自动生成 `opencollection.yml`。
- 未配置时才按当前目录自动发现：
  - 当前目录或任意上级目录包含 `opencollection.yml`：打开该集合；
  - 当前目录没有 `opencollection.yml`，但包含多个子集合：聚合列出所有子集合（以集合名作为顶层目录，最多向下扫描两层）；
  - 以上都没有：使用默认 HTTP 工作目录 `<系统临时目录>/x-http`；只有此时（真正回退到临时目录）且「常用工作区」列表非空，才会弹出选择列表（`Enter` 打开、`↑↓` / `Ctrl-j` / `Ctrl-k` 移动、输入关键字模糊过滤、`Esc` 关闭并保留临时工作区）。显式配置 `http_work_dir` 时，即使该目录为空也不会被弹窗打断。

常用 / 最近工作区来自 `config.json` 的 `http_workspaces`（或 `XDECK_HTTP_WORKSPACES`，逗号分隔，支持 `~`，最多 20 项）与自动记录的 `~/.xdeck/http_recent_workspaces.json`（近期使用优先；7 天内按使用次数加权）；上次会话的工作区置顶并标记 `[last]`，当前已打开的工作区标记 `[current]`，配置目录标记 `[config]`，其余显示使用次数；弹窗显示条目数、当前可见范围与滚动指示，过滤采用与 `gl` 相同的模糊匹配（可匹配名称、显示路径与完整路径）。每打开一个真实集合（或聚合父目录）都会自动记录，`:workspaces` 可随时唤起列表。

相关命令：

- `:workspace <dir>`（或 `:ws <dir>`）：打开其他集合目录，会自动向上查找 `opencollection.yml`；
- `:workspaces`（或 `:workspace` / `:ws` 无参数）：打开常用 / 最近工作区选择列表；
- `:reload`：从磁盘重新加载当前工作区；
- `:api sync [选项]`：在 x 内从 springdoc `/v3/api-docs` 生成 OpenCollection 请求集合并自动重新加载（见 [5. 后端源码绑定与跳转](#5-后端源码绑定与跳转gd--gl)）；
- `:rename [名称]`：重命名当前请求。

## 2. 多环境与 `{{var}}` 变量替换

按 `Space e`（或执行 `:env`）打开环境管理弹窗：

- 环境定义直接读写当前集合的 `environments/*.yml`；按 `Space e` 可在弹窗中切换 / 编辑环境（`h`/`l` 切换环境、`o` 新建、`r` 重命名、`dd` 删除、`i`/`Enter` 编辑变量），也可以直接执行 `:env <名称>` 或 `:env none`。
- 当前激活环境按工作区根目录保存在 `~/.xdeck/http_active_env.json`（记录环境名称而非全局索引，切换集合不会串到同名索引对应的其他环境；旧版索引格式会自动迁移）。
- 在 **URL**、**Params**、**Headers**、**Body** 以及 **Auth（Bearer / Basic / API Key）** 中均可使用 `{{variable}}` 占位符，发送请求时会自动替换为当前激活环境中的对应值。
- 请求文件里的 `runtime.variables` 可以覆盖环境中的同名变量。

## 3. 从响应自动提取变量（`:extract`）

调试「先登录拿 Token、再调业务接口」的链路时，无需手动复制 Token：

1. 发送登录请求，收到 JSON 响应（例如 `{"data":{"access_token":"eyJ..."}}`）。
2. 在命令行输入：

   ```text
   :extract data.access_token token
   ```

   （若省略第二个参数，默认使用路径最后一段作为变量名，如 `:extract data.access_token`。）
3. 提取到的值会自动写入当前激活环境的 `{{token}}`，并持久化到当前集合的 `environments/*.yml`，后续请求直接引用 `{{token}}` 即可。

## 4. 请求构建与响应

- **请求构建**：Params（含 `path` 参数替换）、Headers、Body（None / JSON / Text / XML / SPARQL / Form URL Encoded / Multipart Form / File）、Auth（None / Inherit / Bearer / Basic / API Key）。
- **认证继承**：`auth: inherit` 会沿当前请求所在目录向上查找 `folder.yml` 与 `opencollection.yml` 的 `request.auth`（支持 bearer / basic / apikey / none，请求自身显式认证优先）；未找到任何上级配置时不附带认证。
- **File Body**：`body.type: file` 时 `body.data` 填写本地文件路径（支持 `~`），发送时读取文件原始字节作为请求体；未显式设置 `Content-Type` 时默认 `application/octet-stream`，文件不存在会明确报错。
- **`doc` 文档面板**：请求面板右侧只渲染当前请求的文档内容（Markdown 原文，如 `123` / `345`），不显示 meta / method / params / headers / body 等结构；在请求窗格按 `Space R`（或双击面板）可在终端里直接编辑文档，`Esc` 应用并立即渲染，`Space w` 保存时写入 YAML 顶层 `docs` 字段。工作区文件仍保持 `.yml` 格式。
- **Body 标签**：按 `Space b` / `Space B` 循环切换 Body 类型；表单模式下 `a` 新增字段、`i`/`Enter` 编辑、`f` 切换普通字段 / 文件字段、`t` 启用/禁用、`x` 删除；`=` 格式化 JSON Body。
- **发送与响应**：`Space s` 发送请求，发送中按 `Esc` 取消；响应区支持 JSON 高亮、状态码 / 耗时 / 大小展示、`/` 搜索（`n`/`N` 跳转匹配）以及 Body / Headers 切换（`[` / `]`）。
- **复制与保存**：`y` 复制响应体到剪贴板；Response 窗格按 `Space w`（或 `:saveresponse`）把原始响应体保存到文件。
- **历史与撤销**：History 侧栏按工作区隔离保留最近 50 条请求（聚合工作区显示来源集合），侧栏按 `[` / `]` 切换 Collections / History；删除请求或目录需确认，`u` 可撤销最近一次删除。
- **集合目录树**：`Space A`（或侧栏 `A`）新建目录（支持 `a/b` 多级路径），`Enter` 折叠 / 展开，`Space a`（或侧栏 `a`）新建请求，`Space w` 保存到集合，`r` 重命名，`dd` / `x` 删除。

## 5. 后端源码绑定与跳转（`gd` / `gl`）

请求的 `docs` 末尾用隐藏 HTML 注释保存源码位置：

```yaml
docs: |-
  <!-- x-code {"file":"spring-boot-third/mybatis-spring-boot-starter/src/main/java/com/jasper/controller/SysUserController.java","line":31,"symbol":"getById"} -->
```

- 兼容性：该标记是标准 `docs` 里的 HTML 注释，不新增请求级字段，符合 OpenCollection 1.0；Bruno 打开集合可正常查看与发送请求，渲染文档时会忽略该注释。
- 源码链接小框：`doc` 面板上方单独渲染一个 `code` 小框，显示 `⚡ SysUserController.java:31 · getById`（手工绑定带 `manual` 标记）与 `gd:jump` / `gl:relink` 提示；文档内容在下方 `doc` 面板中，隐藏原始注释；窄屏时目标路径自动换行。按 `Space R` 编辑文档时会保留标记，`Esc` 应用文档内容后自动重新附加。
- 自动生成：Spring Boot 应用只需引入 springdoc 并通过 `OperationCustomizer` 注入 `x-java-handler`（`FQCN#method`）；请求集合由 x 的 Rust 生成器生成（Java 仓库不再需要生成器模块）：
  ```bash
  # 在代码仓库根目录（含 settings.gradle.kts / .git）执行，自动输出到 <repo>/requests
  x api sync --url http://localhost:8080/v3/api-docs

  # 也支持本地 JSON、指定输出目录/仓库根/环境、dry-run
  x api sync -f ./api-docs.json -o ./requests -r /path/to/java-lab

  # 在 x 的 TUI 内直接执行（任意 Tab 均可，异步生成后自动重新加载 HTTP 工作区）
  :api sync --url http://localhost:8080/v3/api-docs
  :api sync -f ./api-docs.json --dry-run
  ```
  生成器按 `x-java-handler` 定位 `FQCN#method` 对应源码文件与方法声明行，写入 `file/line/symbol`，目录镜像代码模块路径（`requests/<模块目录>/<tag>/<operationId>.yml`）；重跑时保留带 `"manual":true` 的手工绑定，产出可直接用 Bruno 4+ 打开的 OpenCollection 1.0 集合。
- 代码仓库根：`config.json` 的 `code_repo` 或环境变量 `XDECK_CODE_REPO`（支持 `~`）；未配置时从当前 HTTP 工作区向上查找 `settings.gradle.kts` / `settings.gradle` / `.git`（例如 `java-lab/requests` 会自动识别到 `java-lab`）。
- `gd`：跳转到当前请求绑定的后端源码；独立运行时挂起 TUI 并运行 `$EDITOR`（默认 `nvim`，按 `+行号` 定位，缺少行号时按 `+/符号` 搜索），退出编辑器后恢复 TUI；在 `xdeck.nvim` 浮窗中运行时通过 `XDECK_NVIM_SOCKET` 走 `nvim --server --remote-expr` 回调宿主 Neovim 打开并定位，不挂起/不嵌套启动 nvim。
- 外部编辑器编辑 / 查看：`Space E` 编辑 Body、`Space D` 编辑 doc、`Space Y` 打开当前请求 `.yml`、`Space V` 查看响应体，均复用 `$EDITOR`（默认 `nvim`）与 `xdeck.nvim` 宿主 Neovim 通道；Body / doc 通过临时文件在保存后回写 TUI，`.yml` 直接编辑真实请求文件并在保存后重新解析，响应体仅写入临时文件供查看（修改不会影响 TUI）。
- `gl`：打开 fzf-lua 风格的模糊源码选择器：顶部输入关键词实时过滤类 / 方法（空格分词，多 token 子序列匹配），左侧候选、右侧源码预览（高亮目标行）；`↑` / `↓` / `Ctrl-j` / `Ctrl-k`（或 `Ctrl-p` / `Ctrl-n`）移动，`PgUp` / `PgDn` 滚动预览，`Ctrl-u` 清空查询，`Enter` 绑定为当前请求的 `manual:true` 源码位置并立即写回已保存请求的 `.yml`，`Esc` 取消。
