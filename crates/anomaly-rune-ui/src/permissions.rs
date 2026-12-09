//! The OS permissions an app needs, as a checklist of rows: what each is for, where it stands,
//! and the one thing to do about it.
//!
//! Where a permission stands reads with its name: a pending row says so right after its title,
//! a soft dot and a muted word ("● Required", "● Needs relaunch"). The right rail holds only
//! what to do: one fixed, right-aligned column per row with either its button, as wide as the
//! widest ("Allow…" matches "Relaunch"), or a muted "✓ Granted" ending on the same edge.
//!
//! Granting changes a row in the frame it happens: no fades, no cross-fades, nothing that
//! travels. The header's count is plain text that reads the new number at once. Nothing
//! animates at rest.

use rune::{Anim, Color, El, Icon, Transition, Tx, TxHandler, icon, row, text};

use crate::button::{Button, ButtonSize, ButtonTone};
use crate::settings::{SettingsRow, SettingsSection};
use crate::theme::{Paint, Tone};

/// Between a status dot and its word.
const CHIP_GAP: f32 = 6.0;
/// Between a row's title and its pending status, on top of the title line's own gap.
const TITLE_GAP: f32 = 2.0;
/// Room for a button's ring and rounding beyond its measured label.
const BUTTON_SLACK: f32 = 4.0;
/// The granted check beside its word.
const CHECK_SIZE: f32 = 13.0;
/// Between the check and "Granted".
const CHECK_GAP: f32 = 4.0;
/// How far a status mark leans from its tone toward the quiet icon ink: a hint of the tone,
/// never a signal light.
const QUIET_MARK: f32 = 0.45;

/// Where a permission stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PermissionStatus {
    /// Not granted yet: the feature that needs it is off.
    #[default]
    Required,
    /// Granted and in effect.
    Granted,
    /// Granted, but the OS only applies it after the app relaunches.
    NeedsRestart,
}

impl PermissionStatus {
    pub const ALL: [PermissionStatus; 3] = [Self::Required, Self::Granted, Self::NeedsRestart];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Required => "Required",
            Self::Granted => "Granted",
            Self::NeedsRestart => "Needs relaunch",
        }
    }

    pub const fn tone(self) -> Tone {
        match self {
            Self::Required => Tone::Warning,
            Self::Granted => Tone::Success,
            Self::NeedsRestart => Tone::Accent,
        }
    }

    /// The row's default button label, when there's something to do.
    pub const fn action(self) -> Option<&'static str> {
        match self {
            Self::Required => Some("Allow…"),
            Self::Granted => None,
            Self::NeedsRestart => Some("Relaunch"),
        }
    }

    pub const fn is_granted(self) -> bool {
        matches!(self, Self::Granted)
    }
}

/// One permission: an icon, its name, what it's for, a status chip and its action.
pub struct PermissionRow {
    key: String,
    icon: &'static Icon,
    title: String,
    purpose: String,
    status: PermissionStatus,
    action_label: Option<String>,
    action: Option<TxHandler>,
    highlighted: bool,
}

impl PermissionRow {
    pub fn new(
        key: impl Into<String>,
        icon: &'static Icon,
        title: impl Into<String>,
        purpose: impl Into<String>,
        status: PermissionStatus,
    ) -> Self {
        Self {
            key: key.into(),
            icon,
            title: title.into(),
            purpose: purpose.into(),
            status,
            action_label: None,
            action: None,
            highlighted: false,
        }
    }

    pub fn status(&self) -> PermissionStatus {
        self.status
    }

    /// Overrides the default action button label (`"Allow…"` or `"Relaunch"`).
    pub fn action_label(mut self, label: impl Into<String>) -> Self {
        self.action_label = Some(label.into());
        self
    }

    /// Briefly washes the row in a subtle accent tint (for inline Settings search jump-to-row).
    pub fn highlighted(mut self, highlighted: bool) -> Self {
        self.highlighted = highlighted;
        self
    }

    /// Attaches the action button handler (`"Allow…"` or `"Relaunch"`).
    pub fn on_action<S: 'static>(mut self, act: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.action = Some(TxHandler::new(act));
        self
    }

    pub fn build(self, p: Paint) -> El {
        let rail = Rail::measure(p);
        self.build_on(p, rail)
    }

    fn build_on(self, p: Paint, rail: Rail) -> El {
        let status = self.status;
        let button_label = self.action_label.or_else(|| status.action().map(str::to_owned));
        let button = button_label.map(|label| {
            // "Allow Microphone", not "Allow… Microphone".
            let said = format!("{} {}", label.trim_end_matches('…'), self.title);
            let mut button =
                Button::new(label).tone(ButtonTone::Neutral).key("action-btn").min_width(rail.button).label(said);
            if let Some(act) = self.action {
                button = button.on_press_handler(act);
            }
            button.build(p)
        });
        // The button and the check share one right-aligned slot. Whichever leaves is gone in the
        // frame it leaves.
        let trailing = match button {
            Some(button) => button.transition(Transition::none()),
            None => granted_mark(p),
        };
        let action_col = row()
            .key("action-col")
            .w(rail.action)
            .min_w(rail.action)
            .justify_end()
            .center_y()
            .frame_motion(Anim::INSTANT)
            .child(trailing);
        // Always present, so the title line keeps one shape and the title never remounts.
        let pending = row()
            .key("title-status")
            .ml(TITLE_GAP)
            .center_y()
            .children((!status.is_granted()).then(|| status_chip(p, status).key("pending-status")));
        SettingsRow::new(self.key, self.title)
            .icon(self.icon)
            .tag(pending)
            .description(self.purpose)
            .highlighted(self.highlighted)
            .control(action_col)
            .build(p)
            .a11y_value(status.label())
            // A status flips in place: what the row gains lands whole in the same frame.
            .instant_entrances()
    }
}

