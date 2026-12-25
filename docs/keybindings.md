# 键位与命令完整手册（Keybindings & Commands）

## 1. 全局快捷键（Normal 模式）

| 按键 | 功能 |
| :--- | :--- |
| `1` – `5` | 切换工作区：`1:todo` / `2:docker` / `3:http` / `4:git` / `5:utils` |
| `Ctrl+P` | 打开 **Telescope 全局模糊搜索**（跨 Tab、HTTP 请求、Docker 容器、Git 分支、Utils 工具） |
| `:` | 进入命令行模式（支持 `↑` / `↓` 历史回溯） |
| `?` | 打开 / 关闭上下文敏感的帮助浮窗 |
| `Ctrl+h/j/k/l` | 在当前模块各窗格之间移动焦点 |
| `Esc` | 退出 `INSERT`/`SEARCH` 模式或关闭浮窗 |
| `q` / `Ctrl+C` | 保存会话并退出 |

## 2. Telescope 浮窗（`Ctrl+P`）

| 按键 | 功能 |
| :--- | :--- |
| 输入字符 | 多关键词空格分词模糊过滤 |
| `↑` / `↓` / `Ctrl+j` / `Ctrl+k` | 上下移动候选 |
| `Enter` | 跳转到选中目标（自动切换 Tab 并定位条目） |
| `Esc` | 关闭浮窗 |

## 3. 全局 `:` 命令

| 命令 | 说明 |
| :--- | :--- |
| `:q` / `:quit` | 退出应用 |
| `:1` … `:5` 或 `:todo` … `:utils` | 切换工作区 |
| `:help` / `:h` | 打开帮助浮窗 |

## 4. 各模块常用命令速查

### Todo (`1`)
- `:add <标题>`：快速添加待办
- `:archive`：归档全部已完成待办

### Docker (`2`)
- `:r` / `:refresh`：刷新全部资源
- `:compose`：切换 Compose 分组视图
- `:networks` / `:volumes`：切换网络 / 卷视图
- `:pull [镜像]`：拉取镜像
- `:exec [命令]`：在选中容器执行交互命令
- `:cp [路径]`：从容器拷贝文件到宿主机
- `:run`：打开创建并运行容器表单
- `:prune`：清理悬空资源

### HTTP (`3`)
- `:send` / `:s`：发送当前请求
- `:w` / `:write`：保存当前请求到 Collections
- `:env [名称\|none]`：打开环境管理弹窗，或直接切换环境
- `:curl <cURL命令>`：直接解析 cURL 并载入编辑器
- `:import <路径\|curl>`：导入 Bruno `.bru`/`.zip`、Postman `.json` 或 cURL
- `:extract <json.path> [变量名]`：从最新 JSON 响应提取字段写入当前环境
- `:export` / `:xh` / `:bruno` / `:postman`：打开对应格式导出弹窗
- `:saveresponse`：将响应体保存到本地文件
- `:mkdir <目录>` / `:fmt`：新建目录 / 格式化 JSON Body

### Git (`4`)
- `:r` / `:refresh`：刷新仓库状态
- `:commit` / `:commit <消息>`：打开提交弹窗或直接提交
- `:branch <名称>`：创建并切换到新分支（Branches 视图也可按 `n`）
- `:pull` / `:push`：拉取 / 推送

### Utils (`5`)
- `:json` / `:fmt` / `:min`：JSON 格式化 / 压缩
- `:enc` / `:dec`：Base64 编码 / 解码
- `:diff`：文本 Diff
- `:jwt`：JWT 解码
- `:port` / `:killport <端口>`：查看监听端口或直接清理指定端口
