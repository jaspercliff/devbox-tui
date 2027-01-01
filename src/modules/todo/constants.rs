//! Centralized string constants for the Todo × Git integration (no magic values).

// ── Repository collections ────────────────────────────────────────────────
/// Prefix that keeps repository entries distinct from user collections in
/// session snapshots (which store `SidebarEntry::key()`).
pub const REPO_ENTRY_KEY_PREFIX: &str = "repo:";
pub const REPO_SUB_ENTRY_KEY_PREFIX: &str = "repo-sub:";
pub const SIDEBAR_ALL_KEY: &str = "All";
pub const SIDEBAR_ARCHIVE_KEY: &str = "Archive";
pub const SIDEBAR_ARCHIVE_LABEL: &str = "归档";
pub const SIDEBAR_REPO_GROUP_LABEL: &str = " Git 仓库 ";
pub const SIDEBAR_REPO_ICON: &str = "⑂";
/// Disclosure arrow on a repository row whose sub-collections are expanded.
pub const SIDEBAR_REPO_EXPANDED_ICON: &str = "▾";
/// Disclosure arrow on a repository row whose sub-collections are collapsed.
pub const SIDEBAR_REPO_COLLAPSED_ICON: &str = "▸";
pub const SIDEBAR_SUB_INDENT: &str = "  ";
pub const SIDEBAR_SEPARATOR_CHAR: char = '─';
pub const SIDEBAR_DROP_MARKER: &str = "↕";
pub const REPO_COLLECTION_EMPTY_TITLE: &str = " ✦ 这个仓库集合还是空的";
pub const REPO_COLLECTION_EMPTY_HINT: &str = "   按 n 在「";
pub const REPO_COLLECTION_EMPTY_HINT_END: &str = "」中新建待办";
pub const MSG_REPO_COLLECTION_MANAGED: &str = "仓库集合由 Git 自动管理，不能重命名或删除";
pub const MSG_REPO_COLLECTION_CONFLICT: &str = "该名称已被仓库集合占用";

// ── Keyboard / command surface ─────────────────────────────────────────────
pub const KEY_BRANCH: char = 'b';
pub const KEY_BRANCH_DIALOG: char = 'B';
pub const KEY_BRANCH_LABEL: &str = "b/B";
pub const KEY_BRANCH_DESC: &str = "生成Git分支名";
pub const CMD_BRANCH: &str = "branch";
pub const CMD_GIT_BRANCH: &str = "gitbranch";

// ── Branch name generation ─────────────────────────────────────────────────
pub const DEFAULT_BRANCH_PREFIX: &str = "feat";
pub const BRANCH_NAME_SEPARATOR: &str = "/";
pub const SLUG_SEPARATOR: char = '-';
pub const SLUG_SEPARATOR_STR: &str = "-";
pub const KEYWORD_CONSUMED: &str = " ";
pub const SLUG_MAX_LEN: usize = 48;
pub const CANDIDATE_LIMIT: usize = 5;
pub const REF_FORBIDDEN_CHARS: &[char] = &[' ', '~', '^', ':', '?', '*', '[', '\\'];
pub const REF_DOUBLE_DOT: &str = "..";
pub const REF_DOUBLE_SLASH: &str = "//";
pub const REF_AT_BRACE: &str = "@{";
pub const REF_LOCK_SUFFIX: &str = ".lock";
pub const REF_LEADING_DOT: char = '.';
pub const REF_SLASH: char = '/';
pub const REF_MAX_LEN: usize = 128;
pub const ASCII_TOKEN_CHARS: &[char] = &['-', '_', '.', '/'];

/// Common Chinese words mapped to short English slugs used to propose branch
/// name candidates. Order matters: longer / more specific phrases first.
pub const TITLE_KEYWORD_MAP: &[(&str, &str)] = &[
    ("空指针", "null-pointer"),
    ("热修复", "hotfix"),
    ("兼容性", "compat"),
    ("数据库", "db"),
    ("修复", "fix"),
    ("新增", "add"),
    ("添加", "add"),
    ("支持", "support"),
    ("实现", "implement"),
    ("重构", "refactor"),
    ("优化", "optimize"),
    ("升级", "upgrade"),
    ("更新", "update"),
    ("删除", "remove"),
    ("移除", "remove"),
    ("发布", "release"),
    ("登录", "login"),
    ("注册", "register"),
    ("用户", "user"),
    ("页面", "page"),
    ("配置", "config"),
    ("接口", "api"),
    ("错误", "error"),
    ("问题", "bug"),
    ("闪退", "crash"),
    ("崩溃", "crash"),
    ("性能", "perf"),
    ("测试", "test"),
    ("文档", "docs"),
    ("日志", "log"),
    ("缓存", "cache"),
    ("权限", "auth"),
    ("支付", "payment"),
    ("搜索", "search"),
    ("列表", "list"),
    ("导出", "export"),
    ("导入", "import"),
    ("提醒", "reminder"),
    ("通知", "notify"),
    ("分支", "branch"),
    ("提交", "commit"),
    ("打包", "build"),
    ("部署", "deploy"),
    ("校验", "validate"),
    ("样式", "style"),
    ("脚本", "script"),
    ("任务", "task"),
    ("功能", "feature"),
    ("模块", "module"),
];

/// Keywords that suggest a non-default branch prefix. First match wins.
pub const PREFIX_HINT_KEYWORDS: &[(&str, &str)] = &[
    ("热修复", "hotfix"),
    ("紧急修复", "hotfix"),
    ("紧急", "hotfix"),
    ("闪退", "fix"),
    ("崩溃", "fix"),
    ("修复", "fix"),
    ("错误", "fix"),
    ("缺陷", "fix"),
    ("重构", "refactor"),
    ("文档", "docs"),
    ("测试", "test"),
    ("性能", "perf"),
    ("打包", "build"),
    ("构建", "build"),
    ("回滚", "revert"),
    ("hotfix", "hotfix"),
    ("refactor", "refactor"),
    ("bug", "fix"),
    ("fix", "fix"),
    ("docs", "docs"),
    ("perf", "perf"),
];

// ── Messages ───────────────────────────────────────────────────────────────
pub const MSG_NO_TODO: &str = "当前列表没有待办";
pub const MSG_BRANCH_GENERATED: &str = "已生成分支名并复制到剪贴板";
pub const MSG_BRANCH_CREATED: &str = "已创建并切换到分支";
pub const MSG_BRANCH_NO_REPO: &str = "当前不是 Git 仓库，仅生成分支名";
pub const MSG_BRANCH_EMPTY: &str = "请输入英文分支名";
pub const MSG_BRANCH_INVALID: &str = "分支名不合法（不能含空格、~^:?*[\\、..、// 或以 .lock 结尾）";
pub const MSG_BRANCH_ASCII_ONLY: &str = "分支名只能包含英文字母、数字、-、_、/";
pub const MSG_BRANCH_INPUT_HINT: &str = "（按 B 可调整前缀 / 名称）";
pub const MSG_COPY_FAILED: &str = "复制分支名到剪贴板失败";
pub const MSG_SEPARATOR: &str = " · ";

// ── Branch dialog ──────────────────────────────────────────────────────────
pub const BRANCH_MODAL_TITLE: &str = " ⑂ 生成 Git 分支 ";
pub const BRANCH_MODAL_NO_REPO: &str = "（非 Git 仓库）";
pub const BRANCH_MODAL_REPO_LABEL: &str = "  仓库: ";
pub const BRANCH_MODAL_TODO_LABEL: &str = "  待办: ";
pub const BRANCH_MODAL_PREFIX_LABEL: &str = "  前缀: ";
pub const BRANCH_MODAL_NAME_LABEL: &str = "  名称: ";
pub const BRANCH_MODAL_PREVIEW_LABEL: &str = "  预览: ";
pub const BRANCH_MODAL_CANDIDATES_LABEL: &str = "  候选名称:";
pub const BRANCH_MODAL_NO_CANDIDATES: &str = "    （无候选，请直接输入）";
pub const BRANCH_MODAL_PLACEHOLDER: &str = "输入英文分支名，如 add-user-login";
pub const BRANCH_MODAL_HINT_REPO: &str =
    "  Tab/←→ 前缀 · ↑/↓ 候选 · Ctrl+G AI 生成 · Enter 创建 · Esc 取消";
