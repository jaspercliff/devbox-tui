# HTTP 客户端进阶指南

`3:http` 直接以 **OpenCollection 1.0** YAML 文件夹作为请求仓库，支持目录树管理、多环境变量替换和响应变量自动提取；新建 / 删除 / 重命名、环境修改与 `w` 保存会直接写回磁盘，不提供导入 / 导出，也不与 Bruno / Postman 同步。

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

启动时的自动发现规则：

- 当前目录或任意上级目录包含 `opencollection.yml`：打开该集合；
- 当前目录没有 `opencollection.yml`，但包含多个子集合：聚合列出所有子集合（以集合名作为顶层目录，最多向下扫描两层）；
- 以上都没有：使用 HTTP 工作目录（默认 `<系统临时目录>/x-http`，可在 `config.json` 的 `http_work_dir` 或环境变量 `DEVBOX_TUI_HTTP_WORK_DIR` 中配置）。

相关命令：

- `:workspace <dir>`（或 `:ws <dir>`）：打开其他集合目录，会自动向上查找 `opencollection.yml`；
- `:reload`：从磁盘重新加载当前工作区；
- `:rename [名称]`：重命名当前请求。

## 2. 多环境与 `{{var}}` 变量替换

按 `E`（或执行 `:env`）打开环境管理弹窗：

- 环境定义直接读写当前集合的 `environments/*.yml`；按 `E` 可在弹窗中切换 / 编辑环境，也可以直接执行 `:env <名称>` 或 `:env none`。
- 当前激活环境索引保存在 `~/.devbox-tui/http_active_env.json`。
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
- **Body 标签**：按 `B` / `Shift+B` 循环切换 Body 类型；表单模式下 `a` 新增字段、`Enter` 编辑、`f` 切换普通字段 / 文件字段、`Space` 启用/禁用、`x` 删除；`F` 格式化 JSON Body。
- **发送与响应**：`s` 发送请求，发送中按 `Esc` 取消；响应区支持 JSON 高亮、状态码 / 耗时 / 大小展示、`/` 搜索（`n`/`N` 跳转匹配）以及 Body / Headers 切换。
- **复制与保存**：`y` 复制响应体到剪贴板；Response 窗格按 `W`（或 `:saveresponse`）把原始响应体保存到文件。
- **历史与撤销**：History 侧栏保留最近 50 条请求，`H` 切换 Collections / History；删除请求或目录需确认，`Ctrl+Z` 可撤销最近一次删除。
- **集合目录树**：`N` 新建目录（支持 `a/b` 多级路径），`Enter` 折叠 / 展开，`n` 新建请求，`w` 保存到集合，`r` 重命名，`x` 删除。
