//! The OS permissions an app needs, as a checklist of rows: what each is for, where it stands,
//! and the one thing to do about it.

use rune::{El, Icon, Tx, TxHandler, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize};

use crate::settings::{SettingsRow, SettingsSection};
use crate::theme::{Paint, Tone};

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
    pub const fn label(self) -> &'static str {
        match self {
            Self::Required => "Required",
            Self::Granted => "Granted",
            Self::NeedsRestart => "Needs restart",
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

/// One permission: an icon, its name, what it's for (or, while it waits on a relaunch, that),
/// a status chip and its action.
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
        let status = self.status;
        let line = match status {
            PermissionStatus::NeedsRestart => ("Relaunch to finish turning this on.".to_owned(), Tone::Accent),
            _ => (self.purpose, Tone::Muted),
        };
        let mut built = SettingsRow::new(self.key, self.title.clone())
            .icon(self.icon)
            .status(line.0, line.1)
            .highlighted(self.highlighted)
            .control(status_chip(p, status));
        let button_label = self.action_label.or_else(|| status.action().map(str::to_owned));
        if let Some(label) = button_label {
            let variant =
                if status == PermissionStatus::Required { ButtonVariant::Contrast } else { ButtonVariant::Neutral };
            let mut button = Button::new(label.clone())
                .variant(variant)
                .control_size(ControlSize::Large)
                .build(p.k)
                .key("action")
                .label(format!("{label} {}", self.title));
            if let Some(act) = self.action {
                button = button.on_press_handler(act);
            }
            built = built.control(button);
        }
        built.build(p).a11y_value(status.label())
    }
}

/// A static status dot and its word (idle statuses never run infinite pulse loops).
pub fn status_chip(p: Paint, status: PermissionStatus) -> El {
    let tone = status.tone();
    row()
        .key("status")
        .gap(6.0)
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
        let count = text(if done { "All granted".to_owned() } else { format!("{granted} of {total} granted") })
            .key("count")
            .font(p.tabular(p.meta()))
            .color(if done { p.success() } else { p.muted() });
        let accessory = row().key("accessory").gap(10.0).center_y().child(count).children(self.accessory);
        let built_rows = self.rows.into_iter().map(|row| row.build(p));
        SettingsSection::new(self.key, self.title).accessory(accessory).rows(built_rows).build(p)
    }
}