pub const BRANCH_MODAL_HINT_NO_REPO: &str =
    "  Tab/←→ 前缀 · ↑/↓ 候选 · Ctrl+G AI 生成 · Enter 复制 · Esc 取消";
pub const BRANCH_MODAL_HINT_AI_PENDING: &str = "  AI 生成中，请稍候…";
pub const MSG_AI_BRANCH_INVALID: &str = "AI 返回的分支名不合法，请手动调整";
pub const BRANCH_MODAL_CONFIRM: &str = " Enter ";
pub const BRANCH_MODAL_CANCEL: &str = " Esc ";
pub const BRANCH_MODAL_CONFIRM_SUFFIX: &str = " 生成     ";
pub const BRANCH_MODAL_CANCEL_SUFFIX: &str = " 取消";
pub const BRANCH_MODAL_CURSOR: &str = "▏";
pub const BRANCH_MODAL_PROMPT: &str = "  › ";
pub const BRANCH_MODAL_SELECTED_MARK: &str = "  ▸ ";
pub const BRANCH_MODAL_UNSELECTED_MARK: &str = "    ";
pub const BRANCH_MODAL_WIDTH: u16 = 72;
pub const BRANCH_MODAL_HEIGHT: u16 = 16;
pub const BRANCH_MODAL_TITLE_TRUNCATE: usize = 48;
pub const BRANCH_MODAL_PREFIX_SEPARATOR: &str = "  ";
pub const BRANCH_MODAL_PREFIX_WINDOW: usize = 5;
pub const BRANCH_MODAL_MORE_MARK: &str = " …";
pub const BRANCH_MODAL_ACTIVE_MARK: &str = "◀";
pub const BRANCH_MODAL_ACTIVE_MARK_END: &str = "▶";
pub const INPUT_OVERFLOW_MARKER: &str = "…";

// ── Undo / selection / shared messages ────────────────────────────────────
pub const UNDO_LIMIT: usize = 30;
pub const UNDO_MAX_BYTES: usize = 4 * 1024 * 1024;
pub const MSG_NO_UNDO: &str = "没有可撤销的操作";
pub const MSG_UNDO_DONE: &str = "已撤销上一步操作";
pub const MSG_NO_TARGET: &str = "当前列表没有待办";
pub const MSG_MULTI_SELECTED_PREFIX: &str = "已选择 ";
pub const MSG_MULTI_SELECTED_SUFFIX: &str = " 项（直接按键批量操作 · Esc 取消）";
pub const MSG_MULTI_CLEARED: &str = "已取消多选";
pub const MSG_BATCH_REMINDER_PREFIX: &str = "已为 ";
pub const MSG_BATCH_REMINDER_SUFFIX: &str = " 项待办设置提醒";
pub const MSG_BATCH_SUBTASK_PREFIX: &str = "已为 ";
pub const MSG_BATCH_SUBTASK_SUFFIX: &str = " 项待办添加子任务";
pub const MSG_BATCH_REMINDER_REPEAT_PREFIX: &str = "已更新 ";
pub const MSG_BATCH_REMINDER_REPEAT_SUFFIX: &str = " 项待办的重复提醒";
pub const CMD_SUBADD: &str = "subadd";
pub const CMD_AI: &str = "ai";
pub const MSG_AI_SUBTASKS_TITLE: &str = " AI 拆解子任务 ";
pub const MSG_AI_SUBTASKS_HINT: &str =
    "  Enter 应用 · j/k scroll · g/G top/bottom · y copy · Esc/q close ";
pub const MSG_AI_STILL_RUNNING: &str = "AI 仍在生成，请稍候…";
pub const MSG_AI_NO_SUBTASKS: &str = "AI 未返回可用的子任务";
pub const MSG_AI_SUBTASKS_ADDED_PREFIX: &str = "已添加 ";
pub const MSG_AI_SUBTASKS_ADDED_SUFFIX: &str = " 条子任务";
pub const MSG_AI_NO_ITEMS: &str = "请先选择一条待办";
pub const CMD_REMIND_BATCH: &str = "remind";
pub const CMD_REPEAT: &str = "repeat";
pub const KEY_MULTI: char = 'v';
pub const KEY_NEW_TODO: char = 'n';
pub const KEY_NEW_COLLECTION: char = 'N';
pub const KEY_RENAME: char = 'r';
pub const KEY_MOVE_LEFT: char = 'H';
pub const KEY_MOVE_RIGHT: char = 'L';
/// Also moves the focused subtask up while a subtask row is selected.
pub const KEY_MOVE_UP: char = 'K';
/// Also moves the focused subtask down while a subtask row is selected.
pub const KEY_MOVE_DOWN: char = 'J';
pub const KEY_ARCHIVE_SELECTED: char = 'a';
pub const KEY_ARCHIVE_ALL_DONE: char = 'A';
pub const KEY_REMINDER: char = 'R';
pub const KEY_REMINDER_REPEAT: char = 'C';
pub const KEY_SNOOZE: char = 'z';
pub const KEY_TAGS: char = 't';
pub const KEY_TAG_FILTER: char = 'T';
pub const KEY_EXPORT: char = 'e';
pub const KEY_IMPORT: char = 'I';
pub const KEY_REMINDERS: char = 'w';
pub const KEY_SELECT_ALL_COLUMN: char = 'S';
pub const KEY_SORT: char = 'O';
pub const KEY_COLLAPSE_SUBTASKS: char = 'F';
pub const KEY_PROMOTE_SUBTASK: char = 'P';
pub const KEY_ARCHIVE_VIEW: char = 'V';
pub const KEY_MOVE_COLLECTION: char = 'm';
pub const KEY_PRIORITY: char = 'p';
pub const KEY_DUE: char = 'D';
pub const KEY_DETAIL: char = 'd';
pub const KEY_NOTES: char = 'N';
pub const KEY_SUBTASKS: char = 's';
pub const KEY_TASK_REPEAT: char = 'Q';
pub const KEY_FROM_BRANCH: char = 'f';
pub const KEY_CLEAR_ARCHIVE: char = 'c';

// ── Commands ──────────────────────────────────────────────────────────────
pub const CMD_MOVE: &str = "move";
pub const CMD_PRIORITY: &str = "priority";
pub const CMD_PRIO: &str = "prio";
pub const CMD_DUE: &str = "due";
pub const CMD_NOTES: &str = "notes";
pub const CMD_DETAIL: &str = "detail";
pub const CMD_SUBTASKS: &str = "subtasks";
pub const CMD_IMPORT: &str = "import";
pub const CMD_FROM_BRANCH: &str = "frombranch";
pub const CMD_FSAVE: &str = "fsave";
pub const CMD_FAPPLY: &str = "fapply";
pub const CMD_FDEL: &str = "fdel";
pub const CMD_REMINDERS: &str = "reminders";

// ── Priority ──────────────────────────────────────────────────────────────
pub const PRIORITY_HIGH_LABEL: &str = "高";
pub const PRIORITY_MEDIUM_LABEL: &str = "中";
pub const PRIORITY_LOW_LABEL: &str = "低";
pub const PRIORITY_NONE_LABEL: &str = "无";
pub const PRIORITY_HIGH_BADGE: &str = "!高";
pub const PRIORITY_MEDIUM_BADGE: &str = "!中";
pub const PRIORITY_LOW_BADGE: &str = "!低";
pub const MSG_PRIORITY_PREFIX: &str = "优先级：";
pub const PRIORITY_INPUTS_HIGH: &[&str] = &["high", "h", "高"];
pub const PRIORITY_INPUTS_MEDIUM: &[&str] = &["medium", "mid", "m", "中"];
pub const PRIORITY_INPUTS_LOW: &[&str] = &["low", "l", "低"];
pub const PRIORITY_INPUTS_NONE: &[&str] = &["none", "clear", "无", "清除"];

