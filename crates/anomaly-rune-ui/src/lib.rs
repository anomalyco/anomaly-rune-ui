//! # anomaly-rune-ui (alpha)
//!
//! Anomaly's own shared UI layer on [Rune](https://github.com/anomalyco/rune): one theme and a
//! cohesive set of components lifted from Hex, Spaceman, Deadbolt, and OpenCode so every Anomaly
//! app draws borders, radii, spacing, keycaps, settings rows, disclosures, callouts, status
//! pills, empty states, toasts, modals, pickers, action menus, the sidebar and the ⌘K palette the
//! same way, lit from one overhead light ([`surface`]) and moving on one motion grammar
//! ([`motion`]).
//!
//! Plain Rust on `rune`, `rune-headless` and `rune-kit`: no token files, no exporters. Git-pinned
//! only and never published; it breaks freely while it settles.
//!
//! Start from a [`Paint`] in the view, then build:
//!
//! ```ignore
//! let p = Paint::from_cx(cx, s.dark, DensityProfile::Utility);
//! let row = SettingsRow::new("login", "Launch at login")
//!     .icon(&icons::POWER)
//!     .switch(s.login, |s: &mut App, on| s.login = on)
//!     .build(p);
//! ```

#![forbid(unsafe_code)]

pub mod about;
pub mod button;
pub mod callout;
pub mod color;
pub mod confirm_button;
pub mod copy;
pub mod decision;
pub mod empty_state;
pub mod fact_row;
pub mod keycaps;
pub mod layout;
pub mod menu;
pub mod modal;
pub mod motion;
pub mod palette;
pub mod permissions;
pub mod picker;
pub mod segmented;
pub mod settings;
pub mod settings_search;
pub mod shortcut_recorder;
pub mod status_pill;
pub mod surface;
pub mod theme;
pub mod toast;
pub mod wizard;

pub use about::ANOMALY_MARK;
pub use about::AboutLink;
pub use about::AboutPane;
pub use about::Channel;
pub use about::UpdateStatus;
pub use about::app_mark;
pub use button::Button;
pub use button::ButtonSize;
pub use button::ButtonTone;
pub use callout::Callout;
pub use color::Cvd;
pub use color::StatusPalette;
pub use confirm_button::ARMED_SECS;
pub use confirm_button::ConfirmButton;
pub use confirm_button::ConfirmState;
pub use copy::COPY_DURATION;
pub use copy::CopyButton;
pub use copy::CopyButtonState;
pub use decision::CandidateOption;
pub use decision::DEFAULT_SETTLE_SECS;
pub use decision::DecisionCard;
pub use decision::SettleEffect;
pub use decision::SettleEvent;
pub use decision::SettleGuard;
pub use decision::SettlePhase;
pub use empty_state::EmptyState;
pub use fact_row::FactRow;
pub use fact_row::MASK;
pub use fact_row::OTP_WARNING_SECS;
pub use fact_row::OtpRow;
pub use fact_row::SECRET_CLEAR_AFTER;
pub use fact_row::SecretRow;
pub use fact_row::format_otp_code;
pub use fact_row::group_chars;
pub use keycaps::Held;
pub use keycaps::KeySize;
pub use keycaps::Material;
pub use keycaps::chord;
pub use keycaps::keycap;
pub use keycaps::keycaps;
pub use keycaps::tray;
pub use keycaps::tray_held;
pub use menu::ActionMenu;
pub use menu::MenuEntry;
pub use menu::MenuItem;
pub use menu::MenuKey;
pub use menu::MenuState;
pub use modal::ModalPanel;
pub use modal::ModalSheet;
pub use modal::ScrimBounds;
pub use modal::field_error;
pub use palette::CommandPalette;
pub use palette::Hit;
pub use palette::PaletteItem;
pub use palette::PaletteKey;
pub use palette::PaletteState;
pub use palette::PaletteStep;
pub use palette::palette_trigger;
pub use permissions::PermissionChecklist;
pub use permissions::PermissionRow;
pub use permissions::PermissionStatus;
pub use picker::Picker;
pub use picker::PickerOption;
pub use picker::PickerState;
pub use picker::PickerStyle;
pub use segmented::Segmented;
pub use settings::DISCLOSURE_FEATHER;
pub use settings::DISCLOSURE_SPRING;
pub use settings::SIDEBAR_MAX;
pub use settings::SIDEBAR_MIN;
pub use settings::SIDEBAR_SPRING;
pub use settings::NavItem;
pub use settings::SettingsCard;
pub use settings::SettingsDisclosure;
pub use settings::SettingsRow;
pub use settings::SettingsSection;
pub use settings::SettingsSelect;
pub use settings::SettingsShell;
pub use settings::ShellStyle;
pub use settings::SidebarState;
pub use settings::caption;
pub use settings::nav_group;
pub use settings::page;
pub use settings_search::FLASH_SECS;
pub use settings_search::SettingEntry;
pub use settings_search::SettingHit;
pub use settings_search::SettingsSearch;
pub use settings_search::SettingsSearchState;
pub use shortcut_recorder::RecorderLayout;
pub use shortcut_recorder::RecorderPhase;
pub use shortcut_recorder::Reserved;
pub use shortcut_recorder::ShortcutRecorder;
pub use shortcut_recorder::ShortcutRecorderState;
pub use shortcut_recorder::problem;
pub use status_pill::PillColors;
pub use status_pill::StatusPill;
pub use surface::SurfaceLevel;
pub use theme::DensityProfile;
pub use theme::HEADER_H;
pub use theme::KEYS;
pub use theme::MODAL;
pub use theme::Metrics;
pub use theme::ModalWidth;
pub use theme::PANEL_INSET;
pub use theme::PANEL_RADIUS;
pub use theme::Paint;
pub use theme::Radii;
pub use theme::ShellLayout;
pub use theme::Tone;
pub use theme::WINDOW;
pub use theme::kit;
pub use toast::DEFAULT_DURATION;
pub use toast::Toast;
pub use toast::ToastAction;
pub use toast::ToastHost;
pub use toast::ToastOverlay;
pub use wizard::DropZone;
pub use wizard::DropZoneColors;
pub use wizard::StepIndicator;
pub use wizard::StepState;
