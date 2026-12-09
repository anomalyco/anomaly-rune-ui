//! Anomaly Studio's state: which pane is up, appearance and density, inline Settings search,
//! Sonner toasts with real Undo snapshots, copy button states, and each pane's settings.

use anomaly_rune_ui::{
    Channel, ConfirmState, CopyButtonState, DensityProfile, MenuState, PaletteState, PermissionStatus, PickerState, ScrimBounds,
    SettingEntry, SettingsSearchState, ShellStyle, ShortcutRecorderState, SidebarState, Toast, ToastHost,
    UpdateStatus,
};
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
    pub const ALL: [Pane; 6] =
        [Self::General, Self::Shortcuts, Self::Appearance, Self::Permissions, Self::Modals, Self::About];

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

    pub fn from_key(key: &str) -> Option<Pane> {
        Self::ALL.into_iter().find(|pane| pane.key() == key)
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

impl ModalKind {
    pub const fn trigger_key(self) -> &'static str {
        match self {
            Self::Confirm => "open-confirm",
            Self::Form => "open-form",
            Self::Reference => "open-reference",
        }
    }
}

#[derive(Clone, Debug)]
pub struct General {
    pub launch_at_login: bool,
    pub menu_bar: bool,
    pub open_at: usize,
    pub sync: bool,
    pub sync_advanced_open: bool,
    pub sync_interval: usize,
    pub conflict_policy: usize,
    pub channel: Channel,
    pub language: usize,
    pub language_picker: PickerState,
    pub crash_reports: bool,
}

impl Default for General {
    fn default() -> Self {
        Self {
            launch_at_login: true,
            menu_bar: true,
            open_at: 0,
            sync: true,
            sync_advanced_open: false,
            sync_interval: 1,
            conflict_policy: 0,
            channel: Channel::Beta,
            language: 0,
            language_picker: PickerState::new(),
            crash_reports: true,
        }
    }
}

pub const LANGUAGES: [&str; 5] = ["English", "Deutsch", "Español", "Français", "日本語"];
/// Each language's stable id, in [`LANGUAGES`] order.
pub const LANGUAGE_IDS: [&str; 5] = ["en", "de", "es", "fr", "ja"];
pub const SYNC_INTERVALS: [&str; 3] = ["Realtime", "5 min", "Manual"];
pub const CONFLICT_POLICIES: [&str; 2] = ["Keep newest", "Ask me"];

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

#[derive(Clone)]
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
    /// Shown under the name field after a Save with no name; gone once it has one again.
    pub name_error: Option<&'static str>,
    pub note: TextEdit,
    pub visibility: String,
    pub visibility_picker: PickerState,
    pub notify: bool,
}

pub struct About {
    pub version: String,
    pub update: UpdateStatus,
    pub check_until: Option<f64>,
    pub release_notes_open: bool,
}

impl Default for About {
    fn default() -> Self {
        Self {
            version: "0.4.2".to_owned(),
            update: UpdateStatus::UpToDate,
            check_until: None,
            release_notes_open: false,
        }
    }
}

/// The Appearance pane's live control samples.
#[derive(Clone, Debug)]
pub struct Controls {
    pub switch: bool,
    pub segment: usize,
    /// The segmented control with one segment off.
    pub partial: usize,
    /// Interface scale, in percent.
    pub scale: f32,
    pub checked: bool,
    /// The Delete button that asks once, in place.
    pub delete_confirm: ConfirmState,
}

impl Default for Controls {
    fn default() -> Self {
        Self { switch: true, segment: 1, partial: 1, scale: 100.0, checked: true, delete_confirm: ConfirmState::Idle }
    }
}

pub const SEGMENTS: [&str; 3] = ["Compact", "Regular", "Roomy"];
pub const SCALE_RANGE: std::ops::RangeInclusive<f32> = 80.0..=140.0;

/// How long the fake update check takes.
pub const CHECK_SECS: f64 = 1.6;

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
        Permission {
            key: "microphone",
            title: "Microphone",
            purpose: "Hear dictation and meeting audio.",
            icon: &icons::WAVEFORM,
            relaunches: false,
        },
        Permission {
            key: "accessibility",
            title: "Accessibility",
            purpose: "Type dictated text into the app you're in.",
            icon: &icons::WINDOW_CURSOR,
            relaunches: true,
        },
        Permission {
            key: "screen",
            title: "Screen Recording",
            purpose: "Capture windows for screenshots and context.",
            icon: &icons::MONITOR,
            relaunches: true,
        },
        Permission {
            key: "notifications",
            title: "Notifications",
            purpose: "Say when a long task finishes.",
            icon: &icons::NOTIFICATIONS,
            relaunches: false,
        },
    ]
}

