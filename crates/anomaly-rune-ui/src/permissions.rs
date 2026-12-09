//! The OS permissions an app needs, as a checklist of rows: what each is for, where it stands,
//! and the one thing to do about it. A row with something to do puts its status and button in two
//! fixed columns on the right rail, so dots, words and buttons line up down the card, and every
//! button is as wide as the widest ("Allow…" matches "Relaunch"); a granted row has nothing to
//! do, so its status is the row's value and ends on the rail as values do. The header's count
//! rolls only the digit that changed ("1 of 4" → "2 of 4"). Nothing animates at rest.

use rune::{El, Icon, Tx, TxHandler, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, RollingText};

use crate::settings::{SettingsRow, SettingsSection};
use crate::theme::{Paint, Tone};

/// Between a status dot and its word.
const CHIP_GAP: f32 = 6.0;
/// Between the status column and the action column.
const RAIL_GAP: f32 = 16.0;
/// A large push button's side padding (the kit's, set in `theme::build`).
const BUTTON_PX: f32 = 12.0;
/// Room for a button's ring and rounding beyond its measured label.
const BUTTON_SLACK: f32 = 4.0;
/// How far a row's button sinks while pressed.
const PRESS_SCALE: f32 = 0.97;
/// The header count's roll: quick, for a small inline number.
const COUNT_ROLL: f32 = 0.35;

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
            let mut button = Button::new(label)
                .variant(ButtonVariant::Neutral)
                .control_size(ControlSize::Large)
                .build(p.k)
                .key("action")
                .min_w(rail.button)
                .label(said)
                .keyboard_focus_only();
            if !p.reduced_motion {
                button = button.press_scale(PRESS_SCALE);
            }
            if let Some(act) = self.action {
                button = button.on_press(act);
            }
            button
        });
        let chip = status_chip(p, status);
        let controls = match button {
            Some(button) => row()
                .key("rail")
                .gap(RAIL_GAP)
                .center_y()
                .child(row().key("status-col").w(rail.status).center_y().child(chip))
                .child(row().key("action-col").min_w(rail.action).justify_end().center_y().child(button)),
            // No empty button-wide slot beside it: the status ends on the right rail.
            None => row().key("rail").justify_end().center_y().child(chip),
        };
        SettingsRow::new(self.key, self.title)
            .icon(self.icon)
            .description(self.purpose)
            .highlighted(self.highlighted)
            .control(controls)
            .build(p)
            .a11y_value(status.label())
    }
}

/// The two right-hand columns every row shares: the widest status chip, and the widest
/// default action button (`button`) with room for its ring (`action`).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Rail {
    status: f32,
    button: f32,
    action: f32,
}

impl Rail {
    fn measure(p: Paint) -> Self {
        let widest = |labels: &mut dyn Iterator<Item = &str>, style| {
            labels.map(|label| rune::text::measure(label, &[], style, None).0).fold(0.0_f32, f32::max)
        };
        let words = widest(&mut PermissionStatus::ALL.iter().map(|s| s.label()), p.tag());
        let actions = widest(&mut PermissionStatus::ALL.iter().filter_map(|s| s.action()), p.strong());
        let button = (actions + 2.0 * BUTTON_PX).ceil();
        Self { status: (p.m.dot + CHIP_GAP + words).ceil(), button, action: button + BUTTON_SLACK }
    }
}

/// A static status dot and its word. Nothing here loops: a checklist at rest draws no frames.
pub fn status_chip(p: Paint, status: PermissionStatus) -> El {
    let tone = status.tone();
    row()
        .key("status")
        .gap(CHIP_GAP)
        .center_y()
        .child(p.dot(tone))
        .child(text(status.label()).key("status-label").font(p.tag()).color(p.tone(tone)))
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
        // One phrase in every state, so granting a permission rolls only the digit that moved,
        // and the last one turns the count green rather than swapping the words.
        let count = RollingText::new(format!("{}-count", self.key), format!("{granted} of {total} granted"))
            .font(p.tabular(p.meta()))
            .color(if done { p.success() } else { p.faint() })
            .duration(COUNT_ROLL)
            .reduced_motion(p.reduced_motion)
            .build(p.k);
        let accessory = row().key("accessory").gap(10.0).center_y().child(count).children(self.accessory);
        // One measurement for the whole card, so every row's columns match.
        let rail = Rail::measure(p);
        let built_rows = self.rows.into_iter().map(|row| row.build_on(p, rail));
        SettingsSection::new(self.key, self.title).accessory(accessory).rows(built_rows).build(p)
    }
}
