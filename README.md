# anomaly-rune-ui

> **Alpha, internal.** Git-pinned only and never published to crates.io. APIs break freely
> between revs while the kit settles. Pin a rev; don't depend on a branch.

Anomaly's shared UI layer on [Rune](https://github.com/anomalyco/rune). It takes the pieces
Hex, Spaceman and Deadbolt each built for themselves (settings rows, 3D keycaps, the shortcut
recorder, modals, the ⌘K palette, permission rows, the About pane), unifies them, and gives
them one theme. The result is that every Anomaly app draws borders, radii, spacing and type
the same way.

It's plain Rust on `rune`, `rune-headless` and `rune-kit`, with `rune-theme-opencode` as the
base palette. There are no token files, exporters or code generation.

## Run the showcase

```sh
cargo run -p anomaly-showcase
```

**Anomaly Studio** is a fake desktop utility that puts every component where a real app would:

| Pane | What it shows |
| --- | --- |
| General | Settings cards with icons, switches, liquid Segmented controls, a language Picker, description, status and problem lines, and a header `⋯` ActionMenu (Export, Copy diagnostics, Reset with Undo) |
| Shortcuts | A clickable strip of 3D keycaps that sink on a spring (modifiers latch), and inline and field recorders with real key capture and reserved-chord conflicts |
| Appearance | Surfaces and elevation, radii and borders, the type ramp, status pills and dots, buttons (Delete is a ConfirmButton) and live controls, toasts, callouts, and an EmptyState |
| Permissions | Microphone, Accessibility, Screen Recording and Notifications, each moving Required → Needs restart → Granted |
| Modals | Narrow confirmation, medium form (an empty name says so under its field) and wide reference modals, over a content-inset or full-window scrim |
| About | App mark, a channel StatusPill, version and build, an update check (Up to date → Checking → Update available), and links |

- **⌘K** (Ctrl+K off macOS), or the sidebar's Quick Jump pill, opens the palette from any pane. It
  fuzzy-searches panes, appearance, density, modals and actions; ↑↓ move, ↵ runs, Esc closes.
- **⌘1–⌘6** switch panes; **⇧⌘E** exports settings, as the General menu shows.
- The sidebar's Permissions count is a compact StatusPill.
- **⌘\\** or **⌘B** hides and shows the sidebar; drag the seam beside the panel to resize it.
- The sidebar's foot switches **Light/Dark** and the **density profile** live.
- **Appearance → Shell** (or ⌘K → **Switch shell…**) flips the window between the three `ShellStyle`s live: **Panel** (a floating content panel), **Hairline** (a flush sidebar on one hairline) and **Island** (a floating sidebar island).

Debug builds include Rune's headless tooling, so you can render snapshots without a display:

```sh
cargo build -p anomaly-showcase
./target/debug/anomaly-showcase --list-scenes
./target/debug/anomaly-showcase --snap palette.png --scene palette --settle
```

## Use it in an app

```toml
[dependencies]
anomaly-rune-ui = { git = "https://github.com/anomalyco/anomaly-rune-ui", rev = "<rev>" }
```

Copy the `[patch.crates-io]` table from this repo's root `Cargo.toml`. Rune's vendored winit,
wgpu-hal, naga and AccessKit patches have to match the Rune rev this crate pins.

```rust
use anomaly_rune_ui::{DensityProfile, Paint, SettingsRow, SettingsSection, page};

fn view(s: &State, cx: &mut rune::Cx<State>) -> rune::El {
    let p = Paint::from_cx(cx, s.dark, DensityProfile::Utility);
    let startup = SettingsSection::new("startup", "Startup").row(
        SettingsRow::new("login", "Launch at login")
            .description("Start when you log in.")
            .switch(s.launch_at_login, |s: &mut State, on| s.launch_at_login = on)
            .build(p),
    );
    page(p, "general", [startup.build(p)])
}
```

## Architecture

```
crates/anomaly-rune-ui/src/
  theme.rs             Paint, Metrics, cached Kit, tones, motion tokens on the kit
  theme/profiles.rs    The Utility, Vault and Workspace density profiles
  surface.rs           SurfaceLevel (Panel, Card, Floating, Overlay): one top-lit rim and shadow set,
                       frosted glass for what floats; the header hairline's scroll ramp;
                       control_field and mini_caps, the one mold for fields and miniature keycaps
  motion.rs            SWIFT/SNAP/MENU/SETTLE/DISCLOSURE springs; modal, popover and menu transitions;
                       tactile_press (0.97 on press) and the LEAD/TRAIL edges of a sliding selection
  segmented.rs         Segmented: a radio group whose pill stretches toward a pick and settles whole
  confirm_button.rs    ConfirmButton and ConfirmState: press once to arm, again within 4 s to confirm
  picker.rs            Picker (Inline and Field), its anchored top-lit listbox and keyboard handling
  picker/state.rs      PickerState (open, highlight, type-ahead) and PickerOption
  menu.rs              ActionMenu: an anchored top-lit command menu with shortcuts, checks, danger items
  menu/state.rs        MenuState, MenuItem, MenuEntry, MenuKey
  status_pill.rs       StatusPill: a short word or count in a tone, with an optional dot
  empty_state.rs       EmptyState: emblem, title, one line, an action and a keycap hint
  color.rs             Status inks, washes and signals; WCAG, Stevens Φ and CVD maths
  layout.rs            ShellLayout breakpoints read from the layout tree
  callout.rs           Callout: a quiet tinted status note on the card edge
  settings.rs          SettingsRow / Card / Section, page, caption
  settings/shell.rs    Responsive SettingsShell (<800pt topbar), scroll_body
  settings/shell_style.rs  ShellStyle: Panel, Hairline and Island frames, their insets and paint
  settings/nav.rs      NavItem (dressed per ShellStyle) and nav_group
  settings/sidebar.rs  SidebarState, the seam's resize handle and the floating sidebar toggle
  settings/controls.rs SettingsSelect (over rune_kit::Select), SettingsDisclosure (0.20s fold)
  settings_search.rs   Inline Settings search with fuzzy highlights and 1.2s jump-to-row flash
  toast.rs             Sonner-style ToastHost & ToastOverlay (hover-spread, pause, pulse, actions)
  copy.rs              CopyButton with 1.2s spring checkmark morph over rune_kit::CopyButtonState
  keycaps.rs           3D keycaps, trays and chords
  shortcut_recorder.rs Inline and field recorders over rune-headless's capture state
  modal.rs             ModalPanel (dialog/alertdialog + focus shield), ModalSheet, ScrimBounds,
                       field_error (a field's inline error, folded open under it)
  palette.rs           ⌘K CommandPalette (Combobox ARIA, drill-down breadcrumbs, palette_trigger)
  palette/state.rs     PaletteState, PaletteItem, PaletteStep, PaletteKey
  palette/rank.rs      Tiered fuzzy ranker with word-boundary DP subsequence alignment
  permissions.rs       PermissionStatus, PermissionRow, PermissionChecklist
  about.rs             AboutPane, UpdateStatus, Channel, app_mark
apps/showcase/         Anomaly Studio (binary `anomaly-showcase`)
```

