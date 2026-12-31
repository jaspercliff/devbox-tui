//! Read-only board sorting, collection icon/color styles and global tag management.

use super::super::constants::*;
use super::super::*;

impl TodoModule {
    /// Switch the board to `sort`, preserving the selected item across the
    /// reorder. Sorting never mutates the persisted item order.
    pub(crate) fn set_board_sort(&mut self, sort: BoardSort, tx: &mpsc::UnboundedSender<Action>) {
        let selected = self.selected_item_id();
        self.board_sort = sort;
        self.drag = None;
        self.subtask_drag = None;
        self.preserve_selection_after_visible_change(selected);
        let suffix = if sort.is_read_only() {
            MSG_SORT_CHANGED_SUFFIX
        } else {
            ""
        };
        Self::notify(
            tx,
            format!("{MSG_SORT_CHANGED_PREFIX}{}{suffix}", sort.label()),
            false,
        );
    }

    /// Cycle `Manual → Priority → Due → Created → Manual` (`O`).
    pub(crate) fn cycle_board_sort(&mut self, tx: &mpsc::UnboundedSender<Action>) {
        let next = self.board_sort.next();
        self.set_board_sort(next, tx);
    }

    /// Custom icon configured for `name`, if any.
    pub fn collection_icon_override(&self, name: &str) -> Option<&str> {
        self.store
            .collection_styles
            .get(name)
            .and_then(|style| style.icon.as_deref())
    }

    /// Custom color key configured for `name`, if any.
    pub fn collection_color_override(&self, name: &str) -> Option<&str> {
        self.store
            .collection_styles
            .get(name)
            .and_then(|style| style.color.as_deref())
    }

    pub(crate) fn collection_exists(&self, name: &str) -> bool {
        self.store.collections.iter().any(|c| c == name)
            || self.store.repo_collections.iter().any(|c| c == name)
            || self.sub_collection_exists(name)
    }

    /// True when `name` is a sub-collection nested under some repository.
    pub(crate) fn sub_collection_exists(&self, name: &str) -> bool {
        self.store
            .repo_sub_collections
            .values()
            .any(|names| names.iter().any(|n| n == name))
    }

    /// Repository collection `name` is nested under, if it is a sub-collection.
    pub(crate) fn sub_collection_repo(&self, name: &str) -> Option<&str> {
        self.store
            .repo_sub_collections
            .iter()
            .find_map(|(repo, names)| names.iter().any(|n| n == name).then_some(repo.as_str()))
    }

    /// Set or clear the sidebar icon of a collection (`:cicon <name> <icon>`).
    pub(crate) fn set_collection_icon(
        &mut self,
        name: &str,
        raw: &str,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let name = name.trim();
        if !self.collection_exists(name) {
            Self::notify(
                tx,
                format!("{MSG_COLLECTION_NOT_FOUND_PREFIX}{name}{MSG_COLLECTION_NOT_FOUND_SUFFIX}"),
                true,
            );
            return;
        }
        let raw = raw.trim();
        let clear = raw.is_empty()
            || raw.eq_ignore_ascii_case(MSG_CLEAR_VALUE)
            || raw.eq_ignore_ascii_case(MSG_NONE_VALUE);
        let new_icon = if clear {
            None
        } else if raw.chars().count() == 1 {
            Some(raw.to_string())
        } else {
            Self::notify(tx, MSG_COLLECTION_ICON_INVALID.to_string(), true);
            return;
        };
        let mut style = self
            .store
            .collection_styles
            .get(name)
            .cloned()
            .unwrap_or_default();
        if style.icon == new_icon {
            return;
        }
        self.record_undo();
        style.icon = new_icon.clone();
        if style.icon.is_none() && style.color.is_none() {
            self.store.collection_styles.remove(name);
        } else {
            self.store.collection_styles.insert(name.to_string(), style);
        }
        self.persist();
        let message = match new_icon {
            Some(icon) => format!(
                "{MSG_COLLECTION_STYLE_ICON_SET_PREFIX}{name}{MSG_STYLE_VALUE_SEPARATOR}{icon}"
            ),
            None => format!("{MSG_COLLECTION_ICON_CLEARED_PREFIX}{name}"),
        };
        Self::notify(tx, message, false);
    }

