//! Appearance: the window's shell, surfaces and elevation, borders and radii, the type ramp, status pills and dots,
//! every button and live control, the toasts, copy morph and callouts that answer an action, and
//! the empty state a list shows before it has anything in it.

use anomaly_rune_ui::copy::LABEL_TRAIL;
use anomaly_rune_ui::surface::{self, SurfaceLevel};
use anomaly_rune_ui::{
    Button, ButtonSize, ButtonTone, Callout, ConfirmButton, CopyButton, EmptyState, Paint, Segmented, SettingsRow,
    SettingsSection, ShellStyle, StatusPill, Toast, Tone, page,
};
use rune::{Color, El, TextStyle, Tx, col, el, row, text};
use rune_kit::{Checkbox, Slider};
use rune_theme_opencode::icons;

use crate::state::{PRIMARY, SCALE_RANGE, SEGMENTS, Studio};

pub fn render(s: &Studio, p: Paint) -> El {
    page(
        p,
        "appearance",
        [shell(s, p), surfaces(p), borders(p), typography(p), status(p), controls(s, p), feedback(s, p), empty_state(p)],
    )
}

/// The shell switch: the same three frames ⌘K's "Switch shell…" offers, applied at once.
fn shell(s: &Studio, p: Paint) -> El {
    let labels = ShellStyle::ALL.map(ShellStyle::label);
    let switch = Segmented::new("shell-switch", &labels, Some(s.shell.index()))
        .label("Shell")
        .fit()
        .on_pick(|s: &mut Studio, index, tx: &mut Tx| {
            // The frame swaps in one frame: springing between layouts only drags the page.
            tx.instant();
            s.shell = ShellStyle::from_index(index);
        })
        .build(p);
    let row = SettingsRow::new("shell-row", "Shell")
        .description("A floating panel, a flush sidebar on a hairline, or a floating sidebar island.")
        .control(switch);
    SettingsSection::new("window", "Window").row(row.build(p)).build(p)
}

/// One elevation step: a step chip top right, its name and token bottom left.
fn tile(p: Paint, key: &str, step: u8, name: &str, token: &str, surface: El) -> El {
    let chip = el()
        .key("step")
        .h(18.0)
        .px(6.0)
        .center()
        .radius(9.0)
        .border(p.hair.max(0.5), p.k.c.border_base)
        .child(text(format!("Level {step}")).font(p.tabular(p.meta())).color(p.faint()));
    surface
        .key(key.to_owned())
        .grow(1.0)
        .w(0.0)
        .h(104.0)
        .padding(12.0)
        .justify_between()
        .radius(p.m.radii.lg)
        .continuous_corners()
        .child(row().key("head").w_full().justify_end().child(chip))
        .child(
            col()
                .key("copy")
                .gap(2.0)
                .child(text(name.to_owned()).key("name").font(p.strong()).color(p.text()))
                .child(text(token.to_owned()).key("token").font(p.mono()).color(p.faint())),
        )
}

/// Four steps up from the window, all lit from one overhead light: each step brightens its
/// top-lit rim, lifts its tone (in dark) and lengthens its shadow together, so the steps read
/// apart in both appearances; the window itself is drawn as a dashed outline of the fill it is.
fn surfaces(p: Paint) -> El {
    let c = &p.k.c;
    let r = p.m.radii.lg;
    let window = col().fill(c.bg_deep).border(p.hair.max(0.5), c.border_strong).border_dash(4.0, 3.0);
    let card = surface::apply(col(), p, SurfaceLevel::Card, r);
    let floating = surface::apply(col(), p, SurfaceLevel::Floating, r);
    let overlay = surface::apply(col(), p, SurfaceLevel::Overlay, r);
    let tiles = row()
        .key("tiles")
        .w_full()
        .padding(p.m.row_px)
        .pb(p.m.row_px + 8.0)
        .gap(12.0)
        .fill(c.bg_deep)
        .child(tile(p, "tile-window", 0, "Window", "bg_deep", window))
        .child(tile(p, "tile-card", 1, "Card", "raised", card))
        .child(tile(p, "tile-floating", 2, "Floating", "floating", floating))
        .child(tile(p, "tile-overlay", 3, "Overlay", "overlay", overlay));
    SettingsSection::new("surfaces", "Surfaces").caption("On the window's deepest fill").row(tiles).build(p)
}

