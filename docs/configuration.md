# 配置与数据文件

## 外观与主题

- 界面不绘制整屏底色（`theme::BG_SURFACE = Color::Reset`），终端自身的背景色 / 透明度会直接透出来；边框、选中行、胶囊标签、状态栏胶囊和弹窗仍保留各自配色。
- 支持深色（TokyoNight 暗色）与浅色两套配色，浅色终端下使用深色前景与高对比度强调色。

## 配置文件

配置文件：`~/.devbox-tui/config.json`（也可用环境变量 `DEVBOX_TUI_CONFIG` 指定路径），缺失或字段不全时使用默认值：

```json
{
  "theme": "dark",
  "tick_ms": 250,
  "auto_archive_days": 7,
  "auto_archive_check_secs": 60,
  "reminder_check_secs": 1,
  "session_save_secs": 5,
  "http_work_dir": null,
  "check_updates": true,
  "update_check_interval_hours": 24
}
```

每项均可用环境变量覆盖：

| 配置项 | 环境变量 | 默认值 | 说明 |
| --- | --- | --- | --- |
| `theme` | `DEVBOX_TUI_THEME` | `dark` | 配色：`dark` / `light` |
| `tick_ms` | `DEVBOX_TUI_TICK_MS` | `250` | 主事件循环刷新间隔（毫秒，限制 50–60000） |
| `auto_archive_days` | `DEVBOX_TUI_AUTO_ARCHIVE_DAYS` | `7` | 完成超过多少天自动归档（0–3650） |
| `auto_archive_check_secs` | `DEVBOX_TUI_AUTO_ARCHIVE_CHECK_SECS` | `60` | 自动归档检查间隔（秒） |
| `reminder_check_secs` | `DEVBOX_TUI_REMINDER_CHECK_SECS` | `1` | Todo 提醒轮询间隔（秒） |
| `session_save_secs` | `DEVBOX_TUI_SESSION_SAVE_SECS` | `5` | 会话自动保存间隔（秒） |
| `http_work_dir` | `DEVBOX_TUI_HTTP_WORK_DIR` | `null`（系统临时目录下 `x-http`） | HTTP 未发现集合时使用的请求工作目录，支持 `~` 前缀 |
| `check_updates` | `DEVBOX_TUI_CHECK_UPDATES` | `true` | 启动时后台检查 GitHub 新版本；设为 `0` / `false` 关闭 |
| `update_check_interval_hours` | `DEVBOX_TUI_UPDATE_CHECK_INTERVAL_HOURS` | `24` | 更新检查缓存有效期（小时，限制 1–8760） |

## 数据与状态文件

状态文件位于 `~/.devbox-tui/`，均为普通 JSON，可直接备份或删除：

| 文件 | 内容 |
| --- | --- |
| `todos.json` | Todo 列表、集合、归档与提醒 |
| `http_history.json` | HTTP 请求历史（最近 50 条） |
| `http_active_env.json` | HTTP 当前激活环境索引 |
| `session.json` | 会话恢复：当前标签页、各模块选中状态与焦点 |
| `update_check.json` | 最近一次更新检查时间与最新版本 tag 缓存 |
| `config.json` | 主题色、刷新间隔、自动归档天数、提醒轮询间隔、会话保存间隔、HTTP 工作目录 `http_work_dir`、更新检查配置 |

HTTP 请求本身和环境变量直接保存在 OpenCollection 工作区目录中（`opencollection.yml`、`folder.yml`、`environments/*.yml` 与请求 `.yml` 文件），不会写入 `~/.devbox-tui/`。

写入采用「临时文件 + rename」的原子写入方式，避免中途退出写坏文件。
