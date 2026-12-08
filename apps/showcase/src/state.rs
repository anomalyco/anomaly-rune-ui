//! Anomaly Studio's state: which pane is up, the appearance and density, and each pane's
//! settings. Plain data; the panes read it and their handlers change it.

use anomaly_rune_ui::{Channel, DensityProfile, PaletteState, PermissionStatus, ScrimBounds, ShortcutRecorderState, UpdateStatus};
use rune::{Icon, Shortcut, TextEdit, Tx};
use rune_theme_opencode::icons;

/// The primary modifier's keycap: ⌘ on macOS, Ctrl elsewhere.
pub const PRIMARY: &str = if cfg!(target_os = "macos") { "⌘" } else { "Ctrl" };

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Pane {
    #[default]
    General,
    Shortcuts,
    Appearance,
    Permissions,
    Modals,
    About,
}

impl Pane {
    pub const ALL: [Pane; 6] = [Self::General, Self::Shortcuts, Self::Appearance, Self::Permissions, Self::Modals, Self::About];

    pub const fn key(self) -> &'static str {
        match self {
            Self::General => "general",
            Self::Shortcuts => "shortcuts",
            Self::Appearance => "appearance",
            Self::Permissions => "permissions",
            Self::Modals => "modals",
            Self::About => "about",
        }
    }

    pub const fn title(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Shortcuts => "Shortcuts",
            Self::Appearance => "Appearance",
            Self::Permissions => "Permissions",
            Self::Modals => "Modals",
            Self::About => "About",
        }
    }

    pub fn icon(self) -> &'static Icon {
        match self {
            Self::General => &icons::SETTINGS_GEAR,
            Self::Shortcuts => &rune_kit::glyphs::KEYBOARD,
            Self::Appearance => &icons::APPEARANCE,
            Self::Permissions => &icons::SHIELD,
            Self::Modals => &icons::LAYOUT_RIGHT,
            Self::About => &icons::INFO,
        }
    }

    /// Its ⌘-digit, "1" to "6".
    pub fn digit(self) -> char {
        match self {
            Self::General => '1',
            Self::Shortcuts => '2',
            Self::Appearance => '3',
            Self::Permissions => '4',
            Self::Modals => '5',
            Self::About => '6',
        }
    }

    pub fn from_digit(digit: char) -> Option<Pane> {
        Self::ALL.into_iter().find(|pane| pane.digit() == digit)
    }
}

/// The three modals the Modals pane opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ModalKind {
    Confirm,
    Form,
    Reference,
}

#[derive(Clone, Debug)]
pub struct General {
    pub launch_at_login: bool,
    pub menu_bar: bool,
    pub open_at: usize,
    pub sync: bool,
    pub channel: Channel,
    pub language: usize,
    pub language_open: bool,
    pub crash_reports: bool,
}

impl Default for General {
    fn default() -> Self {
        Self {
            launch_at_login: true,
            menu_bar: true,
            open_at: 0,
            sync: true,
            channel: Channel::Beta,
            language: 0,
            language_open: false,
            crash_reports: true,
        }
    }
}

pub const LANGUAGES: [&str; 5] = ["English", "Deutsch", "Español", "Français", "日本語"];

/// One key on the Shortcuts pane's keyboard strip.
pub struct StripKey {
    pub id: &'static str,
    pub legend: &'static str,
    /// Modifiers latch on a click and stay down; other keys spring back.
    pub modifier: bool,
}

pub const STRIP: [StripKey; 8] = [
    StripKey { id: "ctrl", legend: "⌃", modifier: true },
    StripKey { id: "alt", legend: "⌥", modifier: true },
    StripKey { id: "shift", legend: "⇧", modifier: true },
    StripKey { id: "cmd", legend: "⌘", modifier: true },
    StripKey { id: "k", legend: "K", modifier: false },
    StripKey { id: "j", legend: "J", modifier: false },
    StripKey { id: "space", legend: "Space", modifier: false },
    StripKey { id: "return", legend: "↩", modifier: false },
];

pub struct Shortcuts {
    pub dictation: ShortcutRecorderState,
    pub capture: ShortcutRecorderState,
    pub vault: ShortcutRecorderState,
    /// The strip key under a held pointer.
    pub held: Option<usize>,
    pub latched: [bool; 4],
    pub last_key: Option<usize>,
}

pub fn chord(spec: &str) -> Option<Shortcut> {
    spec.parse().ok()
}

pub const DICTATION: &str = "alt+space";
pub const CAPTURE: &str = "mod+shift+2";
pub const VAULT: &str = "mod+shift+v";

impl Default for Shortcuts {
    fn default() -> Self {
        Self {
            dictation: ShortcutRecorderState::new(chord(DICTATION)),
            capture: ShortcutRecorderState::new(chord(CAPTURE)),
            vault: ShortcutRecorderState::new(chord(VAULT)),
            held: None,
            latched: [false, false, false, true],
            last_key: Some(4),
        }
    }
}

#[derive(Default)]
pub struct Form {
    pub name: TextEdit,
    pub note: TextEdit,
    pub notify: bool,
}

pub struct About {
    pub version: String,
    pub update: UpdateStatus,
    pub check_until: Option<f64>,
}

impl Default for About {
    fn default() -> Self {
        Self { version: "0.4.2".to_owned(), update: UpdateStatus::UpToDate, check_until: None }
    }
}

