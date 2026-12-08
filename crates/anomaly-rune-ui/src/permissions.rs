//! The OS permissions an app needs, as a checklist of rows: what each is for, where it stands,
//! and the one thing to do about it.

use rune::{El, Icon, Tx, row, text};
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

    /// The row's button, when there's something to do.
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
}

impl PermissionRow {
    pub fn new(
        key: impl Into<String>,
        icon: &'static Icon,
        title: impl Into<String>,
        purpose: impl Into<String>,
        status: PermissionStatus,
    ) -> Self {
        Self { key: key.into(), icon, title: title.into(), purpose: purpose.into(), status }
    }

    /// The row, with `act` on its button ("Allow…" or "Relaunch").
    pub fn build<S: 'static>(self, p: Paint, act: impl Fn(&mut S, &mut Tx) + 'static) -> El {
        let status = self.status;
        let line = match status {
            PermissionStatus::NeedsRestart => ("Relaunch to finish turning this on.".to_owned(), Tone::Accent),
            _ => (self.purpose, Tone::Muted),
        };
        let mut built = SettingsRow::new(self.key, self.title.clone())
            .icon(self.icon)
            .status(line.0, line.1)
            .control(status_chip(p, status));
        if let Some(label) = status.action() {
            let variant = if status == PermissionStatus::Required { ButtonVariant::Contrast } else { ButtonVariant::Neutral };
            built = built.control(
                Button::new(label)
                    .variant(variant)
                    .control_size(ControlSize::Large)
                    .on_press_tx(act)
                    .build(p.k)
                    .px(12.0)
                    .radius(p.m.radii.md)
                    .key("action")
                    .label(format!("{label} {}", self.title)),
            );
        }
        built.build(p).a11y_value(status.label())
    }
}

/// A status dot and its word. Decoration beside the row's own value.
pub fn status_chip(p: Paint, status: PermissionStatus) -> El {
    let tone = status.tone();
    let dot = if status == PermissionStatus::Required { p.pulsing_dot(tone) } else { p.dot(tone) };
    row()
        .key("status")
        .gap(6.0)
        .center_y()
        .child(dot)
        .child(text(status.label()).key("status-label").font(p.tag()).color(p.tone(tone)))
        .a11y_hidden()
}

/// A section of permission rows, with how many are granted on its label's line.
pub struct PermissionChecklist {
    key: String,
    title: String,
    rows: Vec<El>,
    granted: usize,
    accessory: Option<El>,
}

impl PermissionChecklist {
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self { key: key.into(), title: title.into(), rows: Vec::new(), granted: 0, accessory: None }
    }

    /// A row built with [`PermissionRow::build`], and its status for the count.
    pub fn row(mut self, status: PermissionStatus, row: El) -> Self {
        self.granted += usize::from(status.is_granted());
        self.rows.push(row);
        self
    }

    /// A control on the label's line, after the count ("Grant all").
    pub fn accessory(mut self, accessory: El) -> Self {
        self.accessory = Some(accessory);
        self
    }

    pub fn build(self, p: Paint) -> El {
        let total = self.rows.len();
        let done = self.granted == total && total > 0;
        let count = text(if done { "All granted".to_owned() } else { format!("{} of {total} granted", self.granted) })
            .key("count")
            .font(p.tabular(p.meta()))
            .color(if done { p.success() } else { p.muted() });
        let accessory = row().key("accessory").gap(10.0).center_y().child(count).children(self.accessory);
        SettingsSection::new(self.key, self.title).accessory(accessory).rows(self.rows).build(p)
    }
}
