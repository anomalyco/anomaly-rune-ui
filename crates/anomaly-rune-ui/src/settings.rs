//! The settings page: a responsive shell (a resizable, collapsible sidebar beside the content
//! pane at `>= 800` pt, a compact top bar below `800` pt, framed in a [`ShellStyle`]), titled
//! sections of raised cards, rows on one text rail, inline selects, and feathered disclosures.

mod controls;
mod nav;
mod shell;
mod shell_style;
mod sidebar;

pub use controls::DISCLOSURE_FEATHER;
pub use controls::DISCLOSURE_SPRING;
pub use controls::SettingsDisclosure;
pub use controls::SettingsSelect;
pub use nav::NavItem;
pub use nav::nav_group;
pub use shell::SettingsShell;
pub use shell::scroll_body;
pub use shell_style::ShellStyle;
pub use sidebar::COLLAPSED_SLOT;
pub use sidebar::SIDEBAR_MAX;
pub use sidebar::SIDEBAR_MIN;
pub use sidebar::SIDEBAR_SPRING;
pub use sidebar::SidebarState;
pub use sidebar::TRAFFIC_LIGHTS_END;

use rune::{Color, El, Icon, LiveRegion, Transition, Tx, TxHandler, col, el, icon, row, text};
use rune_headless::ShortcutRecorderState;
use rune_kit::{State, Switch};

use crate::shortcut_recorder::problem;
use crate::surface::{self, SurfaceLevel};
use crate::theme::{Paint, SECTION_LABEL_LINE, Tone};

/// Narrower than this, a non-stacked row lets flex-wrap break controls below copy rather than
/// squeezing the description to a word per line.
const COPY_MIN_WIDTH: f32 = 120.0;

/// Wires a row's toggle onto its [`Switch`] once the row is built (the row's state type is
/// known only where the handler is given).
type AttachSwitch = Box<dyn FnOnce(Switch) -> Switch>;

