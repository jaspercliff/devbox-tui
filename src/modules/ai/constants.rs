//! Centralized string constants for the AI (OpenCode CLI) integration.

// ── OpenCode subprocess ────────────────────────────────────────────────────
pub const OPENCODE_BIN: &str = "opencode";
pub const OPENCODE_RUN_SUBCOMMAND: &str = "run";
pub const OPENCODE_FORMAT_FLAG: &str = "--format";
pub const OPENCODE_FORMAT_JSON: &str = "json";
pub const OPENCODE_MODEL_FLAG: &str = "--model";
pub const OPENCODE_TITLE_FLAG: &str = "--title";
/// Create one-shot sessions archived so they never show up in the session
/// list; avoids a second `opencode session delete` process after each reply.
pub const OPENCODE_ARCHIVED_FLAG: &str = "--archived";
pub const AI_SESSION_TITLE: &str = "xdeck AI 草稿";
pub const OPENCODE_SESSION_SUBCOMMAND: &str = "session";
pub const OPENCODE_SESSION_DELETE_SUBCOMMAND: &str = "delete";
pub const AI_TIMEOUT_SECS: u64 = 90;
pub const AI_SESSION_CLEANUP_TIMEOUT_SECS: u64 = 10;

// ── Command template placeholders ──────────────────────────────────────────
/// Placeholder in `ai_command` replaced with the full prompt (can be embedded
/// in a token, e.g. `--prompt={prompt}`). When no token contains it, the
/// prompt is appended as the last argument.
pub const AI_PROMPT_PLACEHOLDER: &str = "{prompt}";
/// Placeholder in `ai_command` replaced with `ai_model`. A standalone
/// `{model}` token (and its preceding flag such as `--model`) is omitted when
/// no model is configured.
pub const AI_MODEL_PLACEHOLDER: &str = "{model}";
/// Default AI command template: `opencode run --format json --title ...`.
pub const DEFAULT_AI_COMMAND: &[&str] = &[
    OPENCODE_BIN,
    OPENCODE_RUN_SUBCOMMAND,
    OPENCODE_FORMAT_FLAG,
    OPENCODE_FORMAT_JSON,
    OPENCODE_TITLE_FLAG,
    AI_SESSION_TITLE,
    OPENCODE_ARCHIVED_FLAG,
    OPENCODE_MODEL_FLAG,
    AI_MODEL_PLACEHOLDER,
    AI_PROMPT_PLACEHOLDER,
];
/// Leading `~/` in the program token expanded against `$HOME`.
pub const TILDE_PREFIX: &str = "~/";
pub const HOME_ENV: &str = "HOME";
/// A token starting with this prefix is treated as a CLI flag.
pub const FLAG_PREFIX: char = '-';

// ── JSONL event stream fields ──────────────────────────────────────────────
pub const FIELD_TYPE: &str = "type";
pub const FIELD_SESSION_ID: &str = "sessionID";
pub const EVENT_TEXT: &str = "text";
pub const POINTER_PART_TEXT: &str = "/part/text";
pub const TEXT_JOINER: &str = "\n";

// ── Trigger key ────────────────────────────────────────────────────────────
pub const AI_TRIGGER_KEY: char = 'g';

// ── Errors ─────────────────────────────────────────────────────────────────
pub const ERR_AI_SPAWN_PREFIX: &str = "无法启动 AI 命令 ";
pub const ERR_AI_DETAIL_SEPARATOR: &str = "：";
pub const ERR_AI_WAIT_PREFIX: &str = "等待 AI 命令输出失败：";
pub const ERR_AI_TIMEOUT: &str = "AI 生成超时，请稍后重试";
pub const ERR_AI_FAILED: &str = "AI 生成失败：";
pub const ERR_AI_EMPTY: &str = "AI 未返回内容";
pub const ERR_AI_NO_COMMAND: &str = "未配置 AI 命令";