/// How long the fake update check takes, and how long a notice stays.
pub const CHECK_SECS: f64 = 1.6;
pub const NOTICE_SECS: f64 = 2.6;

pub struct Permission {
    pub key: &'static str,
    pub title: &'static str,
    pub purpose: &'static str,
    pub icon: &'static Icon,
    /// macOS applies it only after a relaunch.
    pub relaunches: bool,
}

pub fn permissions() -> [Permission; 4] {
    [
        Permission { key: "microphone", title: "Microphone", purpose: "Hear dictation and meeting audio.", icon: &icons::WAVEFORM, relaunches: false },
        Permission { key: "accessibility", title: "Accessibility", purpose: "Type dictated text into the app you're in.", icon: &icons::WINDOW_CURSOR, relaunches: true },
        Permission { key: "screen", title: "Screen Recording", purpose: "Capture windows for screenshots and context.", icon: &icons::MONITOR, relaunches: true },
        Permission { key: "notifications", title: "Notifications", purpose: "Say when a long task finishes.", icon: &icons::NOTIFICATIONS, relaunches: false },
    ]
}

pub struct Studio {
    pub pane: Pane,
    /// None follows the system.
    pub dark: Option<bool>,
    pub profile: DensityProfile,
    pub palette: PaletteState,
    pub general: General,
    pub shortcuts: Shortcuts,
    pub permissions: [PermissionStatus; 4],
    pub modal: Option<ModalKind>,
    pub scrim: ScrimBounds,
    pub form: Form,
    pub about: About,
    /// A short notice in the header after an action, and when it goes.
    pub notice: Option<(String, f64)>,
}

impl Default for Studio {
    fn default() -> Self {
        Self {
            pane: Pane::General,
            dark: None,
            profile: DensityProfile::Utility,
            palette: PaletteState::default(),
            general: General::default(),
            shortcuts: Shortcuts::default(),
            permissions: [PermissionStatus::Granted, PermissionStatus::Required, PermissionStatus::NeedsRestart, PermissionStatus::Required],
            modal: None,
            scrim: ScrimBounds::ContentInset,
            form: Form { name: TextEdit::new("Atlas"), note: TextEdit::new("Research notes and drafts"), notify: true },
            about: About::default(),
            notice: None,
        }
    }
}

impl Studio {
    pub fn go(&mut self, pane: Pane) {
        self.pane = pane;
        self.general.language_open = false;
    }

    pub fn set_dark(&mut self, dark: bool, tx: &mut Tx) {
        self.dark = Some(dark);
        tx.color_motion(rune::Spring::new(0.35, 0.0));
    }

    pub fn notify(&mut self, copy: impl Into<String>, tx: &mut Tx) {
        let until = tx.clock() + NOTICE_SECS;
        self.notice = Some((copy.into(), until));
        tx.wake_at(until);
    }

    pub fn open_modal(&mut self, kind: ModalKind) {
        self.palette.close();
        self.modal = Some(kind);
    }

    /// The row's button: Allow… grants (or waits on a relaunch); Relaunch finishes it.
    pub fn advance_permission(&mut self, index: usize) {
        let relaunches = permissions().get(index).is_some_and(|p| p.relaunches);
        if let Some(status) = self.permissions.get_mut(index) {
            *status = match *status {
                PermissionStatus::Required if relaunches => PermissionStatus::NeedsRestart,
                PermissionStatus::Required | PermissionStatus::NeedsRestart => PermissionStatus::Granted,
                PermissionStatus::Granted => PermissionStatus::Required,
            };
        }
    }

    pub fn grant_all(&mut self) {
        self.permissions = [PermissionStatus::Granted; 4];
    }

    pub fn reset_permissions(&mut self) {
        self.permissions = [PermissionStatus::Required; 4];
    }

    pub fn reset_shortcuts(&mut self) {
        self.shortcuts = Shortcuts::default();
    }

    /// The update row's button: check, then install what the check found.
    pub fn update_action(&mut self, tx: &mut Tx) {
        match &self.about.update {
            UpdateStatus::Available { version } => {
                self.about.version = version.clone();
                self.about.update = UpdateStatus::UpToDate;
                let copy = format!("Installed {}", self.about.version);
                self.notify(copy, tx);
            }
            UpdateStatus::Checking => {}
            UpdateStatus::UpToDate | UpdateStatus::Failed { .. } => {
                let until = tx.clock() + CHECK_SECS;
                self.about.update = UpdateStatus::Checking;
                self.about.check_until = Some(until);
                tx.wake_at(until);
            }
        }
    }

    /// Timers: the update check finishing and the notice leaving. True when something changed.
    pub fn tick(&mut self, now: f64) -> bool {
        let mut changed = false;
        if let Some(until) = self.about.check_until
            && now >= until
        {
            self.about.check_until = None;
            self.about.update = UpdateStatus::Available { version: next_version(&self.about.version) };
            changed = true;
        }
        if let Some((_, until)) = &self.notice
            && now >= *until
        {
            self.notice = None;
            changed = true;
        }
        changed
    }
}

/// The version after `version`: its minor bumped.
pub fn next_version(version: &str) -> String {
    let mut parts: Vec<u32> = version.split('.').filter_map(|p| p.parse().ok()).collect();
    parts.resize(3, 0);
    parts[1] += 1;
    parts[2] = 0;
    format!("{}.{}.{}", parts[0], parts[1], parts[2])
}