**Paint** is the one value a view passes around. It holds the `rune_kit::Kit`, the profile's
`Metrics`, the hairline width for the display scale, and the role fonts and colours (`p.text()`,
`p.muted()`, `p.row_title()`, `p.meta()`, `p.tone(Tone::Success)`, …). Components take `Paint`
rather than a raw `Kit`, so a density or appearance change reaches every one of them.

**The kit** is `rune_theme_opencode::kit(dark)` with Anomaly's overrides applied in Rust: calm
status colours, a steel-blue accent shared by on switches and checked checkboxes, the profile's
radii and segment padding, label-sized segments, and Escape closing popovers wherever focus is. It's built once per (appearance, profile, colour space) and cached in a static.

**Light.** Every raised surface is lit from above: a half-point rim brighter along its top edge
than its bottom, a faint catch-light inside the top edge in dark, and shadows that lengthen
with height. `surface::apply(el, p, SurfaceLevel::Card, radius)` draws it; the panel, cards,
pickers and callouts all use it. Floating and overlay surfaces are frosted glass: the window
behind is blurred under a dense tint, so words on them keep full contrast. A pane's header
grows a hairline only once its body scrolls under it.

**Motion.** Springs never bounce, and exits run 20–27% faster than entrances. Popovers scale
from the corner facing their trigger and glide out 4 pt. Context menus open in the frame they're
asked for, and ⌘K has no motion at all. Pressed controls sink to 0.97 (`motion::tactile_press`) and spring back. A
Segmented control's pill leads with one edge and trails with the other, so it stretches toward
a pick; keys land it in the same frame. Under Reduce Motion everything becomes a 0.15 s fade.

**Asking and answering.** `ConfirmButton` asks once, in place, before an everyday destructive
action: the first press arms it ("Delete" rolls to "Confirm delete?"), a second within 4 s
confirms, and it relaxes on its own. The host ticks its `ConfirmState` from `poll`, so an idle
window draws nothing. `field_error(p, key, message)` folds a calm danger line open under a
field instead of shaking the sheet. The showcase window calls `Cx::keyboard_focus_only`, so a
click never flashes a focus ring while Tab always draws one.

**Colour.** The neutrals are OpenCode's exactly. Each status role has three materials: an ink
for words and line icons, an 8% wash and 20% rim of its signal over the card for callouts and
status pills, and a higher-chroma signal for 7–8 pt dots. The tests hold every neutral and status pair
to both WCAG 2.1 and a polarity-aware Stevens contrast floor, and keep Ok, Warn and Danger at
least ΔE_OK 0.045 apart under simulated deuteranopia and protanopia.

**The shell** matches OpenCode's window: an 8-point inset on all four sides of a 10-point panel
with a 0.5-point ring over two soft drops, a 48-point header on the traffic lights' centre line,
and a sidebar that resizes from the seam and collapses on one spring while its toggle rides to
the spot past the traffic lights.

**Density profiles** come from the apps that proved them:

| Profile | From | Gutter | Row | Sidebar | Radii xs/sm/md/lg/xl |
| --- | --- | --- | --- | --- | --- |
| Utility | Hex, Spaceman | 32 | 48 | 220 | 2/4/6/8/10 |
| Vault | Deadbolt | 28 | 40 | 208 | 2/5/7/10/14 |
| Workspace | larger windows | 40 | 52 | 236 | 2/5/7/10/12 |

Their invariants (ascending radii, compact < plain < described row heights, a medium modal
clearing the sidebar at the smallest window, a key tray fitting a row) are
checked at compile time with `const _: () = assert!(..)`, and the unit tests cover the rest.

**Behaviour with modes** is a state machine with explicit phases, not loose booleans. The shortcut
recorder reuses `rune_headless::ShortcutRecorderState` and adds an Idle/Listening/Refused phase
and reserved chords. The palette's state owns its query, highlighted row and recent commands, and
returns a `PaletteKey` from each key event, which the caller acts on.

## Develop

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

Library rules: `#![forbid(unsafe_code)]`, no `unwrap` or `expect` outside tests, every source
file under 600 lines, tests in sibling `*_tests.rs` files, and curated re-exports in `lib.rs`.
