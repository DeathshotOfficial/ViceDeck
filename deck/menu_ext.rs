// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! The few things the deck needs from the trainer's `Menu` that it does not
//! offer itself. A child module of `model`, so it reaches private fields
//! without the trainer's file changing.

use super::*;

impl Menu {
    /// How many rows fit now; the scroll stays inside the page.
    pub fn deck_fit(&mut self, visible: usize) {
        self.visible = visible.max(1);
        let max = self.page().items.len().saturating_sub(self.visible);
        let c = self.cursor_mut();
        c.scroll = c.scroll.min(max);
    }

    pub fn deck_scroll(&self) -> usize {
        self.cursor().scroll
    }

    pub fn deck_scroll_to(&mut self, to: usize) -> bool {
        let max = self.page().items.len().saturating_sub(self.visible);
        let c = self.cursor_mut();
        let was = std::mem::replace(&mut c.scroll, to.min(max));
        was != self.cursor().scroll
    }

    pub fn deck_selected(&self) -> usize {
        self.cursor().selected
    }

    /// Which page is shown, for "is this still the same page".
    pub fn deck_page(&self) -> usize {
        self.cursor().page
    }

    pub fn deck_searching(&self) -> bool {
        self.cursor().page == SEARCH_PAGE
    }

    pub fn deck_favourites(&self) -> bool {
        self.cursor().page == FAV_PAGE
    }

    pub fn deck_is_favourite(&self, id: Id) -> bool {
        self.favourites.contains(id)
    }

    /// Whether `id` holds a pick that was not applied yet.
    pub fn deck_pending(&self, id: Id) -> bool {
        self.drafts.contains_key(id)
    }

    pub fn deck_say(&mut self, line: String, warns: bool) {
        self.message = Some((line, warns));
    }

    pub fn deck_message(&self) -> Option<&(String, bool)> {
        self.message.as_ref()
    }

    /// The selected number row given exactly `v` (kept within its range and
    /// decimals, but not snapped to its step), and applied.
    pub fn deck_set_number(&mut self, v: f64, backend: &mut dyn Backend) -> bool {
        let Some(item) = self.selected().cloned() else { return false };
        let Kind::Number { min, max, decimals, .. } = item.kind else { return false };
        let grid = 10f64.powi(i32::from(decimals));
        let v = Value::Number(((v * grid).round() / grid).clamp(min, max));
        self.preview = None;
        if backend.confirm(item.id) {
            // Through the row's own Enter: whatever it does after applying
            // (naming a saved slot) still happens.
            self.drafts.insert(item.id, v);
            return self.handle(Input::Select, backend);
        }
        self.apply(&item, v, backend);
        true
    }
}

impl Menu {
    /// What `item` shows: its waiting pick, else its live value.
    pub fn deck_shown(&self, item: &Item, backend: &dyn Backend) -> Value {
        self.shown(item, backend)
    }

    /// Opens the page that holds row `id`, on top of this one.
    pub fn deck_open(&mut self, id: &str) -> bool {
        let Some(page) = self.pages.iter().position(|p| p.items.iter().any(|i| i.id == id)) else { return false };
        self.stack.push(Cursor { page, selected: 0, scroll: 0 });
        self.message = None;
        true
    }

    /// Out of the favourites, to the front page under all of them: opened over
    /// a section, the trainer takes that section for the one shown, and does
    /// nothing when it is asked for.
    pub fn deck_leave_favourites(&mut self) {
        if self.deck_favourites() {
            self.stack.truncate(1);
        }
    }

    pub fn deck_drop_pending(&mut self, id: Id) {
        self.drafts.remove(id);
    }

    /// The trainer searches only the section it was opened in; the deck's
    /// field says everything, and means it.
    pub fn deck_search_everything(&mut self) {
        if !self.search_scope.is_empty() {
            self.search_scope.clear();
            self.refresh_results();
        }
    }

    pub fn entry_renaming(&self) -> bool {
        matches!(&self.entry, Some(Entry { kind: EntryKind::Rename(_), .. }))
    }

    /// The page a search result came from.
    pub fn deck_found_on(&self, at: usize) -> Option<&'static str> {
        self.pages.get(*self.hits_from.get(at)?).map(|p| p.title)
    }
}
