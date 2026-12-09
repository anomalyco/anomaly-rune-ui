//! An empty state: what belongs here and the one way to start, set low and centred where the
//! list, vault, transcript or results would be.
//!
//! A small top-lit emblem well holds a muted glyph, the title sits under it at the strong
//! weight, and one quiet line says what will appear. An optional action and a miniature
//! keycap hint (`⌘N`) close it. Nothing is loud: the page is empty, not broken.
//!
//! ```ignore
//! EmptyState::new("no-notes", &icons::NOTE, "No notes yet")
//!     .description("Notes you dictate land here.")
//!     .action(new_note_button)
//!     .hint(&["⌘", "N"])
//!     .build(p)
//! ```

use rune::{Align, El, Icon, col, el, icon, row, text};

use crate::surface::{self, SurfaceLevel};
use crate::theme::Paint;

/// The emblem well and its glyph.
pub const EMBLEM: f32 = 44.0;
const EMBLEM_RADIUS: f32 = 12.0;
const GLYPH: f32 = 20.0;
/// The description's measure: one calm line, two at most.
pub const MEASURE: f32 = 300.0;
/// The vertical rhythm: emblem to title, title to description, copy to the action.
const EMBLEM_GAP: f32 = 14.0;
const COPY_GAP: f32 = 4.0;
const ACTION_GAP: f32 = 16.0;
/// Clear space around the whole state.
const PY: f32 = 40.0;
const PX: f32 = 24.0;
/// The hint's miniature caps, as the search field's.
const CAP_H: f32 = 18.0;

// A rounded square, not a circle; a quiet glyph inside it; copy that holds together while the
// rest of the state breathes.
const _: () = assert!(EMBLEM_RADIUS * 2.0 < EMBLEM && GLYPH <= EMBLEM / 2.0);
const _: () = assert!(EMBLEM_GAP > COPY_GAP && ACTION_GAP > COPY_GAP);

/// A centred empty state. Build it in the view where the empty content would be.
pub struct EmptyState {
    key: String,
    icon: &'static Icon,
    title: String,
    description: Option<String>,
    action: Option<El>,
    hint: Vec<String>,
}

impl EmptyState {
    pub fn new(key: impl Into<String>, icon: &'static Icon, title: impl Into<String>) -> Self {
        Self { key: key.into(), icon, title: title.into(), description: None, action: None, hint: Vec::new() }
    }

    /// One short line under the title: what will appear here, or how it gets here.
    pub fn description(mut self, copy: impl Into<String>) -> Self {
        self.description = Some(copy.into());
        self
    }

    /// The one way to start (a button), under the copy.
    pub fn action(mut self, action: El) -> Self {
        self.action = Some(action);
        self
    }

    /// The shortcut that does the same, as miniature keycaps beside the action.
    pub fn hint(mut self, keys: &[&str]) -> Self {
        self.hint = keys.iter().map(|k| (*k).to_owned()).collect();
        self
    }

    pub fn build(self, p: Paint) -> El {
        let c = &p.k.c;
        let emblem = el()
            .key("emblem")
            .size(EMBLEM, EMBLEM)
            .center()
            .mb(EMBLEM_GAP)
            .a11y_hidden()
            .child(icon(self.icon, GLYPH).key("glyph").color(c.icon_muted));
        let emblem = surface::apply(emblem, p, SurfaceLevel::Card, EMBLEM_RADIUS);
        let description = self.description.map(|copy| {
            text(copy)
                .key("description")
                .font(p.description())
                .color(p.muted())
                .align(Align::Center)
                .wrap()
                .max_w(MEASURE)
                .mt(COPY_GAP)
        });
        let hint = (!self.hint.is_empty()).then(|| surface::mini_caps(p, "hint", &self.hint, CAP_H));
        let footer = (self.action.is_some() || hint.is_some())
            .then(|| row().key("footer").gap(10.0).center_y().mt(ACTION_GAP).children(self.action).children(hint));
        let mut state = col()
            .key(self.key)
            .role("status")
            .label(self.title.clone())
            .w_full()
            .py(PY)
            .px(PX)
            .items_center()
            .child(emblem)
            .child(text(self.title).key("title").font(p.strong()).color(p.text()).align(Align::Center))
            .children(description)
            .children(footer);
        if !self.hint.is_empty() {
            state = state.description(format!("Shortcut {}", self.hint.join(" ")));
        }
        state
    }
}

#[cfg(test)]
#[path = "empty_state_tests.rs"]
mod tests;