enum RowKind {
    Static,
    Switch { on: bool, attach: AttachSwitch },
    Press { role: &'static str, chevron: bool, handler: TxHandler },
}

/// One setting row inside a [`SettingsCard`].
pub struct SettingsRow {
    key: String,
    title: String,
    icon: Option<&'static Icon>,
    tag: Option<El>,
    line: Option<(String, Tone)>,
    controls: Vec<El>,
    kind: RowKind,
    disabled: bool,
    highlighted: bool,
}

impl SettingsRow {
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            icon: None,
            tag: None,
            line: None,
            controls: Vec::new(),
            kind: RowKind::Static,
            disabled: false,
            highlighted: false,
        }
    }

    /// A 16-point glyph on the rows' shared icon spine.
    pub fn icon(mut self, glyph: &'static Icon) -> Self {
        self.icon = Some(glyph);
        self
    }

    /// A small chip after the title ("Beta", a count).
    pub fn tag(mut self, tag: El) -> Self {
        self.tag = Some(tag);
        self
    }

    /// What the setting does, in muted copy under the title.
    pub fn description(self, copy: impl Into<String>) -> Self {
        self.status(copy, Tone::Muted)
    }

    /// A live state under the title ("Synced 2 minutes ago") in `tone`.
    pub fn status(mut self, copy: impl Into<String>, tone: Tone) -> Self {
        self.line = Some((copy.into(), tone));
        self
    }

    /// Why the setting isn't working, in the danger colour.
    pub fn problem(self, copy: impl Into<String>) -> Self {
        self.status(copy, Tone::Danger)
    }

    /// Shows `state`'s active refusal in danger tone when a shortcut was rejected, otherwise
    /// `description` in muted copy.
    pub fn description_or_problem(self, state: &ShortcutRecorderState, description: impl Into<String>) -> Self {
        match problem(state) {
            Some(msg) => self.problem(msg),
            None => self.description(description),
        }
    }

    /// Disables an atomic switch or pressable row (dims title/icon, disables the switch, and
    /// suppresses hover/press/focus interaction).
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Briefly washes the row in a subtle accent tint (for inline Settings search jump-to-row).
    pub fn highlighted(mut self, highlighted: bool) -> Self {
        self.highlighted = highlighted;
        self
    }

    /// A trailing control. Two at most read well: a quiet action and the main control.
    pub fn control(mut self, control: El) -> Self {
        self.controls.push(control);
        self
    }

    /// Ends the row with an accessible switch, named by the row's title and described by its
    /// line, that calls `on_toggle` with the toggled `bool` value. Only the switch itself takes
    /// the pointer and focus: the row's words and empty space stay inert, so a stray click on the
    /// copy never flips a setting.
    pub fn switch<S: 'static>(self, on: bool, on_toggle: impl Fn(&mut S, bool) + 'static) -> Self {
        self.switch_tx(on, move |s, next, _| on_toggle(s, next))
    }

    /// [`Self::switch`] with [`Tx`].
    pub fn switch_tx<S: 'static>(mut self, on: bool, on_toggle: impl Fn(&mut S, bool, &mut Tx) + 'static) -> Self {
        let next = !on;
        let attach: AttachSwitch =
            Box::new(move |switch| switch.on_toggle_tx(move |s: &mut S, tx: &mut Tx| on_toggle(s, next, tx)));
        self.kind = RowKind::Switch { on, attach };
        self
    }

    /// Makes the entire row an interactive button with hover/press feedback and focus ring.
    pub fn on_press<S: 'static>(self, f: impl Fn(&mut S) + 'static) -> Self {
        self.on_press_tx(move |s, _| f(s))
    }

    /// [`Self::on_press`] with [`Tx`].
    pub fn on_press_tx<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.kind = RowKind::Press { role: "button", chevron: false, handler: TxHandler::new(f) };
        self
    }

    /// Makes the entire row an interactive navigation/external link (`role="link"`, trailing
    /// chevron, hover/press feedback, focus ring).
    pub fn link<S: 'static>(self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.link_handler(TxHandler::new(f))
    }

    /// Type-erased counterpart to [`Self::link`].
    pub fn link_handler(mut self, handler: TxHandler) -> Self {
        self.kind = RowKind::Press { role: "link", chevron: true, handler };
        self
    }

    pub fn build(self, p: Paint) -> El {
        let m = p.m;
        let described = self.line.is_some();
        let atomic = matches!(self.kind, RowKind::Press { .. });
        let is_switch = matches!(self.kind, RowKind::Switch { .. });
        let stacked = p.layout.stacked_rows;
        // Keep switch and link rows horizontal even at <520pt (a switch or chevron never needs
        // its own line); stack container rows whose controls would otherwise cramp copy.
        let use_stack = stacked && !atomic && !is_switch && !self.controls.is_empty();
        let title_key = format!("{}-title", self.key);

        let title_ink = if self.disabled { p.muted() } else { p.text() };
        let mut title = text(self.title.clone()).key(title_key.clone()).font(p.row_title()).color(title_ink);
        // A whole-row button or link, or a switch, speaks the title as its own name.
        if atomic || is_switch {
            title = title.a11y_hidden();
        }
        let title_line = match self.tag {
            None => title,
            Some(tag) => row().key("title-line").gap(6.0).center_y().child(title).child(tag),
        };
        let said = self.line.as_ref().map(|(copy, _)| copy.clone());
        let line_el = self.line.map(|(copy, tone)| {
            let mut line = text(copy).key("line").font(p.description()).color(p.tone(tone)).wrap();
            if atomic || is_switch {
                line = line.a11y_hidden();
            } else if tone == Tone::Danger {
                line = line.live_region(LiveRegion::Polite);
            }
            line
        });
        let mut copy = col().key("copy").gap(2.0).child(title_line).children(line_el);
        if use_stack {
            copy = copy.w_full();
        } else {
            copy = copy.w(COPY_MIN_WIDTH).min_w(COPY_MIN_WIDTH).grow(1.0);
        }

        let has_icon = self.icon.is_some();
        let lead = match self.icon {
            None => copy,
            Some(glyph) => {
                let mut lead = row().key("lead").gap(m.icon_lead - m.icon);
                if use_stack {
                    lead = lead.w_full();
                } else {
                    lead = lead.w(COPY_MIN_WIDTH + m.icon_lead).min_w(COPY_MIN_WIDTH + m.icon_lead).grow(1.0);
                }
                let icon_ink = if self.disabled { p.k.c.icon_faint } else { p.k.c.icon_base };
                let glyph = icon(glyph, m.icon).key("icon").color(icon_ink).a11y_hidden();
                // Level with the title's words: beside a lone title, on the title's line above a
                // description, never between the two.
                if described {
                    lead.items_start().child(glyph.mt(2.0)).child(copy)
                } else {
                    lead.center_y().child(glyph).child(copy)
                }
            }
        };

        let mut controls = self.controls;
        let kind = match self.kind {
            RowKind::Switch { on, attach } => {
                let mut sw = Switch::new(on).label(self.title.clone()).hide_label();
                if self.disabled {
                    sw = sw.state(State::Disabled);
                } else {
                    sw = attach(sw);
                }
                let mut switch = sw.build(p.k).key("switch");
                if let Some(said) = said.clone() {
                    switch = switch.description(said);
                }
                controls.push(switch);
                None
            }
            RowKind::Press { role, chevron, handler } => {
                if chevron {
                    controls.push(icon(p.k.glyph.caret_right, 16.0).key("chevron").color(p.k.c.icon_faint).a11y_hidden());
                }
                Some((role, handler))
            }
            RowKind::Static => None,
        };

        let trailing = match controls.len() {
            0 => None,
            1 => controls.pop(),
            _ => Some(row().key("controls").gap(8.0).center_y().flex_wrap().children(controls)),
        };

        let mut built = if use_stack {
            let indent = if has_icon { m.icon_lead } else { 0.0 };
            col()
                .key(self.key)
                .w_full()
                .min_h(if described { m.row_h_described } else { m.row_h })
                .px(m.row_px)
                .py(m.row_py + 2.0)
                .gap(8.0)
                .child(lead)
                .children(trailing.map(|ctrl| row().key("stacked-controls").pl(indent).w_full().child(ctrl)))
        } else {
            row()
                .key(self.key)
                .w_full()
                .min_h(if described { m.row_h_described } else { m.row_h })
                .px(m.row_px)
                .py(m.row_py)
                .gaps(8.0, m.row_gap)
                .center_y()
                .justify_between()
                .flex_wrap()
                .child(lead)
                .children(trailing)
        };

        if self.highlighted {
            built = built.fill(p.k.c.bg_accent.alpha(0.12));
        }

        match kind {
            // A switch row is inert around its switch, which carries the name and description.
            None if is_switch => {}
            None => {
                built = built.role("group").labelled_by(title_key);
                if let Some(said) = said {
                    built = built.description(said);
                }
            }
            Some((role, handler)) => {
                built = built.role(role).label(self.title);
                if self.disabled {
                    built = built.disabled(true);
                } else {
                    built = p.k.interactive(built)
                        .focusable(true)
                        .focus_ring(2.0, -2.0, p.k.c.border_focus)
                        .on_press(handler);
                }
                if let Some(said) = said {
                    built = built.description(said);
                }
            }
        }
        built
    }
}