/// Searchable index of settings rows across Anomaly Studio for inline Settings search.
pub fn searchable_settings() -> Vec<SettingEntry> {
    vec![
        SettingEntry::new("general", "General", "login", "Launch at login")
            .description("Start Anomaly Studio when you log in.")
            .keywords(&["startup", "boot"]),
        SettingEntry::new("general", "General", "menu-bar", "Show in menu bar")
            .keywords(&["tray", "status"]),
        SettingEntry::new("general", "General", "open-at", "Open at launch")
            .keywords(&["startup", "window"]),
        SettingEntry::new("general", "General", "sync", "Workspace sync")
            .keywords(&["cloud", "backup"]),
        SettingEntry::new("general", "General", "folder", "Sync folder")
            .description("~/Anomaly/Studio")
            .keywords(&["path", "directory"]),
        SettingEntry::new("general", "General", "channel", "Update channel")
            .keywords(&["beta", "nightly", "stable"]),
        SettingEntry::new("general", "General", "language", "Language")
            .keywords(&["locale", "i18n"]),
        SettingEntry::new("general", "General", "crash-reports", "Share crash reports")
            .keywords(&["privacy", "diagnostics", "offline"]),
        SettingEntry::new("shortcuts", "Shortcuts", "dictation", "Toggle dictation")
            .keywords(&["hotkey", "keybind", "voice"]),
        SettingEntry::new("shortcuts", "Shortcuts", "capture", "Capture screenshot")
            .keywords(&["hotkey", "shots", "screen"]),
        SettingEntry::new("shortcuts", "Shortcuts", "vault", "Open vault")
            .keywords(&["hotkey", "lock", "deadbolt"]),
        SettingEntry::new("permissions", "Permissions", "microphone", "Microphone")
            .keywords(&["audio", "privacy", "access"]),
        SettingEntry::new("permissions", "Permissions", "accessibility", "Accessibility")
            .keywords(&["privacy", "relaunch"]),
        SettingEntry::new("permissions", "Permissions", "screen", "Screen Recording")
            .keywords(&["privacy", "capture"]),
        SettingEntry::new("permissions", "Permissions", "notifications", "Notifications")
            .keywords(&["alerts", "banners"]),
        SettingEntry::new("about", "About", "update-status", "Software update")
            .keywords(&["version", "upgrade"]),
    ]
}

pub struct Studio {
    pub pane: Pane,
    /// None follows the system.
    pub dark: Option<bool>,
    pub profile: DensityProfile,
    /// How the window frames its sidebar and page.
    pub shell: ShellStyle,
    pub sidebar: SidebarState,
    pub palette: PaletteState,
    pub search: SettingsSearchState,
    pub toasts: ToastHost,
    pub general: General,
    /// The General pane's header `⋯` menu, and the settings its Reset replaced.
    pub general_menu: MenuState,
    pub prev_general: Option<General>,
    pub shortcuts: Shortcuts,
    pub permissions: [PermissionStatus; 4],
    pub prev_permissions: Option<[PermissionStatus; 4]>,
    pub prev_shortcuts: Option<Shortcuts>,
    pub modal: Option<ModalKind>,
    pub scrim: ScrimBounds,
    pub form: Form,
    pub about: About,
    pub controls: Controls,
    pub copy_path: CopyButtonState,
    pub copy_version: CopyButtonState,
    pub copy_demo: CopyButtonState,
}

impl Default for Studio {
    fn default() -> Self {
        Self {
            pane: Pane::General,
            dark: None,
            profile: DensityProfile::Utility,
            shell: ShellStyle::FloatingPanel,
            sidebar: SidebarState::new(DensityProfile::Utility.metrics().sidebar_w),
            palette: PaletteState::default(),
            search: SettingsSearchState::default(),
            toasts: ToastHost::new(),
            general: General::default(),
            general_menu: MenuState::new(),
            prev_general: None,
            shortcuts: Shortcuts::default(),
            permissions: [
                PermissionStatus::Granted,
                PermissionStatus::Required,
                PermissionStatus::NeedsRestart,
                PermissionStatus::Required,
            ],
            prev_permissions: None,
            prev_shortcuts: None,
            modal: None,
            scrim: ScrimBounds::Window,
            form: Form {
                name: TextEdit::new("Atlas"),
                name_error: None,
                note: TextEdit::new("Research notes and drafts"),
                visibility: "team".to_owned(),
                visibility_picker: PickerState::new(),
                notify: true,
            },
            about: About::default(),
            controls: Controls::default(),
            copy_path: CopyButtonState::new(),
            copy_version: CopyButtonState::new(),
            copy_demo: CopyButtonState::new(),
        }
    }
}