fn borders(p: Paint) -> El {
    let c = &p.k.c;
    let r = p.m.radii;
    // A swatch sits a step above the card so its corner and hairline both show.
    let swatch = if p.dark() { c.layer_01 } else { c.layer_02 };
    let radius = |name: &str, value: f32| {
        col()
            .key(format!("radius-{name}"))
            .grow(1.0)
            .w(0.0)
            .gap(8.0)
            .child(
                el().key("swatch")
                    .w_full()
                    .h(56.0)
                    .radius(value)
                    .continuous_corners()
                    .fill(swatch)
                    .border(p.hair.max(0.5), c.border_strong),
            )
            .child(
                row()
                    .key("label")
                    .gap(6.0)
                    .center_y()
                    .child(text(name.to_owned()).font(p.mono()).color(p.muted()))
                    .child(text(format!("{value}")).font(p.tabular(p.meta())).color(p.faint())),
            )
    };
    let line = |name: &str, color: Color| {
        col()
            .key(format!("border-{name}"))
            .gap(8.0)
            .grow(1.0)
            .w(0.0)
            .child(el().key("swatch").w_full().h(48.0).radius(r.md).continuous_corners().border(1.0, color))
            .child(text(name.to_owned()).key("label").font(p.mono()).color(p.muted()))
    };
    let radii = row()
        .key("radii")
        .w_full()
        .px(p.m.row_px)
        .py(16.0)
        .gap(12.0)
        .child(radius("xs", r.xs))
        .child(radius("sm", r.sm))
        .child(radius("md", r.md))
        .child(radius("lg", r.lg))
        .child(radius("xl", r.xl));
    let lines = row()
        .key("lines")
        .w_full()
        .px(p.m.row_px)
        .py(16.0)
        .gap(12.0)
        .child(line("border_muted", c.border_muted))
        .child(line("border_base", c.border_base))
        .child(line("border_strong", c.border_strong))
        .child(line("border_focus", c.border_focus));
    SettingsSection::new("borders", "Radii and borders")
        .caption(format!("{} profile · {:.1} pt hairline", p.profile.label(), p.hair))
        .row(radii)
        .row(lines)
        .build(p)
}
fn typography(p: Paint) -> El {
    let sample = |key: &str, role: &str, style: TextStyle, color: Color, copy: &str| {
        let spec = format!("{role} · {}/{}/{}", style.size, style.weight, style.line_height);
        SettingsRow::new(key.to_owned(), spec)
            .control(text(copy.to_owned()).key("sample").font(style).color(color).truncate())
            .build(p)
    };
    SettingsSection::new("type", "Type")
        .rows([
            sample("type-headline", "Headline", p.headline(), p.text(), "Quarterly review"),
            sample("type-display", "Display", p.display(), p.text(), "Atlas workspace"),
            sample("type-title", "Title", p.title(), p.text(), "Pane and modal titles"),
            sample("type-label", "Label", p.label(), p.muted(), "Section labels"),
            sample("type-row", "Row", p.row_title(), p.text(), "Row titles and menus"),
            sample("type-description", "Description", p.description(), p.muted(), "What a setting does"),
            sample("type-meta", "Meta", p.meta(), p.faint(), "Captions and stamps"),
            sample("type-mono", "Mono", p.mono(), p.text(), "anomaly-rune-ui 0.0.1"),
        ])
        .build(p)
}

