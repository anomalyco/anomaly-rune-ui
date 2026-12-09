//! The OS permissions an app needs, as a checklist of rows: what each is for, where it stands,
//! and the one thing to do about it.
//!
//! Where a permission stands reads with its name: a pending row says so right after its title,
//! a soft dot and a muted word ("● Required", "● Optional", "● Waiting for you", "● Needs
//! relaunch"). The right rail holds only what to do: one fixed, right-aligned column per row
//! with its button (or buttons), as wide as the widest ("Allow…" matches "Relaunch", a custom
//! "Open Settings" included), or a muted "✓ Granted" ending on the same edge.
//!
//! Granting changes a row in the frame it happens: no fades, no cross-fades, nothing that
//! travels. The header's count is plain text that reads the new number at once. Nothing
//! animates at rest, except a live [`PermissionStatus::Waiting`] row, which breathes because it
//! is polling while a person decides.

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
/// Between two buttons in the action column (a stale row's `Reset` beside `Open Settings`).
const ACTION_GAP: f32 = 8.0;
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
    /// Asked for, but the app works without it: the row never gates the checklist.
    Optional,
    /// Asked for and awaiting the person: System Settings or a prompt is open, and the app is
    /// polling until the grant flips.
    Waiting,
    /// Granted and in effect.
    Granted,
    /// Granted, but the OS only applies it after the app relaunches.
    NeedsRestart,
}

impl PermissionStatus {
    pub const ALL: [PermissionStatus; 5] =
        [Self::Required, Self::Optional, Self::Waiting, Self::Granted, Self::NeedsRestart];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Required => "Required",
            Self::Optional => "Optional",
            Self::Waiting => "Waiting for you",
            Self::Granted => "Granted",
            Self::NeedsRestart => "Needs relaunch",
        }
    }

    pub const fn tone(self) -> Tone {
        match self {
            Self::Required | Self::Waiting => Tone::Warning,
            Self::Optional => Tone::Muted,
            Self::Granted => Tone::Success,
            Self::NeedsRestart => Tone::Accent,
        }
    }

    /// The row's default button label, when there's something to do.
    pub const fn action(self) -> Option<&'static str> {
        match self {
            Self::Required | Self::Optional => Some("Allow…"),
            Self::Waiting => Some("Open Settings"),
            Self::Granted => None,
            Self::NeedsRestart => Some("Relaunch"),
        }
    }

    pub const fn is_granted(self) -> bool {
        matches!(self, Self::Granted)
    }

    /// Whether leaving this off blocks the app (`false` only for [`Self::Optional`]).
    pub const fn is_required(self) -> bool {
        !matches!(self, Self::Optional)
    }

    /// Whether the row is polling for a person's answer, and so should breathe.
    pub const fn is_pulsing(self) -> bool {
        matches!(self, Self::Waiting)
    }
}

/// A second button in the action column, before the main one: a repair beside the next step
/// (a stale grant's `Reset` beside `Open Settings`).
struct SecondaryAction {
    label: String,
    primary: bool,
    handler: TxHandler,
}

/// One permission: an icon, its name, what it's for, a status chip and its action.
pub struct PermissionRow {
    key: String,
    icon: &'static Icon,
    title: String,
    purpose: String,
    purpose_tone: Tone,
    status: PermissionStatus,
    action_label: Option<String>,
    primary: bool,
    action: Option<TxHandler>,
    secondary: Option<SecondaryAction>,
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
            purpose_tone: Tone::Muted,
            status,
            action_label: None,
            primary: false,
            action: None,
            secondary: None,
            highlighted: false,
        }
    }

    pub fn status(&self) -> PermissionStatus {
        self.status
    }

    /// Overrides the default action button label (`"Allow…"`, `"Open Settings"`, `"Relaunch"`).
    pub fn action_label(mut self, label: impl Into<String>) -> Self {
        self.action_label = Some(label.into());
        self
    }

    /// Makes the action the one accented button (`ButtonTone::Primary`), for a step with a
    /// single next thing to do.
    pub fn primary(mut self, primary: bool) -> Self {
        self.primary = primary;
        self
    }

    /// The tone of the line under the title, for a recovery hint that wants attention
    /// (`Tone::Warning`) instead of the quiet default.
    pub fn purpose_tone(mut self, tone: Tone) -> Self {
        self.purpose_tone = tone;
        self
    }

    /// Briefly washes the row in a subtle accent tint (for inline Settings search jump-to-row).
    pub fn highlighted(mut self, highlighted: bool) -> Self {
        self.highlighted = highlighted;
        self
    }

    /// Attaches the action button handler (`"Allow…"`, `"Open Settings"`, `"Relaunch"`).
    pub fn on_action<S: 'static>(mut self, act: impl Fn(&mut S, &mut Tx) + 'static) -> Self {
        self.action = Some(TxHandler::new(act));
        self
    }

    /// Adds a second button before the main action, for a row with a repair beside its next
    /// step (a stale grant's `Reset` beside `Open Settings`).
    pub fn secondary_action<S: 'static>(
        mut self,
        label: impl Into<String>,
        primary: bool,
        act: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> Self {
        self.secondary = Some(SecondaryAction { label: label.into(), primary, handler: TxHandler::new(act) });
        self
    }

    /// The action the row will show, custom label first, so a card can measure its widest one.
    fn shown_action(&self) -> Option<&str> {
        self.action_label.as_deref().or_else(|| self.status.action())
    }

    pub fn build(self, p: Paint) -> El {
        let rail = Rail::measure_with(p, self.shown_action().into_iter());
        self.build_on(p, rail)
    }

    fn build_on(self, p: Paint, rail: Rail) -> El {
        let status = self.status;
        let button_label = self.action_label.or_else(|| status.action().map(str::to_owned));
        let button = button_label.map(|label| {
            // "Allow Microphone", not "Allow… Microphone".
            let said = format!("{} {}", label.trim_end_matches('…'), self.title);
            let tone = if self.primary { ButtonTone::Primary } else { ButtonTone::Neutral };
            let mut button = Button::new(label).tone(tone).key("action-btn").min_width(rail.button).label(said);
            if let Some(act) = self.action {
                button = button.on_press_handler(act);
            }
            button.build(p)
        });
        let secondary = self.secondary.map(|sec| {
            let said = format!("{} {}", sec.label.trim_end_matches('…'), self.title);
            let tone = if sec.primary { ButtonTone::Primary } else { ButtonTone::Neutral };
            Button::new(sec.label)
                .tone(tone)
                .key("secondary-action")
                .label(said)
                .on_press_handler(sec.handler)
                .build(p)
        });
        // The button and the check share one right-aligned slot. Whichever leaves is gone in the
        // frame it leaves. A row with a repair pairs the two before that slot.
        let trailing = match button {
            Some(button) => button.transition(Transition::none()),
            None => granted_mark(p),
        };
        let trailing = match secondary {
            Some(secondary) => row().key("actions").gap(ACTION_GAP).center_y().child(secondary).child(trailing),
            None => trailing,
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
            .status(self.purpose, self.purpose_tone)
            .highlighted(self.highlighted)
            .control(action_col)
            .build(p)
            .a11y_value(status.label())
            // A status flips in place: what the row gains lands whole in the same frame.
            .instant_entrances()
    }
}