// ── Due date ──────────────────────────────────────────────────────────────
pub const DUE_PRESETS: [&str; 4] = ["今天", "明天", "3 天后", "一周后"];
pub const DUE_OPTION_CUSTOM: &str = "自定义日期…";
pub const DUE_OPTION_CLEAR: &str = "清除截止日期";
pub const DUE_CUSTOM_INDEX: usize = DUE_PRESETS.len();
pub const DUE_CLEAR_INDEX: usize = DUE_PRESETS.len() + 1;
pub const DUE_PRESET_DAYS: [i64; 4] = [0, 1, 3, 7];
pub const DUE_BADGE_PREFIX: &str = "  📅 ";
pub const DUE_TODAY_LABEL: &str = "今天";
pub const DUE_OVERDUE_SUFFIX: &str = " 逾期";
pub const MSG_DUE_PREFIX: &str = "截止日期：";
pub const MSG_DUE_CLEARED: &str = "已清除截止日期";
pub const MSG_DUE_INVALID: &str = "日期格式无效，请使用 YYYY-MM-DD 或 MM-DD";
pub const DUE_PLACEHOLDER: &str = "YYYY-MM-DD 或 MM-DD，留空清除";
pub const DUE_MODAL_TITLE: &str = " 📅 自定义截止日期 ";
pub const DUE_PICKER_TITLE: &str = " 📅 设置截止日期 ";
pub const DETAIL_DUE_LABEL: &str = "截止日期：";
pub const DETAIL_CREATED_LABEL: &str = "创建时间：";
pub const DETAIL_COMPLETED_LABEL: &str = "完成时间：";
pub const DETAIL_ARCHIVED_LABEL: &str = "归档时间：";
pub const DETAIL_STATUS_LABEL: &str = "状态：";
pub const DETAIL_COLLECTION_LABEL: &str = "所属集合：";
pub const DETAIL_PRIORITY_LABEL: &str = "优先级：";
pub const DETAIL_REMINDER_LABEL: &str = "提醒：";
pub const DETAIL_TASK_REPEAT_LABEL: &str = "任务重复：";
pub const DETAIL_TAGS_LABEL: &str = "标签：";
pub const DETAIL_BRANCH_LABEL: &str = "关联分支：";
pub const DETAIL_NOTES_LABEL: &str = "备注：";
pub const DETAIL_SUBTASKS_LABEL: &str = "子任务：";
pub const DETAIL_EMPTY: &str = "（无）";
pub const DETAIL_TITLE: &str = " ◫ 待办详情 ";
pub const DETAIL_HINT: &str = "  j/k 滚动 · Esc 关闭";
pub const DETAIL_SEPARATOR: &str = "────────────────────────────────────────────────────────";

// ── Notes / detail / subtasks ─────────────────────────────────────────────
pub const NOTES_TITLE: &str = " ✎ 编辑备注 ";
pub const NOTES_PLACEHOLDER: &str = "输入备注（单行，留空清除）...";
pub const MSG_NOTES_SAVED: &str = "备注已保存";
pub const MSG_NOTES_CLEARED: &str = "备注已清除";
pub const SUBTASKS_TITLE: &str = " ☑ 子任务 ";
pub const SUBTASK_NEW_TITLE: &str = " ☑ 新建子任务 ";
pub const SUBTASK_EDIT_TITLE: &str = " ☑ 编辑子任务 ";
pub const SUBTASK_PLACEHOLDER: &str = "输入子任务标题...";
pub const SUBTASK_EMPTY: &str = "还没有子任务，按 a 添加";
pub const SUBTASK_HINT: &str = " j/k 选择 · Enter/Space 勾选 · a 追加 · o 后插 · J/K 排序 · r 编辑 · x 删除 · P 提升 · y 复制 · Esc 返回";
pub const SUBTASK_INPUT_HINT: &str = " Enter 保存 · Esc 返回子任务";
pub const MSG_SUBTASK_ADDED: &str = "已添加子任务";
pub const MSG_SUBTASK_UPDATED: &str = "已更新子任务";
pub const MSG_SUBTASK_DELETED: &str = "已删除子任务（u 撤销）";
pub const MSG_SUBTASK_TITLE_EMPTY: &str = "子任务标题不能为空";
pub const SUBTASK_DONE_BOX: &str = "[x]";
pub const SUBTASK_OPEN_BOX: &str = "[ ]";
pub const SUBTASK_LINE_INDENT_BOARD: &str = "   ";
pub const SUBTASK_LINE_INDENT_LIST: &str = "   ";
pub const SUBTASK_LINE_INDENT_ARCHIVE: &str = "     ";
pub const SUBTASK_LINE_INDENT_BOARD_SELECTED: &str = "▌  ";
pub const SUBTASK_LINE_INDENT_LIST_SELECTED: &str = "▌  ";
pub const SUBTASK_LINE_INDENT_ARCHIVE_SELECTED: &str = "▌    ";
pub const SUBTASK_OWN_LABEL: &str = "own";
pub const SUBTASK_OWN_DESCRIPTION: &str = "父任务自身";
pub const MSG_SUBTASKS_ALL_DONE_SUFFIX: &str = "（全部子任务完成，父任务自动完成）";
pub const MSG_SUBTASK_REOPENED_SUFFIX: &str = "（取消子任务，父任务回到进行中）";
pub const MSG_SUBTASK_OWN_IMMUTABLE: &str = "own 是父任务自身，不能编辑或删除";
pub const MSG_SUBTASKS_COLLAPSED: &str = "已折叠子任务";
pub const MSG_SUBTASKS_EXPANDED: &str = "已展开子任务";
pub const MSG_SUBTASK_PROMOTED_PREFIX: &str = "已提升为独立待办：";
pub const MSG_SUBTASK_NO_SELECTION: &str = "请先选择一条子任务";
pub const MSG_SUBTASK_MOVED: &str = "已调整子任务顺序";
pub const MSG_CHECKLIST_COPIED: &str = "已复制子任务清单到剪贴板";
pub const MSG_CHECKLIST_EMPTY: &str = "该待办没有子任务";
pub const CMD_COPY_CHECKLIST: &str = "copychecklist";
pub const CMD_SORT: &str = "sort";
pub const CMD_ADD: &str = "add";
pub const CMD_ARCHIVE: &str = "archive";
pub const CMD_EXPORT: &str = "export";
pub const CMD_EXPORT_MD: &str = "exportmd";
pub const CMD_TAGS: &str = "tags";
pub const CMD_TAG: &str = "tag";
pub const CMD_TODAY: &str = "today";
pub const CMD_OVERDUE: &str = "overdue";
pub const COLUMN_KEY_TODO: &str = "todo";
pub const COLUMN_KEY_IN_PROGRESS: &str = "in_progress";
pub const COLUMN_KEY_DONE: &str = "done";
pub const MSG_FILTER_TAG_PREFIX: &str = " · #";
pub const MSG_STATUS_FILTER_PREFIX: &str = " · /";
pub const CMD_CICON: &str = "cicon";
pub const CMD_CCOLOR: &str = "ccolor";
pub const CMD_TAGRENAME: &str = "tagrename";
pub const CMD_TAGMERGE: &str = "tagmerge";
pub const CMD_TAGDEL: &str = "tagdel";
pub const SORT_MANUAL: &str = "manual";
pub const SORT_PRIORITY: &str = "priority";
pub const SORT_DUE: &str = "due";
pub const SORT_CREATED: &str = "created";
pub const SORT_MANUAL_LABEL: &str = "手动";
pub const SORT_PRIORITY_LABEL: &str = "优先级";
pub const SORT_DUE_LABEL: &str = "截止日期";
pub const SORT_CREATED_LABEL: &str = "创建时间";
pub const MSG_SORT_READ_ONLY: &str = "排序视图只读，按 O 或 :sort manual 切回手动排序后可拖拽";
pub const MSG_SORT_CHANGED_PREFIX: &str = "排序视图：";
pub const MSG_SORT_CHANGED_SUFFIX: &str = "（只读）";
pub const MSG_CLEAR_VALUE: &str = "clear";
pub const MSG_CLEAR_VALUE_CN: &str = "清除";
pub const MSG_NONE_VALUE: &str = "none";
pub const MSG_COLLECTION_NOT_FOUND_PREFIX: &str = "集合 '";
pub const MSG_COLLECTION_NOT_FOUND_SUFFIX: &str = "' 不存在";
pub const MSG_COLLECTION_STYLE_ICON_SET_PREFIX: &str = "集合图标已更新：";
pub const MSG_COLLECTION_STYLE_COLOR_SET_PREFIX: &str = "集合颜色已更新：";