// ── Streaming viewer ───────────────────────────────────────────────────────
pub const AI_VIEWER_HINT: &str = "  j/k scroll · g/G top/bottom · y copy · Esc/q close ";
pub const AI_VIEWER_LOADING: &str = "AI 生成中…";
pub const AI_VIEWER_LOADING_SUFFIX: &str = "  ⟳ 生成中…";
pub const AI_VIEWER_COPY_OK: &str = "已复制 AI 输出";
pub const AI_VIEWER_PAGE_STEP: u16 = 12;

// ── Generic prompt wrappers (shared by Todo / HTTP / Docker / GitHub) ───────
pub const PH_CONTEXT: &str = "{context}";
pub const SUBTASKS_PROMPT: &str = "你是一名任务拆解助手。请把下面的待办拆解为 3-6 条可执行的子任务。\n\
要求：\n\
1. 每行只输出一条子任务，不要编号、不要 Markdown 符号、不要解释或前言。\n\
2. 每条尽量简短、可独立完成，使用与待办相同的语言。\n\
3. 只根据给出的待办内容拆解，不要臆造无关任务。\n\n\
待办标题：{title}\n\
备注：{notes}\n\
已有子任务（不要重复）：{existing}";
pub const EMPTY_LIST_MARKER: &str = "（无）";
pub const HTTP_RESPONSE_PROMPT: &str = "你是一名 HTTP 排错助手。请根据下面的请求与响应信息，用简洁的简体中文分析：\n\
1. 响应状态或错误说明了什么。\n\
2. 可能的原因（按可能性排序）。\n\
3. 具体的排查与修复建议。\n\
只根据给定内容回答，不要读取或修改任何文件。\n\n\
请求与响应：\n{context}";
pub const DOCKER_LOGS_PROMPT: &str = "你是一名运维助手。请根据下面的容器日志，用简洁的简体中文总结：\n\
1. 关键事件与异常（附关键日志行）。\n\
2. 可能的原因。\n\
3. 建议的排查或修复步骤。\n\
只根据给定日志回答，不要臆造未出现的内容。\n\n\
来源：{title}\n\
日志：\n{context}";
pub const GITHUB_SUMMARY_PROMPT: &str = "你是一名开源协作助手。请根据下面的 {title} 内容，用简洁的简体中文输出：\n\
1. 核心问题或需求摘要。\n\
2. 关键点 / 影响范围。\n\
3. 建议的下一步行动。\n\
只根据给定内容回答，不要臆造。\n\n\
内容：\n{context}";
/// Max characters of response / logs / issue text embedded into a prompt.
pub const AI_MAX_CONTEXT_CHARS: usize = 12_000;
pub const AI_TRUNCATED_TAIL_MARKER: &str = "…（前文已截断）\n";

/// Built-in default template: `opencode run --format json --title ...`.
pub fn default_ai_command() -> Vec<String> {
    DEFAULT_AI_COMMAND
        .iter()
        .map(|token| (*token).to_string())
        .collect()
}

// ── Prompt input limits ────────────────────────────────────────────────────
pub const AI_MAX_DIFF_CHARS: usize = 12_000;
pub const AI_RECENT_COMMIT_COUNT: usize = 5;
pub const AI_TRUNCATED_MARKER: &str = "\n…（后续 diff 已截断）";

// ── Prompt placeholders ────────────────────────────────────────────────────
pub const PH_DIFF: &str = "{diff}";
pub const PH_TITLE: &str = "{title}";
pub const PH_NOTES: &str = "{notes}";
pub const PH_EXISTING: &str = "{existing}";
pub const PH_PREFIXES: &str = "{prefixes}";
pub const PH_STYLE: &str = "{style}";

// ── Commit message prompt ──────────────────────────────────────────────────
pub const COMMIT_PROMPT: &str = "你是一名 Git 提交信息助手。请分析下面给出的 Git 变更，生成一条提交信息。\n\n\
要求：\n\
1. 只输出提交信息本身，不要任何解释、前言、编号或 Markdown 代码块。\n\
2. 只输出一行摘要，不要写正文、空行或多段说明。\n\
3. 摘要格式为 type(scope): subject；scope 可省略，type 使用 feat/fix/docs/style/refactor/perf/test/build/chore/ci 之一。\n\
4. 摘要简洁明了，不超过 50 个字符（中英文合计）。\n\
5. 使用与最近提交相同的语言风格；若没有参考，则使用简体中文。\n\
6. 不要读取或修改任何文件，也不要执行任何命令，只根据下面的 diff 生成提交信息。{style}\n\n\
Git 变更：\n{diff}";
pub const COMMIT_STYLE_SECTION: &str = "\n\n最近提交（仅作风格参考，不要照抄）：\n{style}";
pub const STYLE_BULLET_PREFIX: &str = "- ";

