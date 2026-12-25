# Utils 常用工具（`5`）

## 功能

- JSON：格式化 / 压缩、语法错误提示、结果高亮、复制
- Base64：编码 / 解码、URL-safe 变体切换
- Diff：左右文本对比，统一 diff 输出、增删计数
- JWT：解码 Header / Payload，显示过期状态与签发时间
- KillPort：列出本机监听端口与进程，按端口过滤，`x` / `X` / `K` 结束进程（带确认）

## 键位

| 按键 | 作用 |
| --- | --- |
| `[` / `]` | 切换工具（JSON / Base64 / Diff / JWT / KillPort） |
| `i` | 编辑输入（`Esc` 完成并计算） |
| `f` / `m` | JSON 格式化 / 压缩 |
| `e` / `d`、`u` | Base64 编码 / 解码、URL-safe 切换 |
| `y` / `C` | 复制结果 / 清空 |
| `r` | Diff 重新计算 / JWT 解码 / 刷新端口列表 |
| `/` | KillPort 按端口过滤 |
| `x` / `X` / `K` | KillPort 结束进程 / 强制结束 / 按端口 Kill（需确认） |

## 常用命令

- `:fmt` / `:json` / `:min`：JSON 格式化 / 切到 JSON / 压缩
- `:enc` / `:dec`：Base64 编码 / 解码
- `:diff`：文本 Diff
- `:jwt`：JWT 解码
- `:port` / `:ports` / `:killport <端口>`：查看监听端口或直接清理指定端口