// ── Repeat rules ──────────────────────────────────────────────────────────
pub const REPEAT_DAILY_LABEL: &str = "每天";
pub const REPEAT_WEEKDAYS_LABEL: &str = "工作日";
pub const REPEAT_WEEKLY_LABEL: &str = "每周";
pub const REPEAT_MONTHLY_LABEL: &str = "每月";
pub const REPEAT_BADGE_PREFIX: &str = "↻";
pub const MSG_TASK_REPEAT_PREFIX: &str = "任务重复：";
pub const MSG_TASK_REPEAT_OFF: &str = "已关闭任务重复";
pub const MSG_REPEAT_NEXT_CREATED_PREFIX: &str = " · 已生成下一次待办 '";
pub const MSG_REPEAT_NEXT_CREATED_SUFFIX: &str = "'";
pub const TASK_REPEAT_BADGE_PREFIX: &str = "  ↻任务 ";
pub const REMINDER_PICKER_DAILY: &str = "重复：每天";
pub const REMINDER_PICKER_WEEKDAYS: &str = "重复：工作日";
pub const REMINDER_PICKER_WEEKLY: &str = "重复：每周";
pub const REMINDER_PICKER_MONTHLY: &str = "重复：每月";
pub const REMINDER_PICKER_CHECKED: &str = " ✓";
pub const REMINDER_PICKER_CUSTOM: &str = "自定义时间…";
pub const REMINDER_PICKER_CLEAR: &str = "清除提醒";

// ── Snooze ────────────────────────────────────────────────────────────────
pub const SNOOZE_PRESETS: [&str; 3] = ["10 分钟后", "30 分钟后", "1 小时后"];
pub const SNOOZE_MINUTES: [i64; 3] = [10, 30, 60];
pub const SNOOZE_TITLE: &str = " ⏰ 稍后提醒 ";
pub const MSG_SNOOZE_PREFIX: &str = "⏰ 已稍后提醒：";
pub const MSG_SNOOZE_SUFFIX: &str = " 将在 ";
pub const MSG_SNOOZE_AT_SUFFIX: &str = " 再次提醒";

// ── Move picker & batch operations ────────────────────────────────────────
pub const MOVE_PICKER_TITLE: &str = " ⇄ 移动到集合 ";
pub const MOVE_UNCATEGORIZED_LABEL: &str = "（未分类 / All）";
pub const MOVE_HINT: &str = " j/k 选择 · Enter 移动 · Esc 取消";
pub const MSG_MOVE_SINGLE_PREFIX: &str = "已移动 '";
pub const MSG_MOVE_SINGLE_MIDDLE: &str = "' 到 ";
pub const MSG_MOVE_BATCH_PREFIX: &str = "已移动 ";
pub const MSG_MOVE_BATCH_MIDDLE: &str = " 项到 ";
pub const MSG_MOVE_UNCATEGORIZED: &str = "未分类";
pub const MSG_TAGS_BATCH_EMPTY: &str = "请输入要追加的标签";
pub const MSG_TAGS_BATCH_PREFIX: &str = "已为 ";
pub const MSG_TAGS_BATCH_SUFFIX: &str = " 项待办追加标签";
pub const MSG_ARCHIVED_NONE: &str = "没有可归档的已完成待办";
pub const MSG_ARCHIVED_COUNT_PREFIX: &str = "已归档 ";
pub const MSG_ARCHIVED_COUNT_SUFFIX: &str = " 项已完成待办";
pub const MSG_DELETED_COUNT_PREFIX: &str = "已删除 ";
pub const MSG_DELETED_COUNT_SUFFIX: &str = " 项待办（u 撤销）";
pub const CONFIRM_BATCH_DELETE_TITLE: &str = " ⚠ 批量删除待办 ";
pub const CONFIRM_BATCH_DELETE_QUESTION_PREFIX: &str = "确定永久删除选中的 ";
pub const CONFIRM_BATCH_DELETE_QUESTION_SUFFIX: &str = " 项待办？";
pub const MSG_MOVE_ALREADY_THERE: &str = "已经在目标集合中";

// ── Detail / list labels ──────────────────────────────────────────────────
pub const STATUS_TODO_ICON: &str = "○";
pub const STATUS_IN_PROGRESS_ICON: &str = "◐";
pub const STATUS_DONE_ICON: &str = "✓";
pub const STATUS_TODO_LABEL: &str = "未开始";
pub const STATUS_IN_PROGRESS_LABEL: &str = "进行中";
pub const STATUS_DONE_LABEL: &str = "已完成";
pub const TAG_EMPTY_LABEL: &str = "（无）";

// ── Git branch linking ────────────────────────────────────────────────────
pub const BRANCH_BADGE_PREFIX: &str = "  ⎇ ";
pub const BRANCH_BADGE_ACTIVE_MARK: &str = "●";
pub const MSG_BRANCH_LINKED_SUFFIX: &str = " · 已关联待办";
pub const MSG_BRANCH_STATUS_IN_PROGRESS: &str = "并置为进行中";
pub const MSG_NO_GIT_BRANCH: &str = "当前不在 Git 分支上";
pub const MSG_FROM_BRANCH_CREATED_PREFIX: &str = "已从分支创建待办：";
pub const MSG_FROM_BRANCH_FOUND: &str = "已定位到该分支关联的待办";
pub const BRANCH_CHECK_SECS: u64 = 5;
pub const GIT_CURRENT_BRANCH_ARGS: [&str; 3] = ["rev-parse", "--abbrev-ref", "HEAD"];
pub const GIT_COMMAND: &str = "git";
pub const GIT_HEAD_DETACHED: &str = "HEAD";