/// The right-hand column every row shares: the widest default action button (`button`) with
/// room for its ring (`action`), which also holds the granted check.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Rail {
    button: f32,
    action: f32,
}

impl Rail {
    fn measure(p: Paint) -> Self {
        let widest = |labels: &mut dyn Iterator<Item = &str>, style| {
            labels.map(|label| rune::text::measure(label, &[], style, None).0).fold(0.0_f32, f32::max)
        };
        let actions = widest(&mut PermissionStatus::ALL.iter().filter_map(|s| s.action()), p.strong());
        let granted = CHECK_SIZE + CHECK_GAP + widest(&mut std::iter::once(PermissionStatus::Granted.label()), chip_font(p));
        let button = (actions + 2.0 * ButtonSize::Regular.padding_x()).ceil();
        let action = (button + BUTTON_SLACK).max(granted.ceil());
        Self { button, action }
    }
}

/// The granted word: the row description's size, in muted ink.
fn chip_font(p: Paint) -> rune::TextStyle {
    p.description()
}

/// A status tone's mark, leaned toward the quiet icon ink so it hints rather than shouts.
fn quiet_mark(p: Paint, tone: Tone) -> Color {
    p.tone_mark(tone).mix(p.k.c.icon_faint, QUIET_MARK)
}

/// A soft status dot and its muted word in meta type, for beside a row's title. Nothing here loops: a checklist at rest draws no
/// frames, and it leaves in the frame its status changes. A granted status is
/// [`granted_mark`] instead.
pub fn status_chip(p: Paint, status: PermissionStatus) -> El {
    if status.is_granted() {
        return granted_mark(p);
    }
    let dot = rune::el()
        .key("dot")
        .size(p.m.dot, p.m.dot)
        .radius(p.m.dot / 2.0)
        .fill(quiet_mark(p, status.tone()))
        .a11y_hidden();
    row()
        .key("status")
        .gap(CHIP_GAP)
        .center_y()
        .child(dot)
        .child(text(status.label()).key("status-label").font(p.meta()).color(p.muted()))
        .transition(Transition::none())
        .a11y_hidden()
}

/// "✓ Granted": a muted check and word, where a pending row's button stands. It arrives and
/// leaves in the frame its status changes.
fn granted_mark(p: Paint) -> El {
    row()
        .key("granted-mark")
        .gap(CHECK_GAP)
        .center_y()
        .frame_motion(Anim::INSTANT)
        .transition(Transition::none())
        .child(icon(p.k.glyph.check, CHECK_SIZE).key("granted-check").color(quiet_mark(p, Tone::Success)))
        .child(text(PermissionStatus::Granted.label()).key("granted-label").font(chip_font(p)).color(p.muted()))
        .a11y_hidden()
}
/// A section of [`PermissionRow`]s whose header count is derived directly from its rows so the
/// count can never drift out of sync with the rows' statuses.
pub struct PermissionChecklist {
    key: String,
    title: String,
    rows: Vec<PermissionRow>,
    accessory: Option<El>,
}

impl PermissionChecklist {
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self { key: key.into(), title: title.into(), rows: Vec::new(), accessory: None }
    }

    pub fn row(mut self, row: PermissionRow) -> Self {
        self.rows.push(row);
        self
    }

    pub fn rows(mut self, rows: impl IntoIterator<Item = PermissionRow>) -> Self {
        self.rows.extend(rows);
        self
    }

    /// A control on the label's line, after the count ("Grant all").
    pub fn accessory(mut self, accessory: El) -> Self {
        self.accessory = Some(accessory);
        self
    }

    pub fn build(self, p: Paint) -> El {
        let total = self.rows.len();
        let granted = self.rows.iter().filter(|row| row.status.is_granted()).count();
        let done = granted == total && total > 0;
        // One phrase in every state, in tabular figures so only the digit changes, and the last
        // grant lifts the count from faint to muted ink rather than swapping words.
        let count = text(format!("{granted} of {total} granted"))
            .key(format!("{}-count", self.key))
            .font(p.tabular(p.meta()))
            .color(if done { p.muted() } else { p.faint() });
        let accessory = row().key("accessory").gap(10.0).center_y().child(count).children(self.accessory);
        // One measurement for the whole card, so every row's columns match.
        let rail = Rail::measure(p);
        let built_rows = self.rows.into_iter().map(|row| row.build_on(p, rail));
        SettingsSection::new(self.key, self.title).accessory(accessory).rows(built_rows).build(p)
    }
}