/// A hairline between a card's rows, running edge to edge across the card to meet its rim.
/// [`SettingsCard`] and [`SettingsDisclosure`] share it, so every divider in a card matches.
pub(crate) fn card_divider(p: Paint, key: String) -> El {
    let ink = if p.dark() { Color::WHITE.alpha(DIVIDER_ALPHA) } else { Color::BLACK.alpha(DIVIDER_ALPHA) };
    el().key(key).h(p.hair).mx(0.0).fill(ink).a11y_hidden()
}

/// A divider's ink over the card: a whisper of white in dark, of black in light.
const DIVIDER_ALPHA: f32 = 0.06;

/// A lifted capsule of rows with edge-to-edge hairlines between them. The card has no padding:
/// rows reach its edges and take its corners, so a row's fill is full-bleed.
pub struct SettingsCard {
    key: String,
    rows: Vec<El>,
}

impl SettingsCard {
    pub fn new(key: impl Into<String>) -> Self {
        Self { key: key.into(), rows: Vec::new() }
    }

    pub fn row(mut self, row: El) -> Self {
        self.rows.push(row);
        self
    }

    pub fn rows(mut self, rows: impl IntoIterator<Item = El>) -> Self {
        self.rows.extend(rows);
        self
    }

    pub fn build(self, p: Paint) -> El {
        let radius = p.m.radii.lg;
        let last = self.rows.len().saturating_sub(1);
        let mut card = surface::apply(col().key(self.key), p, SurfaceLevel::Card, radius);
        for (index, row) in self.rows.into_iter().enumerate() {
            if index > 0 {
                card = card.child(card_divider(p, format!("sep{index}")));
            }
            let top = if index == 0 { radius } else { 0.0 };
            let bottom = if index == last { radius } else { 0.0 };
            card = card.child(row.corners([top, top, bottom, bottom]).continuous_corners());
        }
        card
    }
}