// ── Markdown import / export ──────────────────────────────────────────────
pub const IMPORT_TITLE: &str = " ⇧ 导入 Markdown ";
pub const IMPORT_PLACEHOLDER: &str = "输入 Markdown 文件路径，如 todos.md 或 ~/todo.md";
pub const EXPORT_TITLE: &str = " ⇩ 导出 Markdown ";
pub const EXPORT_PLACEHOLDER: &str = "输入输出路径，如 todos.md 或 ~/todo.md";
pub const EXPORT_COPY_KEY: char = 'y';
pub const EXPORT_COPY_HINT: &str = " Enter 写入文件 · Ctrl+Y 复制到剪贴板 · Esc 取消";
pub const MSG_EXPORT_COPIED: &str = "已复制 Markdown 到剪贴板";
pub const MSG_EXPORT_COPY_FAILED_PREFIX: &str = "复制 Markdown 失败: ";
pub const MSG_IMPORT_EMPTY: &str = "文件中没有可导入的待办";
pub const MSG_IMPORT_FAILED_PREFIX: &str = "导入失败: ";
pub const MSG_IMPORT_DONE_PREFIX: &str = "已导入 ";
pub const MSG_IMPORT_DONE_SUFFIX: &str = " 项待办";
pub const IMPORT_CHECKBOX_OPEN: &str = "- [ ]";
pub const IMPORT_CHECKBOX_DONE_PREFIX: &str = "- [x]";
pub const IMPORT_CHECKBOX_DONE_UPPER_PREFIX: &str = "- [X]";
pub const IMPORT_META_SEPARATOR: &str = " — ";
pub const IMPORT_META_COLLECTION_PREFIX: &str = "集合: ";
pub const IMPORT_META_FIELD_SEPARATOR: &str = " · ";
pub const IMPORT_BACKTICK_CHAR: char = '`';
pub const IMPORT_BACKTICK_ESCAPE: &str = "\\`";
pub const IMPORT_BACKTICK_ESCAPE_CHAR: char = '\\';
pub const IMPORT_SUBTASK_INDENT: &str = "  ";
pub const IMPORT_META_REMINDER_ICON: &str = "⏰ ";
pub const IMPORT_META_REPEAT_PREFIX: &str = "↻";
pub const IMPORT_META_PRIORITY_PREFIX: &str = "优先级: ";
pub const IMPORT_META_DUE_PREFIX: &str = "截止: ";
pub const IMPORT_META_TASK_REPEAT_PREFIX: &str = "任务重复: ";
pub const IMPORT_META_BRANCH_PREFIX: &str = "分支: ";
pub const IMPORT_META_NOTES_PREFIX: &str = "备注: ";
pub const IMPORT_META_SUBTASKS_PREFIX: &str = "子任务: ";
pub const MSG_IMPORT_DUPLICATES_SUFFIX: &str = "（跳过 ";
pub const MSG_IMPORT_DUPLICATES_END: &str = " 项重复）";
pub const IMPORT_PREVIEW_TITLE: &str = " ⇧ 确认导入 Markdown ";
pub const IMPORT_PREVIEW_HINT: &str = " j/k 查看 · Enter 确认导入 · Esc 取消";
pub const IMPORT_PREVIEW_SUMMARY_PREFIX: &str = " 待导入 ";
pub const IMPORT_PREVIEW_SUMMARY_MIDDLE: &str = " 项";
pub const IMPORT_PREVIEW_DUPLICATES_PREFIX: &str = " · 跳过 ";
pub const IMPORT_PREVIEW_DUPLICATES_SUFFIX: &str = " 项重复";
pub const IMPORT_PREVIEW_COLLECTION_NEW: &str = "（将新建集合）";
pub const IMPORT_PREVIEW_ROW_PREFIX: &str = "  ";
pub const IMPORT_PREVIEW_SELECTED_PREFIX: &str = "▸ ";
pub const IMPORT_PREVIEW_COUNTER_PREFIX: &str = " [";
pub const IMPORT_PREVIEW_COUNTER_MIDDLE: &str = "/";
pub const IMPORT_PREVIEW_COUNTER_SUFFIX: &str = "] ";
pub const REPEAT_EVERY_PREFIX: &str = "每 ";
pub const REPEAT_EVERY_DAYS_SUFFIX: &str = " 天";
pub const REPEAT_EVERY_WEEKS_SUFFIX: &str = " 周";
pub const REPEAT_INPUTS_OFF: &[&str] = &["off", "none", "clear", "关闭"];
pub const REPEAT_INPUTS_DAILY: &[&str] = &["daily", "day", "每天"];
pub const REPEAT_ARG_EVERY: &str = "every";
pub const REPEAT_ARG_WEEKDAYS: &str = "weekdays";
pub const REPEAT_ARG_NTH: &str = "nth";
pub const REPEAT_ARG_UNTIL: &str = "until";
pub const REPEAT_ARG_TIMES: &str = "times";
pub const REPEAT_ARG_DAY_SUFFIX: char = 'd';
pub const REPEAT_ARG_WEEK_SUFFIX: char = 'w';
pub const REPEAT_STEP_MAX: u32 = 365;
pub const REPEAT_NTH_PREFIX: &str = "每月第 ";
pub const REPEAT_NTH_MIDDLE: &str = " 个";
pub const IMPORT_META_REPEAT_UNTIL_PREFIX: &str = "重复到: ";
pub const IMPORT_META_REPEAT_TIMES_PREFIX: &str = "重复次数: ";
pub const REPEAT_WEEKDAY_SEPARATOR: &str = "/";
pub const WEEKDAY_LABELS: [&str; 7] = ["周一", "周二", "周三", "周四", "周五", "周六", "周日"];
pub const WEEKDAY_INPUTS: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];
pub const WEEKDAY_INPUT_SEPARATOR: char = ',';
pub const REPEAT_ARG_SEPARATOR: char = ',';
pub const MSG_REPEAT_INVALID: &str = "无效重复规则，可用 daily/weekdays/weekly/monthly/every 3d/weekdays mon,wed/nth 2,wed/until 日期/times 次数/off";
pub const MSG_REPEAT_LIMIT_UPDATED: &str = "已更新重复限制";
pub const MSG_COLLECTION_ICON_INVALID: &str = "图标需为单个字符（clear 清除）";
pub const MSG_COLLECTION_COLOR_INVALID: &str =
    "无效颜色，可选 red/green/yellow/blue/magenta/cyan/orange/gray/clear";
pub const COLLECTION_COLOR_CLEAR: &str = "clear";
pub const COLLECTION_COLOR_RED: &str = "red";
pub const COLLECTION_COLOR_GREEN: &str = "green";
pub const COLLECTION_COLOR_YELLOW: &str = "yellow";
pub const COLLECTION_COLOR_BLUE: &str = "blue";
pub const COLLECTION_COLOR_MAGENTA: &str = "magenta";
pub const COLLECTION_COLOR_CYAN: &str = "cyan";
pub const COLLECTION_COLOR_ORANGE: &str = "orange";
pub const COLLECTION_COLOR_GRAY: &str = "gray";
pub const COLLECTION_COLOR_GREY: &str = "grey";
pub const COLLECTION_COLORS: &[&str] = &[
    COLLECTION_COLOR_RED,
    COLLECTION_COLOR_GREEN,
    COLLECTION_COLOR_YELLOW,
    COLLECTION_COLOR_BLUE,
    COLLECTION_COLOR_MAGENTA,
    COLLECTION_COLOR_CYAN,
    COLLECTION_COLOR_ORANGE,
    COLLECTION_COLOR_GRAY,
];
pub const SORT_INDICATOR: &str = " ⇅ ";
pub const DEFAULT_COLLECTION_ICON: &str = "●";
pub const DEFAULT_COLLECTION_COLOR: &str = "magenta";
pub const TAG_RENAME_USAGE: &str = "用法：:tagrename <旧标签> <新标签>";
pub const TAG_DELETE_USAGE: &str = "用法：:tagdel <标签>";
pub const TAG_RENAMED_PREFIX: &str = "已更新标签：";
pub const TAG_DELETED_PREFIX: &str = "已删除标签：";
pub const MSG_ARROW: &str = " → ";
pub const MSG_CHANGED_COUNT_PREFIX: &str = "（";
pub const MSG_CHANGED_COUNT_SUFFIX: &str = " 项）";
pub const MSG_STYLE_VALUE_SEPARATOR: &str = " ";
pub const TAG_NOT_FOUND_PREFIX: &str = "未找到标签：";
pub const MSG_PERSIST_DEBOUNCE_MS: u64 = 500;
pub const MSG_SORT_INVALID: &str = "无效排序，可选 manual/priority/due/created";
pub const MSG_CICON_USAGE: &str = "用法：:cicon <集合> <图标|clear>";
pub const MSG_CCOLOR_USAGE: &str = "用法：:ccolor <集合> <颜色|clear>";
pub const MSG_COLLECTION_ICON_CLEARED_PREFIX: &str = "已清除集合图标：";
pub const MSG_COLLECTION_COLOR_CLEARED_PREFIX: &str = "已清除集合颜色：";

