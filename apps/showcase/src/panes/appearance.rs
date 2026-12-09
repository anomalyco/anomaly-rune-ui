//! Appearance: surfaces and elevation, borders and radii, the type ramp, status colours,
//! buttons, callouts, and interactive Sonner toast + copy micro-interaction triggers.

use anomaly_rune_ui::{Callout, CopyButton, Paint, SettingsRow, SettingsSection, Toast, Tone, page};
use rune::{Color, El, Shadow, TextStyle, Tx, col, el, row, text};
use rune_kit::{Badge, BadgeVariant, Button, ButtonVariant, ControlSize};

use crate::state::Studio;

pub fn render(s: &Studio, p: Paint) -> El {
    page(p, "appearance", [surfaces(p), borders(p), typography(p), status(p), actions(s, p)])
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

/// `shadows` from the kit's elevation, then a half-point rim inside the edge in `rim`.
fn raise(p: Paint, surface: El, shadows: &[Shadow], rim: Color) -> El {
    let mut surface = surface;
    for shadow in p.k.shadow_layers(shadows) {
        surface = surface.box_shadow(shadow);
    }
    surface.box_shadow(Shadow { spread: 0.5, color: rim, inset: true, ..Shadow::default() })
}

/// Four steps up from the window. Each step lifts its surface's tone (in dark), its shadow and
/// its rim together, so the steps read apart in both appearances; the window itself is drawn
/// as a dashed outline of the fill it is.
fn surfaces(p: Paint) -> El {
    let k = p.k;
    let c = &k.c;
    let e = &k.elevation;
    // In dark a higher surface is lighter; in light every surface is paper and only its
    // shadow and rim say how high it sits.
    let (floating_fill, overlay_fill) = if k.dark { (c.layer_01, c.layer_02) } else { (c.bg_base, c.bg_base) };
    let rim = |dark: f32, light: f32| if k.dark { k.light(dark) } else { k.dark_a(light) };
    let window = col().fill(c.bg_deep).border(p.hair.max(0.5), c.border_strong).border_dash(4.0, 3.0);
    let card = raise(p, col().fill(c.bg_base), &e.raised, rim(0.06, 0.05));
    let floating = raise(p, col().fill(floating_fill), &e.floating, rim(0.09, 0.07));
    let overlay = raise(p, col().fill(overlay_fill), &e.overlay, rim(0.13, 0.08))
        .box_shadow(Shadow { y: 16.0, blur: 40.0, color: k.dark_a(if k.dark { 0.45 } else { 0.10 }), ..Shadow::default() });
    let overlay = if k.dark {
        overlay.box_shadow(Shadow { y: 0.5, color: k.light(0.07), inset: true, ..Shadow::default() })
    } else {
        overlay
    };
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
            .items_center()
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
                    .gap(4.0)
                    .center_y()
                    .child(text(name.to_owned()).font(p.tag()).color(p.text()))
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
    let badges = row()
        .key("badges")
        .gap(8.0)
        .center_y()
        .flex_wrap()
        .child(Badge::new("Neutral").build(p.k))
        .child(Badge::new("Accent").variant(BadgeVariant::Accent).build(p.k))
        .child(Badge::new("Success").variant(BadgeVariant::Success).build(p.k))
        .child(Badge::new("Warning").variant(BadgeVariant::Warning).build(p.k))
        .child(Badge::new("Danger").variant(BadgeVariant::Danger).build(p.k));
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
        .row(SettingsRow::new("badges-row", "Badges").control(badges).build(p))
        .row(SettingsRow::new("dots-row", "Status dots").control(dots).build(p))
        .row(SettingsRow::new("lines-row", "Status lines").status("Synced 2 minutes ago", Tone::Success).build(p))
        .row(SettingsRow::new("problem-row", "Problem lines").problem("The folder can't be reached.").build(p))
        .build(p)
}

fn actions(s: &Studio, p: Paint) -> El {
    let button = |key: &str, label: &str, variant: ButtonVariant, disabled: bool| {
        Button::new(label)
            .variant(variant)
            .control_size(ControlSize::Large)
            .disabled(disabled)
            .build(p.k)
            .key(key.to_owned())
    };
    let buttons = row()
        .key("buttons")
        .w_full()
        .px(p.m.row_px)
        .py(14.0)
        .gap(8.0)
        .center_y()
        .flex_wrap()
        .child(button("button-contrast", "Save", ButtonVariant::Contrast, false))
        .child(button("button-neutral", "Cancel", ButtonVariant::Neutral, false))
        .child(button("button-ghost", "Customize…", ButtonVariant::GhostMuted, false))
        .child(button("button-danger", "Delete", ButtonVariant::Danger, false))
        .child(button("button-disabled", "Disabled", ButtonVariant::Neutral, true));

    let toast_triggers = row()
        .key("toast-triggers")
        .gap(8.0)
        .center_y()
        .flex_wrap()
        .child(
            Button::new("Success")
                .variant(ButtonVariant::Neutral)
                .control_size(ControlSize::Small)
                .on_press_tx(|s: &mut Studio, tx: &mut Tx| {
                    s.toast(
                        Toast::success("Workspace synced")
                            .key("demo-sync")
                            .description("Click again to pulse in place."),
                        tx,
                    );
                })
                .build(p.k)
                .key("toast-success"),
        )
        .child(
            Button::new("Warning")
                .variant(ButtonVariant::Neutral)
                .control_size(ControlSize::Small)
                .on_press_tx(|s: &mut Studio, tx: &mut Tx| {
                    s.toast(Toast::warning("Offline mode").description("Edits queue locally."), tx);
                })
                .build(p.k)
                .key("toast-warning"),
        )
        .child(
            Button::new("Danger")
                .variant(ButtonVariant::Neutral)
                .control_size(ControlSize::Small)
                .on_press_tx(|s: &mut Studio, tx: &mut Tx| {
                    s.toast(Toast::danger("Upload failed").description("Check your connection."), tx);
                })
                .build(p.k)
                .key("toast-danger"),
        );

    let copy_token = CopyButton::new(
        "copy-token",
        "anomaly-rune-ui 0.0.1",
        &s.copy_demo,
        |s: &mut Studio| &mut s.copy_demo,
    )
    .label("Copy token")
    .copied_label("Copied")
    .show_label(true)
    .build(p);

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

    SettingsSection::new("actions", "Buttons, toasts and callouts")
        .row(buttons)
        .row(
            SettingsRow::new("toasts-row", "Sonner toast stack")
                .description("Hover the stack to expand and pause timers.")
                .control(toast_triggers)
                .build(p),
        )
        .row(
            SettingsRow::new("copy-row", "Copy micro-interaction")
                .description("1.2s spring morph to a success checkmark.")
                .control(copy_token)
                .build(p),
        )
        .below(callouts)
        .build(p)
}
