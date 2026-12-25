# HTTP 客户端进阶指南

`3:http` 模块提供类似 Bruno / Postman 的终端工作流，支持目录树管理、多环境替换、cURL 导入导出与响应变量自动提取。

## 1. 多环境与 `{{var}}` 变量替换

按 `E`（或执行 `:env`）打开环境管理弹窗：

- 内置 `dev` / `staging` / `prod` 三个默认环境，可在弹窗中按 `0`–`3` 或 `h`/`l` 切换激活环境，也可直接执行 `:env prod` 或 `:env none`。
- 在 **URL**、**Params**、**Headers**、**Body** 以及 **Auth（Bearer / Basic）** 中均可使用 `{{variable}}` 占位符，发送请求时会自动替换为当前激活环境中的对应值。
- 环境配置保存在 `~/.devbox-tui/http_envs.json`。

## 2. 从响应自动提取变量（`:extract`）

调试「先登录拿 Token、再调业务接口」的链路时，无需手动复制 Token：

1. 发送登录请求，收到 JSON 响应（例如 `{"data":{"access_token":"eyJ..."}}`）。
2. 在命令行输入：
   ```text
   :extract data.access_token token
   ```
   （若省略第二个参数，默认使用路径最后一段作为变量名，如 `:extract token`。）
3. 提取到的值会自动写入当前激活环境的 `{{token}}` 并持久化到 `http_envs.json`，后续请求直接引用 `{{token}}` 即可。

## 3. 导入与导出

### 导入（`I` 或 `:import`）
- **Bruno**：支持单个 `.bru` 文件，以及整个 Bruno Collection `.zip` 压缩包（自动保留多级目录树，并将 `environments/*.bru` 合并进 HTTP 环境变量）。
- **Postman**：支持 Postman Collection v2.0 / v2.1 `.json`（保留嵌套目录与 Auth/Query/Headers/Body）。
- **cURL**：在 `I` 导入弹窗直接粘贴 `curl ...` 命令，或使用命令 `:curl <命令>` / `:import curl <命令>`，自动解析 Method、URL、Query 参数、Headers、Bearer/Basic Auth 与 Body。

### 导出（`y` 或 `:export`）
- 非 Response 窗格按 `y` 打开导出预览弹窗，支持在 `curl`、`xh`、`Bruno (.bru)`、`Postman (v2.1)` 之间切换（`1`–`4` 或 `h`/`l`）。
- 按 `y` / `Enter` 复制到系统剪贴板，按 `w` 直接写入当前目录文件。
- 当焦点位于 **Response 窗格** 时，按 `y` 直接复制格式化后的响应体，按 `W`（或 `:saveresponse`）保存原始响应体到文件。