fn status(p: Paint) -> El {
    let pill = |key: &str, label: &str, tone: Tone, dot: bool| StatusPill::new(label).key(key).tone(tone).dot(dot).build(p);
    let pills = row()
        .key("pills")
        .gap(6.0)
        .center_y()
        .flex_wrap()
        .child(pill("pill-connected", "Connected", Tone::Success, true))
        .child(pill("pill-syncing", "Syncing", Tone::Accent, true))
        .child(pill("pill-required", "Required", Tone::Warning, true))
        .child(pill("pill-offline", "Offline", Tone::Danger, true))
        .child(pill("pill-beta", "Beta", Tone::Muted, false));
    let dot = |key: &str, tone: Tone, copy: &str| {
        row()
            .key(key.to_owned())
            .gap(6.0)
            .center_y()
            .child(p.dot(tone))
            .child(text(copy.to_owned()).font(p.tag()).color(p.tone(tone)))
    };
    let dots = row()
        .key("dots")
        .gap(14.0)
        .center_y()
        .flex_wrap()
        .child(dot("dot-success", Tone::Success, "Connected"))
        .child(dot("dot-warning", Tone::Warning, "Waiting"))
        .child(dot("dot-danger", Tone::Danger, "Failed"))
        .child(
            row()
                .key("dot-live")
                .gap(6.0)
                .center_y()
                .child(p.pulsing_dot(Tone::Accent))
                .child(text("Live").font(p.tag()).color(p.accent())),
        );
    SettingsSection::new("status", "Status")
        .row(SettingsRow::new("pills-row", "Status pills").control(pills).build(p))
        .row(SettingsRow::new("dots-row", "Status dots").control(dots).build(p))
        .row(SettingsRow::new("lines-row", "Status lines").status("Synced 2 minutes ago", Tone::Success).build(p))
        .row(SettingsRow::new("problem-row", "Problem lines").problem("The folder can't be reached.").build(p))
        .build(p)
}

/// Every push button side by side, then the live controls on the same right rail. Delete asks
/// once, in place, before it acts.
fn controls(s: &Studio, p: Paint) -> El {
    let c = &s.controls;
    let button = |key: &str, label: &str, tone: ButtonTone, disabled: bool| {
        Button::new(label).tone(tone).disabled(disabled).key(key).build(p)
    };
    let delete = ConfirmButton::new("button-delete", "Delete", c.delete_confirm, |s: &mut Studio| {
        &mut s.controls.delete_confirm
    })
    .danger_at_rest(true)
    .on_confirm(|s: &mut Studio, tx: &mut Tx| s.toast(Toast::new("Item deleted"), tx))
    .build(p);
    let buttons = row()
        .key("buttons")
        .w_full()
        .px(p.m.row_px)
        .py(p.m.row_py + 6.0)
        .gap(8.0)
        .center_y()
        .flex_wrap()
        .child(button("button-contrast", "Save", ButtonTone::Primary, false))
        .child(button("button-neutral", "Cancel", ButtonTone::Neutral, false))
        .child(button("button-ghost", "Customize…", ButtonTone::GhostMuted, false))
        .child(delete)
        .child(button("button-disabled", "Disabled", ButtonTone::Neutral, true));

    let segmented = Segmented::new("control-segmented", &SEGMENTS, Some(c.segment))
        .label("Segmented control")
        .on_pick(|s: &mut Studio, index, _: &mut Tx| s.controls.segment = index)
        .build(p);
    // One segment off with a tooltip saying why, and the whole control off: both keep their
    // value lit at half light, and the arrows and Tab step over what can't be picked.
    let partial = Segmented::new("control-segmented-partial", &SEGMENTS, Some(c.partial))
        .label("Segmented control, one segment off")
        .segment_disabled(0, true)
        .segment_help(0, "Not in this density")
        .on_pick(|s: &mut Studio, index, _: &mut Tx| s.controls.partial = index)
        .build(p);
    let disabled =
        Segmented::new("control-segmented-disabled", &SEGMENTS, Some(1)).label("Disabled segmented control").disabled(true).build(p);
    let percent = format!("{:.0}%", c.scale);
    let slider = row()
        .key("control-slider")
        .gap(10.0)
        .center_y()
        // A fixed, right-aligned slot: the slider holds still as the number changes width.
        .child(
            row()
                .key("value")
                .w(36.0)
                .justify_end()
                .child(text(percent.clone()).font(p.tabular(p.meta())).color(p.muted()))
                .a11y_hidden(),
        )
        .child(
            Slider::new("scale-slider", c.scale)
                .range(SCALE_RANGE)
                .step(5.0)
                .label("Slider")
                .hide_label()
                .value_text(percent)
                .width(160.0)
                .on_change(|s: &mut Studio, value, _| s.controls.scale = value)
                .build(p.k),
        );
    // Unlabelled, so the box itself ends on the rail (a hidden label still leaves its gap); the
    // row's title names it.
    let checkbox = Checkbox::new(c.checked)
        .on_toggle(|s: &mut Studio| s.controls.checked = !s.controls.checked)
        .build(p.k)
        .label("Checkbox")
        .key("control-checkbox");

    SettingsSection::new("controls", "Controls")
        .row(buttons)
        .row(
            SettingsRow::new("control-switch", "Switch")
                .switch(c.switch, |s: &mut Studio, on| s.controls.switch = on)
                .build(p),
        )
        .row(SettingsRow::new("segmented-row", "Segmented control").control(segmented).build(p))
        .row(
            SettingsRow::new("segmented-partial-row", "Segmented, one off")
                .description("Compact is off, with a tooltip that says why. The arrows step over it.")
                .control(partial)
                .build(p),
        )
        .row(
            SettingsRow::new("segmented-disabled-row", "Segmented, disabled")
                .description("Keeps its value at half light. Tab and the pointer skip it.")
                .control(disabled)
                .build(p),
        )
        .row(SettingsRow::new("slider-row", "Slider").control(slider).build(p))
        .row(SettingsRow::new("checkbox-row", "Checkbox").control(checkbox).build(p))
        .build(p)
}