/// A titled card of rows, with an optional accessory (a caption or a small control) on the
/// label's line, ending where the rows' controls do.
pub struct SettingsSection {
    key: String,
    title: String,
    caption: Option<String>,
    accessory: Option<El>,
    card: SettingsCard,
    below: Vec<El>,
}

impl SettingsSection {
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            caption: None,
            accessory: None,
            card: SettingsCard::new("card"),
            below: Vec::new(),
        }
    }

    pub fn accessory(mut self, accessory: El) -> Self {
        self.accessory = Some(accessory);
        self
    }

    /// Quiet copy on the label's line (painted inside [`Self::build`]).
    pub fn caption(mut self, copy: impl Into<String>) -> Self {
        self.caption = Some(copy.into());
        self
    }

    pub fn row(mut self, row: El) -> Self {
        self.card = self.card.row(row);
        self
    }

    pub fn rows(mut self, rows: impl IntoIterator<Item = El>) -> Self {
        self.card = self.card.rows(rows);
        self
    }

    /// Free content under the card, on the card edge (a note, a preview).
    pub fn below(mut self, content: El) -> Self {
        self.below.push(content);
        self
    }

    pub fn build(self, p: Paint) -> El {
        let accessory = self.accessory.or_else(|| self.caption.map(|copy| caption(p, copy)));
        col()
            .key(self.key)
            .gap(p.m.label_gap)
            .child(section_header(p, &self.title, accessory))
            .child(self.card.build(p))
            .children(self.below)
    }
}

/// A section's label line on its own, on the text rail, for content laid out under it.
pub fn section_header(p: Paint, title: &str, accessory: Option<El>) -> El {
    row()
        .key("header")
        .h(SECTION_LABEL_LINE)
        .mx(p.m.row_px)
        .gap(8.0)
        .center_y()
        .child(p.section_label(title).grow(1.0))
        .children(accessory)
}

/// Quiet copy for a section label's line.
pub fn caption(p: Paint, copy: impl Into<String>) -> El {
    text(copy.into()).key("caption").font(p.meta()).color(p.muted())
}

/// A settings page: its sections, `section_gap` apart. Picking another pane swaps the page on the
/// next frame: the old one never lingers, fading, over the new one's words.
pub fn page(p: Paint, key: impl Into<String>, sections: impl IntoIterator<Item = El>) -> El {
    col().key(key.into()).gap(p.m.section_gap).transition(Transition::none()).children(sections)
}

#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;
