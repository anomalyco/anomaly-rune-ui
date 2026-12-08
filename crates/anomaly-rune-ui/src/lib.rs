//! # anomaly-rune-ui (alpha)
//!
//! Anomaly's own shared UI layer on [Rune](https://github.com/anomalyco/rune): one theme and a
//! handful of components lifted from the apps that proved them (Hex, Spaceman, Deadbolt) and
//! unified so every Anomaly app draws borders, radii, spacing, keycaps, settings rows, modals and
//! the ⌘K palette the same way.
//!
//! Plain Rust on `rune`, `rune-headless` and `rune-kit`: no token files, no exporters. Git-pinned
//! only and never published; it breaks freely while it settles.
//!
//! Start from a [`Paint`] in the view, then build:
//!
//! ```ignore
//! let p = Paint::new(dark, DensityProfile::Utility, cx.env().scale);
//! let row = SettingsRow::new("login", "Launch at login").icon(&icons::POWER).switch(p, on).build(p);
//! ```

#![forbid(unsafe_code)]

pub mod about;
pub mod keycaps;
pub mod modal;
pub mod palette;
pub mod permissions;
pub mod settings;
pub mod shortcut_recorder;
pub mod theme;

pub use about::ANOMALY_MARK;
pub use about::AboutLink;
pub use about::AboutPane;
pub use about::Channel;
pub use about::UpdateStatus;
pub use about::app_mark;
pub use keycaps::Held;
pub use keycaps::KeySize;
pub use keycaps::Material;
pub use keycaps::chord;
pub use keycaps::keycap;
pub use keycaps::keycaps;
pub use keycaps::tray;
pub use keycaps::tray_held;
pub use modal::ModalPanel;
pub use modal::ScrimBounds;
pub use modal::modal_sheet;
pub use palette::CommandPalette;
pub use palette::Hit;
pub use palette::PaletteItem;
pub use palette::PaletteKey;
pub use palette::PaletteState;
pub use palette::palette_trigger;
pub use permissions::PermissionChecklist;
pub use permissions::PermissionRow;
pub use permissions::PermissionStatus;
pub use settings::NavItem;
pub use settings::SettingsCard;
pub use settings::SettingsRow;
pub use settings::SettingsSection;
pub use settings::SettingsShell;
pub use settings::caption;
pub use settings::nav_group;
pub use settings::page;
pub use settings::select;
pub use shortcut_recorder::RecorderLayout;
pub use shortcut_recorder::RecorderPhase;
pub use shortcut_recorder::Reserved;
pub use shortcut_recorder::ShortcutRecorder;
pub use shortcut_recorder::ShortcutRecorderState;
pub use theme::DensityProfile;
pub use theme::KEYS;
pub use theme::MODAL;
pub use theme::Metrics;
pub use theme::ModalWidth;
pub use theme::Paint;
pub use theme::Radii;
pub use theme::Tone;
pub use theme::WINDOW;
pub use theme::kit;