/// Toasts, the copy morph and the four callouts: everything that answers an action.
fn feedback(s: &Studio, p: Paint) -> El {
    let trigger = |key: &str, label: &str, toast: fn() -> Toast| {
        Button::new(label)
            .size(ButtonSize::Small)
            .key(key)
            .on_press_tx(move |s: &mut Studio, tx: &mut Tx| s.toast(toast(), tx))
            .build(p)
    };
    let toast_triggers = row()
        .key("toast-triggers")
        .gap(8.0)
        .center_y()
        .flex_wrap()
        .child(trigger("toast-success", "Success", || {
            Toast::success("Workspace synced").key("demo-sync").description("Click again to pulse in place.")
        }))
        .child(trigger("toast-warning", "Warning", || {
            Toast::warning("Offline mode").description("Edits queue locally.")
        }))
        .child(trigger("toast-danger", "Danger", || {
            Toast::danger("Upload failed").description("Check your connection.")
        }));

    let copy_token = CopyButton::new(
        "copy-token",
        "anomaly-rune-ui 0.0.1",
        &s.copy_demo,
        |s: &mut Studio| &mut s.copy_demo,
    )
    .label("Copy token")
    .copied_label("Copied")
    .show_label(true)
    .build(p)
    // Its label ends on the rail; only the hover fill reaches past it.
    .mr(-LABEL_TRAIL);

    let callouts = col()
        .key("callouts")
        .gap(8.0)
        .child(Callout::info("callout-info", "Sync is catching up").description("12 files are still uploading.").build(p))
        .child(
            Callout::warning("callout-warning", "Beta channel")
                .description("Builds arrive a week or two early and may be rough.")
                .build(p),
        )
        .child(
            Callout::success("callout-success", "All set")
                .description("Every permission Anomaly Studio needs is granted.")
                .build(p),
        )
        .child(
            Callout::danger("callout-danger", "Can't reach the vault")
                .description("Check your connection and try again.")
                .build(p),
        );

    SettingsSection::new("feedback", "Toasts and callouts")
        .row(
            SettingsRow::new("toasts-row", "Toasts")
                .description("Hover the stack to spread it and pause timers.")
                .control(toast_triggers)
                .build(p),
        )
        .row(
            SettingsRow::new("copy-row", "Copy button")
                .description("Turns into a checkmark, then back.")
                .control(copy_token)
                .build(p),
        )
        .below(callouts)
        .build(p)
}

/// A list before its first item: what will appear, and the one way to start.
fn empty_state(p: Paint) -> El {
    let create = Button::new("New workspace")
        .size(ButtonSize::Small)
        .key("empty-create")
        .on_press_tx(|s: &mut Studio, tx: &mut Tx| s.toast(Toast::new("Would create a workspace"), tx))
        .build(p);
    let empty = EmptyState::new("empty-workspaces", &icons::FOLDER, "No saved workspaces yet")
        .description("Save a window's layout to come back to it later.")
        .action(create)
        .hint(&[PRIMARY, "N"])
        .build(p);
    SettingsSection::new("empty", "Empty state").row(empty).build(p)
}
