# Utils 常用工具（`5`）

`Space` 为 leader 前缀，`[` / `]` 切换工具，`i` 进入编辑，`y` 复制，`dd` 风格操作全部收在 leader 下。

## 功能

- JSON：`=` 格式化、`Space m` 压缩、语法错误提示、结果高亮、复制
- Base64：`Space e` / `Space d` 编码 / 解码、`Space u` 切换 URL-safe 变体
- Diff：左右文本对比，统一 diff 输出、增删计数，`Space r` 重新计算
- JWT：解码 Header / Payload，显示过期状态与签发时间，`Space r` 解码
- KillPort：列出本机监听端口与进程，`/` 按端口过滤，`x` / `Space X` / `Space K` 结束进程（带确认）
- 外部编辑器：JSON / Base64 / JWT / Diff 左右输入按 `Ctrl+E` 交给 `$EDITOR`（默认 `nvim`；在 `xdeck.nvim` 浮窗中运行时回调宿主 Neovim），保存后回写当前窗格并自动重算输出，只读的 Diff 结果窗格会提示不可编辑

## 键位

| 按键 | 作用 |
| --- | --- |
| `[` / `]` | 切换工具（JSON / Base64 / Diff / JWT / KillPort） |
| `i` / `Enter` | 编辑输入（`Esc` 完成并计算） |
| `Ctrl+E` | 在外部编辑器（`$EDITOR` / 宿主 Neovim）中编辑当前输入，保存后回写并重算 |
| `=` | JSON 格式化 |
| `Space m` | JSON 压缩 |
| `Space e` / `Space d`、`Space u` | Base64 编码 / 解码、URL-safe 切换 |
| `Space r` | Diff 重新计算 / JWT 解码 / 刷新端口列表 |
| `Space c` | 清空当前工具输入与输出 |
| `y` | 复制结果；当前工具显示解析报错（JSON / Base64 / JWT）时复制报错信息 |
| `/` | KillPort 按端口过滤（`Esc` 清除过滤） |
| `x` / `Space X` / `Space K` | KillPort 结束选中进程 / 强制结束（-9）/ 按端口 Kill（均需确认） |
| `j` / `k`、`gg` / `G`、`Ctrl+d` / `Ctrl+u` | 滚动或移动列表 / 表格选中 |
| `Tab`、`Ctrl+h/j/k/l`、`Ctrl+w` + `h/j/k/l/w` | 在输入 / 输出 / Diff 输出窗格间切换焦点 |

## 常用命令

- `:fmt` / `:json` / `:min`：JSON 格式化 / 切到 JSON / 压缩
- `:enc` / `:dec`：Base64 编码 / 解码
- `:diff`：文本 Diff
- `:jwt`：JWT 解码
- `:port` / `:ports` / `:killport <端口>`：查看监听端口或直接清理指定端口