    /// Set or clear the sidebar color of a collection (`:ccolor <name> <color>`).
    pub(crate) fn set_collection_color(
        &mut self,
        name: &str,
        raw: &str,
        tx: &mpsc::UnboundedSender<Action>,
    ) {
        let name = name.trim();
        if !self.collection_exists(name) {
            Self::notify(
                tx,
                format!("{MSG_COLLECTION_NOT_FOUND_PREFIX}{name}{MSG_COLLECTION_NOT_FOUND_SUFFIX}"),
                true,
            );
            return;
        }
        let mut raw = raw.trim().to_lowercase();
        if raw == COLLECTION_COLOR_GREY {
            raw = COLLECTION_COLOR_GRAY.to_string();
        }
        let clear = raw.is_empty()
            || raw == COLLECTION_COLOR_CLEAR
            || raw == MSG_NONE_VALUE
            || raw == DEFAULT_COLLECTION_COLOR;
        let new_color = if clear {
            None
        } else if COLLECTION_COLORS.contains(&raw.as_str()) {
            Some(raw)
        } else {
            Self::notify(tx, MSG_COLLECTION_COLOR_INVALID.to_string(), true);
            return;
        };
        let mut style = self
            .store
            .collection_styles
            .get(name)
            .cloned()
            .unwrap_or_default();
        if style.color == new_color {
            return;
        }
        self.record_undo();
        style.color = new_color.clone();
        if style.icon.is_none() && style.color.is_none() {
            self.store.collection_styles.remove(name);
        } else {
            self.store.collection_styles.insert(name.to_string(), style);
        }
        self.persist();
        let message = match new_color {
            Some(color) => format!(
                "{MSG_COLLECTION_STYLE_COLOR_SET_PREFIX}{name}{MSG_STYLE_VALUE_SEPARATOR}{color}"
            ),
            None => format!("{MSG_COLLECTION_COLOR_CLEARED_PREFIX}{name}"),
        };
        Self::notify(tx, message, false);
    }

    /// Rename (or merge, when the target exists) a tag across every todo.
    pub(crate) fn rename_tag(&mut self, old: &str, new: &str, tx: &mpsc::UnboundedSender<Action>) {
        let old = old.trim().trim_start_matches(FILTER_PREFIX_TAG).trim();
        let new = new.trim().trim_start_matches(FILTER_PREFIX_TAG).trim();
        if old.is_empty() || new.is_empty() || old.eq_ignore_ascii_case(new) {
            Self::notify(tx, TAG_RENAME_USAGE.to_string(), true);
            return;
        }
        let exists = self
            .store
            .items
            .iter()
            .any(|i| i.tags.iter().any(|t| t.eq_ignore_ascii_case(old)));
        if !exists {
            Self::notify(tx, format!("{TAG_NOT_FOUND_PREFIX}{old}"), true);
            return;
        }
        let snapshot = self.store.clone();
        let mut changed = 0usize;
        for item in &mut self.store.items {
            if !item.tags.iter().any(|t| t.eq_ignore_ascii_case(old)) {
                continue;
            }
            let mut out: Vec<String> = Vec::with_capacity(item.tags.len());
            for tag in item.tags.drain(..) {
                let candidate = if tag.eq_ignore_ascii_case(old) {
                    new.to_string()
                } else {
                    tag
                };
                if !out.iter().any(|t| t.eq_ignore_ascii_case(&candidate)) {
                    out.push(candidate);
                }
            }
            item.tags = out;
            changed += 1;
        }
        if changed == 0 {
            return;
        }
        self.push_undo_snapshot(snapshot);
        if self
            .tag_filter
            .as_deref()
            .is_some_and(|tag| tag.eq_ignore_ascii_case(old))
        {
            self.tag_filter = Some(new.to_string());
        }
        self.persist();
        Self::notify(
            tx,
            format!(
                "{TAG_RENAMED_PREFIX}{old}{MSG_ARROW}{new}{MSG_CHANGED_COUNT_PREFIX}{changed}{MSG_CHANGED_COUNT_SUFFIX}"
            ),
            false,
        );
    }

    /// Remove a tag from every todo.
    pub(crate) fn delete_tag(&mut self, raw: &str, tx: &mpsc::UnboundedSender<Action>) {
        let tag = raw.trim().trim_start_matches(FILTER_PREFIX_TAG).trim();
        if tag.is_empty() {
            Self::notify(tx, TAG_DELETE_USAGE.to_string(), true);
            return;
        }
        let exists = self
            .store
            .items
            .iter()
            .any(|i| i.tags.iter().any(|t| t.eq_ignore_ascii_case(tag)));
        if !exists {
            Self::notify(tx, format!("{TAG_NOT_FOUND_PREFIX}{tag}"), true);
            return;
        }
        let snapshot = self.store.clone();
        let mut changed = 0usize;
        for item in &mut self.store.items {
            let before = item.tags.len();
            item.tags.retain(|t| !t.eq_ignore_ascii_case(tag));
            if item.tags.len() != before {
                changed += 1;
            }
        }
        if changed == 0 {
            return;
        }
        self.push_undo_snapshot(snapshot);
        if self
            .tag_filter
            .as_deref()
            .is_some_and(|active| active.eq_ignore_ascii_case(tag))
        {
            self.apply_tag_filter(None);
        }
        self.persist();
        Self::notify(
            tx,
            format!(
                "{TAG_DELETED_PREFIX}{tag}{MSG_CHANGED_COUNT_PREFIX}{changed}{MSG_CHANGED_COUNT_SUFFIX}"
            ),
            false,
        );
    }
}