/// The right-hand column every row shares: the widest action button (`button`) with room for
/// its ring (`action`), which also holds the granted check.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Rail {
    button: f32,
    action: f32,
}

impl Rail {
    fn measure_with<'a>(p: Paint, custom: impl Iterator<Item = &'a str>) -> Self {
        let widest = |labels: &mut dyn Iterator<Item = &str>, style| {
            labels.map(|label| rune::text::measure(label, &[], style, None).0).fold(0.0_f32, f32::max)
        };
        let defaults = PermissionStatus::ALL.into_iter().filter_map(|s| s.action());
        let actions = widest(&mut defaults.chain(custom), p.strong());
        let granted =
            CHECK_SIZE + CHECK_GAP + widest(&mut std::iter::once(PermissionStatus::Granted.label()), chip_font(p));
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

/// A soft status dot and its muted word in meta type, for beside a row's title. Nothing here
/// loops, except a live [`PermissionStatus::Waiting`] dot (and never under Reduce Motion): a
/// checklist at rest draws no frames. A granted status is [`granted_mark`] instead.
pub fn status_chip(p: Paint, status: PermissionStatus) -> El {
    if status.is_granted() {
        return granted_mark(p);
    }
    let dot = if status.is_pulsing() && !p.reduced_motion {
        p.pulsing_dot(status.tone())
    } else {
        rune::el()
            .key("dot")
            .size(p.m.dot, p.m.dot)
            .radius(p.m.dot / 2.0)
            .fill(quiet_mark(p, status.tone()))
            .a11y_hidden()
    };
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
/// count can never drift out of sync with the rows' statuses. With an optional row in the card
/// the count narrows to what actually gates the app ("2 of 2 required granted").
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
        let (label, done) = count_label(&self.rows);
        // One phrase in every state, in tabular figures so only the digit changes, and the last
        // grant lifts the count from faint to muted ink rather than swapping words.
        let count = text(label)
            .key(format!("{}-count", self.key))
            .font(p.tabular(p.meta()))
            .color(if done { p.muted() } else { p.faint() });
        let accessory = row().key("accessory").gap(10.0).center_y().child(count).children(self.accessory);
        // One measurement for the whole card, custom action labels included, so every row's
        // columns match.
        let rail = Rail::measure_with(p, self.rows.iter().filter_map(PermissionRow::shown_action));
        let built_rows = self.rows.into_iter().map(|row| row.build_on(p, rail));
        SettingsSection::new(self.key, self.title).accessory(accessory).rows(built_rows).build(p)
    }
}

/// The header's count and whether everything that gates the app is granted.
fn count_label(rows: &[PermissionRow]) -> (String, bool) {
    if rows.iter().any(|row| !row.status.is_required()) {
        let total = rows.iter().filter(|row| row.status.is_required()).count();
        let granted = rows.iter().filter(|row| row.status.is_required() && row.status.is_granted()).count();
        (format!("{granted} of {total} required granted"), granted == total && total > 0)
    } else {
        let total = rows.len();
        let granted = rows.iter().filter(|row| row.status.is_granted()).count();
        (format!("{granted} of {total} granted"), granted == total && total > 0)
    }
}

#[cfg(test)]
#[path = "permissions_tests.rs"]
mod tests;