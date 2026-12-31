//! Constants for the Utils workspace.

/// Control chord that opens the focused input in the external editor.
pub(super) const KEY_OPEN_EDITOR: char = 'e';

pub(super) const EDIT_FILE_JSON: &str = "json.json";
pub(super) const EDIT_FILE_BASE64: &str = "base64.txt";
pub(super) const EDIT_FILE_JWT: &str = "jwt.txt";
pub(super) const EDIT_FILE_DIFF_LEFT: &str = "diff-left.txt";
pub(super) const EDIT_FILE_DIFF_RIGHT: &str = "diff-right.txt";

pub(super) const EDIT_LABEL_JSON: &str = "JSON";
pub(super) const EDIT_LABEL_BASE64: &str = "Base64";
pub(super) const EDIT_LABEL_JWT: &str = "JWT";
pub(super) const EDIT_LABEL_DIFF_LEFT: &str = "diff left";
pub(super) const EDIT_LABEL_DIFF_RIGHT: &str = "diff right";

pub(super) const MSG_EDITOR_UPDATED_PREFIX: &str = "Updated ";
pub(super) const MSG_EDITOR_UPDATED_SUFFIX: &str = " from editor";
pub(super) const MSG_EDITOR_NO_TARGET: &str = "Current pane is read-only";