// ── Diff explain / code review / PR description prompts ────────────────────
pub const EXPLAIN_PROMPT: &str = "你是一名代码讲解助手。请用简洁的简体中文解释下面这段 Git diff：\n\
1. 先概述这次改动做了什么、涉及哪些文件。\n\
2. 再分点说明关键实现思路与影响范围。\n\
3. 只根据 diff 内容回答，不要臆测，也不要读取或修改任何文件。\n\n\
Git diff：\n{diff}";
pub const REVIEW_PROMPT: &str = "你是一名严格的代码审查助手。请审查下面的 Git diff，用简体中文输出潜在风险：\n\
1. 按风险等级列出缺陷、边界条件、兼容性与安全问题；没有问题时也要明确说明。\n\
2. 每条给出文件/代码位置与修改建议。\n\
3. 只根据 diff 内容回答，不要读取或修改任何文件。\n\n\
Git diff：\n{diff}";
pub const PR_PROMPT: &str = "你是一名 Git 协作助手。请根据下面的提交列表与改动统计，用简体中文生成一份 Pull Request 描述：\n\
1. 使用 Markdown，包含 `## 概述`、`## 主要变更`、`## 测试` 三个小节。\n\
2. 只根据给定信息撰写，不要编造未出现的改动。\n\n\
提交与改动统计：\n{diff}";

// ── Branch name prompts ────────────────────────────────────────────────────
pub const TODO_BRANCH_PROMPT: &str = "你是一名 Git 分支命名助手。请根据下面的待办标题生成一个 Git 分支名。\n\n\
待办标题：{title}\n\
允许的前缀：{prefixes}";
pub const DIFF_BRANCH_PROMPT: &str = "你是一名 Git 分支命名助手。请分析下面的 Git 变更并生成一个 Git 分支名。\n\n\
Git 变更：\n{diff}\n\
允许的前缀：{prefixes}";
pub const BRANCH_PROMPT_RULES: &str = "\n\n\
要求：\n\
1. 只输出一个分支名，不要任何解释、标点或 Markdown 代码块。\n\
2. 格式为 前缀/kebab-case-英文描述，例如 feat/add-user-login。\n\
3. 只能使用小写英文字母、数字、连字符和斜杠；描述简洁，不超过 4 个单词且总长不超过 32 个字符。\n\
4. 不要读取或修改任何文件，也不要执行任何命令。";
pub const LIST_ITEM_SEPARATOR: &str = ", ";

// ── Draft size limits (fit the modal input row) ────────────────────────────
/// Max terminal-cell width of a generated commit subject (CJK = 2 cells).
pub const AI_COMMIT_SUBJECT_MAX_WIDTH: usize = 56;
/// Max characters of one generated branch segment such as the kebab slug.
pub const AI_BRANCH_SEGMENT_MAX_CHARS: usize = 40;

// ── Output sanitizing ──────────────────────────────────────────────────────
pub const CODE_FENCE: &str = "```";
pub const WRAPPING_QUOTES: &[char] = &['"', '\'', '`'];
pub const COMMIT_LABEL_PREFIXES: &[&str] = &[
    "提交信息：",
    "提交信息:",
    "提交说明：",
    "提交说明:",
    "Commit message:",
    "commit message:",
    "提交信息 ",
];
pub const BRANCH_ALLOWED_EXTRA: &[char] = &['/', '-'];
pub const DASH_CHAR: char = '-';
pub const SLASH_CHAR: char = '/';
pub const DASH_SLASH: &str = "-/";
pub const SLASH_DASH: &str = "/-";
pub const SLASH_STR: &str = "/";
pub const ERR_AI_INVALID_BRANCH: &str = "AI 未返回有效的分支名";