// ── Stats / corrupt store / startup ───────────────────────────────────────
pub const MSG_STATS_TODAY_PREFIX: &str = "今日完成 ";
pub const MSG_STATS_WEEK_PREFIX: &str = "本周完成 ";
pub const MSG_STATS_SEPARATOR: &str = " · ";
pub const CORRUPT_BACKUP_SUFFIX: &str = "corrupt";
pub const MSG_CORRUPT_STORE_PREFIX: &str = "todos.json 解析失败，原文件已备份到 ";
pub const MSG_CORRUPT_STORE_BACKUP_FAILED: &str = "todos.json 解析失败，且备份原文件失败";

pub const BOARD_EMPTY_PLACEHOLDER: &str = "  (空)";
pub const BOARD_DROP_MARKER: &str = " ▸ ─── 放到这里 ───";

// ── Store schema / backups / reminder grace ───────────────────────────────
pub const STORE_VERSION: u32 = 1;
pub const BACKUP_SUFFIX: &str = "bak";
pub const FUTURE_BACKUP_SUFFIX: &str = "future";
pub const DATE_TIME_FMT: &str = "%Y-%m-%d %H:%M";
pub const DATE_FMT: &str = "%Y-%m-%d";
pub const TIME_FMT: &str = "%H:%M";
pub const COMPACT_STAMP_FMT: &str = "%Y%m%d-%H%M%S";
pub const DEFAULT_MONTHLY_ANCHOR_DAY: u32 = 1;
pub const REMINDER_GRACE_HOURS: i64 = 24;
pub const DEFAULT_REMINDER_HOUR: u32 = 9;
pub const DEFAULT_REMINDER_MINUTE: u32 = 0;
pub const DAY_START_HOUR: u32 = 0;
pub const DAY_START_MINUTE: u32 = 0;
pub const DAY_START_SECOND: u32 = 0;
pub const NOTIFY_REMINDER_TITLE: &str = "Todo 提醒";
pub const NOTIFY_REMINDER_MULTI_SUFFIX: &str = " 项待办已到提醒时间";
pub const MSG_FUTURE_STORE_PREFIX: &str = "todos.json 由更新版本创建（版本 ";
pub const MSG_FUTURE_STORE_SUFFIX: &str = "），已备份原文件并进入只读模式，避免覆盖新数据：";
pub const MSG_FUTURE_STORE_BACKUP_FAILED: &str =
    "todos.json 由更新版本创建，且备份原文件失败，已进入只读模式";
pub const MSG_SAVE_FAILED_PREFIX: &str = "保存 todos.json 失败：";
pub const MSG_READ_ONLY: &str = "当前为只读模式（数据由更新版本创建），不能修改";
pub const STATUS_READ_ONLY_SUFFIX: &str = " · 只读";
pub const READONLY_SAFE_CHARS: &[char] = &['j', 'k', 'h', 'l', 'g', 'G', 'q', '/', '?'];
pub const MSG_AUTO_ARCHIVE_PREFIX: &str = "已自动归档 ";
pub const MSG_AUTO_ARCHIVE_SUFFIX: &str = " 项已完成的待办";
pub const MSG_REMINDER_PREFIX: &str = "⏰ 提醒";
pub const MSG_REMINDER_MULTI_PREFIX: &str = "⏰ ";
pub const MSG_REMINDER_MULTI_SUFFIX: &str = " 项待办到提醒时间";
pub const MSG_REMINDER_MISSED_PREFIX: &str = "有 ";
pub const MSG_REMINDER_MISSED_SUFFIX: &str =
    " 项遗漏提醒（已超过 24 小时宽限期），可在提醒面板查看";
pub const REMINDER_LIST_TITLE: &str = " ⏰ 提醒列表 ";
pub const REMINDER_LIST_MISSED: &str = " 遗漏提醒（超过 24 小时宽限期）";
pub const REMINDER_LIST_UPCOMING: &str = " 即将到来的提醒";
pub const REMINDER_LIST_EMPTY: &str = "  暂无提醒";
pub const REMINDER_LIST_HINT: &str = " j/k 选择 · Enter 跳转到待办 · d 清除遗漏 · Esc 关闭";
pub const REMINDER_LIST_NEW_MARK: &str = "● ";
pub const REMINDER_LIST_PREFIX: &str = "  ";
pub const MSG_REMINDERS_CLEARED: &str = "已清除遗漏提醒列表";
pub const MSG_REMINDER_JUMPED_PREFIX: &str = "已定位到待办：";
pub const NOTIFY_BELL_BYTE: u8 = 7;
#[cfg(target_os = "windows")]
pub const WINDOWS_NOTIFY_PROGRAM: &str = "powershell";
#[cfg(target_os = "windows")]
pub const WINDOWS_NOTIFY_PREFIX: &str = "New-BurntToastNotification -Text ";
#[cfg(target_os = "windows")]
pub const WINDOWS_NOTIFY_QUOTE: char = '\'';
#[cfg(target_os = "windows")]
pub const WINDOWS_NOTIFY_ESCAPED_QUOTE: &str = "''";
pub const APPLESCRIPT_NOTIFY_PREFIX: &str = "display notification ";
pub const APPLESCRIPT_NOTIFY_WITH_TITLE: &str = " with title ";
pub const MSG_CLEAR_FILTER: &str = "已清除过滤";