impl Studio {
    pub fn go(&mut self, pane: Pane) {
        self.pane = pane;
        self.general.language_picker.close();
        self.general_menu.close();
    }

    /// Switches density; the sidebar takes the new profile's width.
    pub fn set_profile(&mut self, profile: DensityProfile) {
        self.profile = profile;
        self.sidebar.set_width(profile.metrics().sidebar_w);
    }

    pub fn set_dark(&mut self, dark: bool, tx: &mut Tx) {
        self.dark = Some(dark);
        tx.color_motion(rune::Spring::new(0.35, 0.0));
    }

    pub fn toast(&mut self, toast: Toast, tx: &mut Tx) {
        self.toasts.push(toast, tx);
    }

    pub fn handle_toast_action(&mut self, action_id: &str, tx: &mut Tx) {
        match action_id {
            "undo-permissions" => {
                if let Some(prev) = self.prev_permissions.take() {
                    self.permissions = prev;
                    self.toast(Toast::new("Restored previous permissions"), tx);
                }
            }
            "undo-general" => crate::actions::undo_reset(self, tx),
            "undo-shortcuts" => {
                if let Some(prev) = self.prev_shortcuts.take() {
                    self.shortcuts = prev;
                    self.toast(Toast::new("Restored previous shortcuts"), tx);
                }
            }
            _ => {}
        }
    }

    /// Seeds a 3-card Sonner stack for the `"toasts"` headless scene.
    pub fn seed_sample_toasts(&mut self) {
        let mut tx = Tx::default();
        self.toasts.push(
            Toast::new("Workspace synced")
                .description("12 files verified across devices.")
                .persistent(),
            &mut tx,
        );
        self.toasts.push(
            Toast::warning("Beta channel active")
                .description("Builds arrive a week early.")
                .persistent(),
            &mut tx,
        );
        self.toasts.push(
            Toast::success("All permissions granted")
                .description("Dictation, capture and alerts ready.")
                .action("undo-permissions", "Undo")
                .persistent(),
            &mut tx,
        );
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
                PermissionStatus::Optional | PermissionStatus::Waiting => PermissionStatus::Granted,
                PermissionStatus::Required | PermissionStatus::NeedsRestart => PermissionStatus::Granted,
                PermissionStatus::Granted => PermissionStatus::Required,
            };
        }
    }

    pub fn grant_all(&mut self) {
        self.prev_permissions = Some(self.permissions);
        self.permissions = [PermissionStatus::Granted; 4];
    }

    pub fn reset_permissions(&mut self) {
        self.prev_permissions = Some(self.permissions);
        self.permissions = [PermissionStatus::Required; 4];
    }

    pub fn reset_shortcuts(&mut self) {
        self.prev_shortcuts = Some(self.shortcuts.clone());
        self.shortcuts = Shortcuts::default();
    }

    /// The update row's button: check, then install what the check found.
    pub fn update_action(&mut self, tx: &mut Tx) {
        match &self.about.update {
            UpdateStatus::Available { version } => {
                self.about.version = version.clone();
                self.about.update = UpdateStatus::UpToDate;
                let copy = format!("Installed {}", self.about.version);
                self.toast(Toast::success(copy).description("You're up to date."), tx);
            }
            UpdateStatus::Checking | UpdateStatus::Downloading | UpdateStatus::Disabled { .. } => {}
            UpdateStatus::UpToDate | UpdateStatus::Failed { .. } => {
                let until = tx.clock() + CHECK_SECS;
                self.about.update = UpdateStatus::Checking;
                self.about.check_until = Some(until);
                tx.wake_at(until);
            }
        }
    }

    /// Timers: update check, toast auto-dismiss/pulse, search flash, and copy-button morphs.
    pub fn tick(&mut self, now: f64, tx: &mut Tx) -> bool {
        let mut changed = false;
        if let Some(until) = self.about.check_until
            && now >= until
        {
            self.about.check_until = None;
            self.about.update = UpdateStatus::Available { version: next_version(&self.about.version) };
            tx.animated();
            changed = true;
        }
        changed |= self.toasts.tick(now, tx);
        changed |= self.search.tick(now);
        changed |= self.copy_path.poll(now);
        changed |= self.copy_version.poll(now);
        changed |= self.copy_demo.poll(now);
        changed |= self.controls.delete_confirm.tick(now);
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
