//! Shortcuts: a keyboard-accessible strip of 3D keys that sink under pointer or keyboard
//! activation (modifiers latch), and working recorders in both layouts with cached reserved chords.

use std::sync::OnceLock;

use anomaly_rune_ui::keycaps::tray_empty;
use anomaly_rune_ui::{
    Held, KEYS, KeySize, Paint, Reserved, SettingsRow, SettingsSection, ShortcutRecorder, keycap, page, tray, tray_held,
};
use rune::{Drag, El, Phase, Tx, row};

use crate::state::{CAPTURE, DICTATION, STRIP, Studio, VAULT};

/// A space bar three keys wide, and a return key half again as wide as a letter, as on a
/// keyboard's bottom row.
const STRIP_SIZE: KeySize = KeySize::Large;
const SPACE_W: f32 = 3.0 * STRIP_SIZE.min_width() + 2.0 * KEYS.gap;
const RETURN_W: f32 = 1.5 * STRIP_SIZE.min_width();

pub fn render(s: &Studio, p: Paint) -> El {
    let hi = |key: &str| s.search.is_highlighted(key);
    let keyboard = SettingsSection::new("keyboard", "Keyboard").caption("Click or hold a key").row(strip(s, p)).row(
        SettingsRow::new("latched", "Current chord")
            .description("Modifiers stay down until you click them again.")
            .control(latched(s, p))
            .build(p),
    );

    let k = &s.shortcuts;
    let dictation =
        ShortcutRecorder::new("dictation-recorder", &k.dictation, |s: &mut Studio| &mut s.shortcuts.dictation)
            .label("Toggle dictation")
            .reserved(reserved(s, 0))
            .reset_to_spec(DICTATION)
            .on_change(|_, _, _| Ok(()))
            .build(p);
    let capture = ShortcutRecorder::new("capture-recorder", &k.capture, |s: &mut Studio| &mut s.shortcuts.capture)
        .label("Capture screenshot")
        .reserved(reserved(s, 1))
        .reset_to_spec(CAPTURE)
        .clearable(true)
        .on_change(|_, _, _| Ok(()))
        .build(p);
    let global = SettingsSection::new("global", "Global shortcuts")
        .caption(if cfg!(target_os = "macos") { "Try ⌘K for a conflict" } else { "Try Ctrl+K for a conflict" })
        .row(
            SettingsRow::new("dictation", "Toggle dictation")
                .icon(&rune_theme_opencode::icons::WAVEFORM)
                .highlighted(hi("dictation"))
                .description_or_problem(&k.dictation, "Works in every app.")
                .control(dictation)
                .build(p),
        )
        .row(
            SettingsRow::new("capture", "Capture screenshot")
                .icon(&rune_theme_opencode::icons::PHOTO)
                .highlighted(hi("capture"))
                .description_or_problem(&k.capture, "Saves to ~/Anomaly/Shots.")
                .control(capture)
                .build(p),
        );

    let vault = ShortcutRecorder::new("vault-recorder", &k.vault, |s: &mut Studio| &mut s.shortcuts.vault)
        .field(220.0)
        .label("Open vault")
        .reserved(reserved(s, 2))
        .reset_to_spec(VAULT)
        .on_change(|_, _, _| Ok(()))
        .build(p);
    let field = SettingsSection::new("field", "Field layout").row(
        SettingsRow::new("vault", "Open vault")
            .icon(&rune_theme_opencode::icons::LOCK)
            .highlighted(hi("vault"))
            .description("Works even when the vault is locked.")
            .control(vault)
            .build(p),
    );

    page(p, "shortcuts", [keyboard.build(p), global.build(p), field.build(p)])
}

/// System/app reserved chords parsed once and cloned cheaply per recorder.
fn static_reserved() -> &'static Reserved {
    static BASE: OnceLock<Reserved> = OnceLock::new();
    BASE.get_or_init(|| {
        Reserved::new()
            .with_spec("mod+k", "Quick Jump")
            .with_spec("mod+shift+4", "macOS screenshots")
            .with_spec("mod+shift+3", "macOS screenshots")
            .with_spec("mod+space", "Spotlight")
            .with_spec("mod+comma", "Settings")
    })
}

/// System/app chords plus the other recorders' live shortcuts.
fn reserved(s: &Studio, except: usize) -> Reserved {
    let mut reserved = static_reserved().clone();
    let k = &s.shortcuts;
    let owners = [(&k.dictation, "Toggle dictation"), (&k.capture, "Capture screenshot"), (&k.vault, "Open vault")];
    for (index, (state, owner)) in owners.into_iter().enumerate() {
        if index != except {
            reserved = reserved.with_state(state, owner);
        }
    }
    reserved
}

fn down(s: &Studio, index: usize) -> bool {
    let k = &s.shortcuts;
    k.held == Some(index) || k.latched.get(index).copied().unwrap_or(false)
}

fn strip(s: &Studio, p: Paint) -> El {
    let keys = STRIP.iter().enumerate().map(|(index, key)| {
        let cap = keycap(p, format!("strip-{}", key.id), key.legend, STRIP_SIZE, down(s, index))
            .radius(STRIP_SIZE.cap_radius())
            .role("button")
            .focusable(true)
            .focus_ring(2.0, 1.0, p.k.c.border_focus)
            .on_press(move |s: &mut Studio| toggle_strip(s, index))
            .on_drag(move |s: &mut Studio, d: &mut Drag, _: &mut Tx| press(s, index, d.phase));
        match key.id {
            "space" => cap.min_w(SPACE_W),
            "return" => cap.min_w(RETURN_W),
            _ => cap,
        }
    });
    row()
        .key("strip-row")
        .w_full()
        .px(p.m.row_px)
        .py(p.m.row_py + 8.0)
        .center_y()
        .child(tray(p, "strip", STRIP_SIZE, keys))
}

fn toggle_strip(s: &mut Studio, index: usize) {
    let k = &mut s.shortcuts;
    let modifier = STRIP.get(index).is_some_and(|key| key.modifier);
    match k.latched.get_mut(index).filter(|_| modifier) {
        Some(latched) => *latched = !*latched,
        None => k.last_key = Some(index),
    }
}

fn press(s: &mut Studio, index: usize, phase: Phase) {
    let k = &mut s.shortcuts;
    match phase {
        Phase::Down => k.held = Some(index),
        Phase::Move => {}
        Phase::Up => {
            k.held = None;
            toggle_strip(s, index);
        }
    }
}

fn latched(s: &Studio, p: Paint) -> El {
    let k = &s.shortcuts;
    let mut keys: Vec<Held> =
        STRIP.iter().zip(k.latched).filter(|(_, on)| *on).map(|(key, _)| Held::new(key.id, key.legend, true)).collect();
    if let Some(key) = k.last_key.and_then(|index| STRIP.get(index).map(|key| (index, key))) {
        keys.push(Held::new("key", key.1.legend, k.held == Some(key.0)));
    }
    if keys.is_empty() {
        return tray_empty(p, "latched-empty", KeySize::Small, "Click a key");
    }
    tray_held(p, "latched-tray", KeySize::Small, &keys)
}