// ── Due-date quick views & filter tokens ──────────────────────────────────
pub const FILTER_DUE_TODAY: &str = "@today";
pub const FILTER_DUE_OVERDUE: &str = "@overdue";
pub const FILTER_PREFIX_TAG: &str = "#";
pub const FILTER_PREFIX_NEGATE: &str = "-";
pub const FILTER_PREFIX_PRIORITY: &str = "!";
pub const FILTER_PREFIX_IS: &str = "is:";
pub const FILTER_STATUS_TODO: &str = "todo";
pub const FILTER_STATUS_DONE: &str = "done";
pub const FILTER_STATUS_PROGRESS: &str = "progress";
pub const MSG_DUE_VIEW_APPLIED_PREFIX: &str = "已切换到截止视图：";
pub const MSG_FILTER_SAVED: &str = "已保存过滤视图：";
pub const MSG_FILTER_VIEW_APPLIED: &str = "已应用过滤视图：";
pub const MSG_FILTER_REMOVED: &str = "已删除过滤视图：";
pub const MSG_FILTER_UNKNOWN: &str = "没有名为 '";
pub const MSG_FILTER_UNKNOWN_SUFFIX: &str = "' 的过滤视图";
pub const MSG_FILTER_NAME_EMPTY: &str = "请输入过滤视图名称";
// ── Mutation / navigation messages ────────────────────────────────────────
pub const MSG_ALREADY_ARCHIVE_VIEW: &str = "已在归档视图中";
pub const MSG_ONLY_DONE_ARCHIVE: &str = "只有已完成的待办才能归档";
pub const MSG_ARCHIVED_SINGLE_PREFIX: &str = "已归档 '";
pub const MSG_ARCHIVED_SINGLE_SUFFIX: &str = "'";
pub const MSG_ARCHIVE_VIEW_NOTHING: &str = "归档视图中没有可归档的待办";
pub const MSG_DELETED_FROM_ARCHIVE: &str = "已从归档删除";
pub const MSG_DELETED: &str = "已删除";
pub const MSG_UNDO_HINT_PAREN: &str = "（u 撤销）";
pub const MSG_RESTORED_PREFIX: &str = "已恢复 '";
pub const MSG_RESTORED_SUFFIX: &str = "' 到「已完成」";
pub const MSG_ARCHIVE_CLEARED_PREFIX: &str = "已清空归档（";
pub const MSG_ARCHIVE_CLEARED_SUFFIX: &str = " 项，u 撤销）";
pub const MSG_COLLECTION_NAME_EMPTY: &str = "集合名称不能为空";
pub const MSG_RESERVED_NAME_SUFFIX: &str = " 是系统保留名称";
pub const MSG_COLLECTION_EXISTS_PREFIX: &str = "集合 '";
pub const MSG_COLLECTION_EXISTS_SUFFIX: &str = "' 已存在";
pub const MSG_COLLECTION_CREATED_PREFIX: &str = "已新建集合 '";
pub const MSG_COLLECTION_RENAMED_PREFIX: &str = "集合已重命名为 '";
pub const MSG_COLLECTION_DELETED_PREFIX: &str = "已删除集合 '";
pub const MSG_COLLECTION_DELETED_MOVED_MID: &str = "'，";
pub const MSG_COLLECTION_DELETED_MOVED_SUFFIX: &str = " 项待办移到 All（u 撤销）";
pub const MSG_COLLECTION_MOVED_PREFIX: &str = "已移动集合 '";
pub const MSG_COLLECTION_MOVED_SUFFIX: &str = "'（u 撤销）";
pub const MSG_BATCH_SELECT_ARCHIVED_DENIED: &str = "归档待办不支持批量选择";
pub const MSG_NO_ITEMS_IN_COLUMN: &str = "当前列没有待办";
pub const MSG_ALREADY_EDGE_COLUMN: &str = "已经在最左 / 最右列";
pub const MSG_MOVED_ITEMS_PREFIX: &str = "已移动 ";
pub const MSG_MOVED_ITEMS_MID: &str = " 项 → ";
pub const MSG_TAGS_UPDATED_PREFIX: &str = "标签已更新：";
pub const MSG_TAGS_UNCHANGED: &str = "标签没有变化";
pub const MSG_TITLE_EMPTY: &str = "标题不能为空";
pub const MSG_CREATED_TODO_PREFIX: &str = "已新建待办 '";
pub const MSG_NEW_IN_COLLECTION_PREFIX: &str = "（";
pub const MSG_NEW_IN_COLLECTION_SUFFIX: &str = "）";
pub const MSG_UPDATED_TODO_PREFIX: &str = "已更新 '";
pub const MSG_PRIORITY_BATCH_PREFIX: &str = "已更新 ";
pub const MSG_PRIORITY_BATCH_SUFFIX: &str = " 项（首项：";
pub const MSG_DONE_LABEL: &str = "已完成";
pub const MSG_UNDONE_LABEL: &str = "未完成";
pub const MSG_SUBTASK_STATUS_PREFIX: &str = "：";
pub const MSG_REMINDER_SET_PREFIX: &str = "⏰ '";
pub const MSG_REMINDER_SET_MID: &str = "' 将在 ";
pub const MSG_REMINDER_SET_SUFFIX: &str = " 提醒";
pub const MSG_REMINDER_CLEARED_PREFIX: &str = "已清除 '";
pub const MSG_REMINDER_CLEARED_SUFFIX: &str = "' 的提醒";
pub const MSG_REMINDER_REPEAT_OFF_PREFIX: &str = "已关闭重复提醒：";
pub const MSG_ARCHIVED_REMINDER_DENIED: &str = "归档中的待办不能设置提醒";
pub const MSG_NO_ITEMS_IN_LIST: &str = "当前列表没有待办";
pub const MSG_REMINDER_NONE: &str = "该待办尚未设置提醒";
pub const MSG_SORTED_ITEM_PREFIX: &str = "已排序 '";
pub const MSG_DRAGGED_ITEM_PREFIX: &str = "已拖拽排序 '";
pub const MSG_SORTED_ITEM_MID: &str = "' → ";
pub const MSG_SORTED_ITEM_SUFFIX: &str = " 第 ";
pub const MSG_SORTED_ITEM_END: &str = " 位";
pub const MD_HEADER_PREFIX: &str = "# Todo · ";
pub const MD_EXPORT_TIME_MID: &str = "\n\n> 导出时间：";
pub const MD_FILTER_PREFIX: &str = "\n> 过滤：";
pub const MD_EMPTY_GROUP: &str = "_（无）_";
pub const MD_NEWLINE: &str = "\n";
pub const MD_HEADER_SEP: &str = "\n\n";
pub const MD_GROUP_PREFIX: &str = "## ";
pub const MSG_EXPORTED_PREFIX: &str = "已导出 ";
pub const MSG_EXPORTED_MID: &str = " 项待办到 ";
pub const MSG_EXPORT_FAILED_PREFIX: &str = "导出失败: ";
pub const MSG_FILTER_APPLIED_PREFIX: &str = "过滤：/";
pub const MSG_FILTER_APPLIED_SUFFIX: &str = "（Esc 清除）";
pub const MSG_TAG_FILTER_CLEARED: &str = "已清除标签过滤";
pub const MSG_TAG_FILTER_APPLIED_PREFIX: &str = "按标签过滤：";
pub const MSG_ALL_ARCHIVE_LOCKED_DELETE: &str = "All 和归档不能删除";
pub const MSG_ALL_ARCHIVE_LOCKED_RENAME: &str = "All 和归档不能重命名";
pub const MSG_MULTI_SUFFIX: &str = " · 多选 ";
pub const MSG_STATUS_TODO_PREFIX: &str = "未开始 ";
pub const MSG_STATUS_PROGRESS_PREFIX: &str = " · 进行中 ";
pub const MSG_STATUS_DONE_PREFIX: &str = " · 已完成 ";
pub const MSG_STATUS_ARCHIVE_PREFIX: &str = " · 归档 ";
pub const MSG_UNCATEGORIZED: &str = "未分类";
pub const MSG_COLLECTION_NOT_EXIST_PREFIX: &str = "集合 '";
pub const MSG_COLLECTION_NOT_EXIST_SUFFIX: &str = "' 不存在";
pub const MSG_INVALID_PRIORITY_PREFIX: &str = "无效优先级 '";
pub const MSG_INVALID_PRIORITY_SUFFIX: &str = "'，可选 high/medium/low/none";
pub const REMINDER_PRESET_10M: &str = "10 分钟后";
pub const REMINDER_PRESET_30M: &str = "30 分钟后";
pub const REMINDER_PRESET_1H: &str = "1 小时后";
pub const REMINDER_PRESET_3H: &str = "3 小时后";
pub const REMINDER_PRESET_TOMORROW: &str = "明天 09:00";
pub const MSG_REMINDER_TIME_EMPTY: &str = "请输入提醒时间";
pub const MSG_REMINDER_TIME_PAST: &str = "提醒时间必须晚于当前时间";
pub const MSG_REMINDER_TIME_INVALID: &str = "时间格式无效，请使用 YYYY-MM-DD HH:MM 或 HH:MM";
#[cfg(target_os = "macos")]
pub const APPLE_NOTIFY_CMD: &str = "osascript";
#[cfg(target_os = "macos")]
pub const APPLE_NOTIFY_ARG: &str = "-e";
#[cfg(target_os = "linux")]
pub const LINUX_NOTIFY_CMD: &str = "notify-send";
#[cfg(target_os = "windows")]
pub const WINDOWS_SHELL_CMD: &str = "powershell";
#[cfg(target_os = "windows")]
pub const WINDOWS_SHELL_NO_PROFILE: &str = "-NoProfile";
#[cfg(target_os = "windows")]
pub const WINDOWS_SHELL_COMMAND: &str = "-Command";
// ── UI labels / hints ─────────────────────────────────────────────────────
pub const UI_SIDEBAR_TITLE: &str = "集合 ";
pub const UI_ARCHIVE_TITLE: &str = "归档 ";
pub const UI_COMPLETED_LABEL: &str = "完成 ";
pub const UI_NO_FILTER_MATCH_PREFIX: &str = " ✦ 没有匹配「";
pub const UI_NO_FILTER_MATCH_SUFFIX: &str = "」的待办";
pub const UI_FILTER_CLEAR_HINT: &str = "   按 / 修改关键词，Esc 清除过滤";
pub const UI_EMPTY_ALL_TITLE: &str = " ✦ 还没有待办";
pub const UI_EMPTY_ALL_HINT: &str = "   按 n 新建一条";
pub const UI_EMPTY_COLLECTION_TITLE: &str = " ✦ 这个集合还是空的";
pub const UI_EMPTY_COLLECTION_HINT_PREFIX: &str = "   按 n 在「";
pub const UI_EMPTY_COLLECTION_HINT_SUFFIX: &str = "」中新建待办";
pub const UI_EMPTY_ARCHIVE_TITLE: &str = " ✦ 归档是空的";
pub const UI_EMPTY_ARCHIVE_HINT: &str = "   每周一 00:00 自动归档已完成的待办";
pub const UI_NEW_TODO_TITLE: &str = " ✎ 新建待办 ";
pub const UI_NEW_TODO_PLACEHOLDER: &str = "输入待办标题...";
pub const UI_EDIT_TODO_TITLE: &str = " ✎ 编辑待办 ";
pub const UI_EDIT_TODO_PLACEHOLDER: &str = "输入新的标题...";
pub const UI_NEW_COLLECTION_TITLE: &str = " ✎ 新建集合 ";
pub const UI_NEW_SUB_COLLECTION_TITLE: &str = " ✎ 新建子集合 ";
pub const UI_NEW_COLLECTION_PLACEHOLDER: &str = "输入集合名称...";
pub const UI_RENAME_COLLECTION_TITLE: &str = " ✎ 重命名集合 ";
pub const UI_RENAME_COLLECTION_PLACEHOLDER: &str = "输入新的集合名称...";
pub const UI_CUSTOM_REMINDER_TITLE: &str = " ⏰ 自定义提醒时间 ";
pub const UI_CUSTOM_REMINDER_PLACEHOLDER: &str = "YYYY-MM-DD HH:MM 或 HH:MM";
pub const UI_EDIT_TAGS_TITLE: &str = " 🏷 编辑标签 ";
pub const UI_EDIT_TAGS_PLACEHOLDER: &str = "空格分隔，如 rust 紧急 release";
pub const UI_BATCH_TAGS_TITLE: &str = " 🏷 批量追加标签 ";
pub const UI_BATCH_TAGS_PLACEHOLDER: &str = "追加到选中待办（空格分隔），如 紧急 release";
pub const UI_FILTER_TITLE: &str = " ⌕ 搜索过滤 ";
pub const UI_FILTER_PLACEHOLDER: &str = "输入关键词过滤标题...";
pub const UI_DELETE_COLLECTION_TITLE: &str = " ⚠ 删除集合 ";
pub const UI_DELETE_COLLECTION_MOVE_PREFIX: &str = "集合中的 ";
pub const UI_DELETE_COLLECTION_MOVE_SUFFIX: &str = " 项待办会移到 All，不会删除待办。";
pub const UI_DELETE_COLLECTION_EMPTY: &str = "该集合是空的，删除不会影响任何待办。";
pub const UI_CONFIRM_DELETE_COLLECTION_PREFIX: &str = "确定删除集合 '";
pub const UI_CONFIRM_DELETE_COLLECTION_SUFFIX: &str = "'？";
pub const UI_CONFIRM_BUTTON: &str = " 确认     ";
pub const UI_CANCEL_LABEL: &str = " 取消";
pub const UI_CLEAR_ARCHIVE_TITLE: &str = " ⚠ 清空归档 ";
pub const UI_CONFIRM_CLEAR_ARCHIVE_PREFIX: &str = "确定永久删除归档中的 ";
pub const UI_CONFIRM_CLEAR_ARCHIVE_SUFFIX: &str = " 项待办？";
pub const UI_CLEAR_ARCHIVE_HINT: &str = "  清空后可按 u 撤销。";
pub const UI_TAG_FILTER_TITLE: &str = " 🏷 按标签过滤 ";
pub const UI_TAG_ALL_OPTION: &str = "  All（清除标签过滤）";
pub const UI_HINT_SELECT_APPLY: &str = " j/k 选择 · Enter 应用 · Esc 取消";
pub const UI_HINT_SELECT_CONFIRM: &str = "  j/k 选择 · Enter 确认 · Esc 取消";
pub const UI_HINT_SELECT_CONFIRM_ONE: &str = " j/k 选择 · Enter 确认 · Esc 取消";
pub const UI_REMINDER_TITLE: &str = " ⏰ 设置提醒 ";
pub const UI_CURRENT_PREFIX: &str = "    当前: ";
pub const UI_NOT_SET: &str = "未设置";
pub const UI_DELETE_TODO_TITLE: &str = " ⚠ 删除待办 ";
pub const UI_CONFIRM_DELETE_ARCHIVED: &str = "确定从归档中永久删除该待办？";
pub const UI_CONFIRM_DELETE_TODO: &str = "确定永久删除该待办？";
pub const UI_DELETE_UNDO_HINT: &str = "  删除后可按 u 撤销。";
pub const UI_CONFIRM_DELETE_BUTTON: &str = " 确认删除     ";
pub const UI_SAVE_BUTTON: &str = " 保存     ";
pub const UI_SELECTED_COUNT_PREFIX: &str = "已选 ";
pub const UI_SELECTED_COUNT_SUFFIX: &str = " 项";
pub const UI_TODO_LABEL: &str = "  待办: ";
pub const UI_ORIGINAL_REMINDER_LABEL: &str = "  原提醒: ";
pub const UI_PROGRESS_LABEL: &str = "  进度: ";
pub const UI_TODO_MISSING: &str = "  待办不存在";
pub const UI_ITEMS_COUNT_SUFFIX: &str = " 项";
pub const UI_IMPORT_BUTTON: &str = " 导入     ";
// ── In-app keybinding help ────────────────────────────────────────────────
pub const KEYBINDINGS_SIDEBAR: &[(&str, &str)] = &[
    ("j/k gg/G", "选集合"),
    ("Enter/l", "进入列表/折叠仓库子集合"),
    ("/", "搜索过滤"),
    ("n", "新建待办"),
    ("N", "新建集合/子集合"),
    ("r", "重命名集合"),
    ("x", "删除集合"),
    ("拖拽", "调整集合顺序"),
    ("u", "撤销"),
    (KEY_BRANCH_LABEL, KEY_BRANCH_DESC),
    ("e/I/T/V", "导出/导入/标签过滤/归档视图"),
    ("w", "提醒列表"),
];
pub const KEYBINDINGS_ARCHIVE: &[(&str, &str)] = &[
    ("j/k gg/G", "移动"),
    ("i/Enter/u", "恢复"),
    ("x", "删除"),
    ("c", "清空归档"),
    ("F/O", "时间/集合筛选"),
    ("V", "返回 All"),
    ("/", "搜索过滤"),
    ("n", "新建"),
    ("t/T", "编辑标签/标签过滤"),
    ("e/I", "导出/导入MD"),
    ("w", "提醒列表"),
    ("d", "详情"),
    ("Tab/h", "集合"),
    (KEY_BRANCH_LABEL, KEY_BRANCH_DESC),
];
pub const KEYBINDINGS_BOARD: &[(&str, &str)] = &[
    ("j/k gg/G h/l", "移动/切列"),
    ("H/L", "移到左/右列"),
    ("J/K", "上下移动/排序"),
    ("v / Shift+↑↓ / S", "多选/连选/选中当前列"),
    ("/", "搜索过滤"),
    ("n", "新建"),
    ("r/Enter", "编辑"),
    ("x", "删除"),
    ("u", "撤销"),
    ("a/A", "归档/全部归档"),
    ("R/C/z", "提醒/重复提醒/稍后"),
    ("w", "提醒列表"),
    ("t/T", "编辑标签/标签过滤"),
    ("m/p/D", "移动/优先级/截止"),
    ("d/N/s/Q", "详情/备注/子任务/任务重复"),
    ("F/P", "折叠/提升子任务"),
    ("O", "排序视图（只读）"),
    ("e/I/f", "导出/导入/分支建待办"),
    (KEY_BRANCH_LABEL, KEY_BRANCH_DESC),
    ("V", "归档视图"),
    ("Tab", "集合"),
];
