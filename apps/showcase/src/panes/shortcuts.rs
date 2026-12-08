//! Shortcuts: a keyboard strip of 3D keys that sink under the pointer (modifiers latch), and
//! working recorders in both layouts with reserved-chord conflicts.

use anomaly_rune_ui::shortcut_recorder::problem;
use anomaly_rune_ui::{Held, KeySize, Paint, Reserved, SettingsRow, SettingsSection, ShortcutRecorder, ShortcutRecorderState, keycap, page, tray, tray_held};
use rune::{Drag, El, Phase, Tx, row, text};

use crate::state::{CAPTURE, DICTATION, STRIP, Studio, VAULT, chord};

pub fn render(s: &Studio, p: Paint) -> El {
    let keyboard = SettingsSection::new("keyboard", "Keyboard")
        .caption(p, "Press and hold a key")
        .row(strip(s, p))
        .row(SettingsRow::new("latched", "Latched chord").description("Modifiers stay down until you click them again.").control(latched(s, p)).build(p));

    let k = &s.shortcuts;
    let dictation = ShortcutRecorder::new("dictation-recorder", &k.dictation, |s: &mut Studio| &mut s.shortcuts.dictation)
        .label("Toggle dictation")
        .reserved(reserved(s, 0))
        .reset_to(chord(DICTATION))
        .on_change(|_, _, _| Ok(()))
        .build(p);
    let capture = ShortcutRecorder::new("capture-recorder", &k.capture, |s: &mut Studio| &mut s.shortcuts.capture)
        .label("Capture screenshot")
        .reserved(reserved(s, 1))
        .reset_to(chord(CAPTURE))
        .clearable(true)
        .on_change(|_, _, _| Ok(()))
        .build(p);
    let global = SettingsSection::new("global", "Global shortcuts")
        .caption(p, if cfg!(target_os = "macos") { "Try ⌘K or ⇧⌘4 for a conflict" } else { "Try Ctrl+K or Ctrl+Shift+4 for a conflict" })
        .row(described(SettingsRow::new("dictation", "Toggle dictation").icon(&rune_theme_opencode::icons::WAVEFORM), &k.dictation, "Works in every app.").control(dictation).build(p))
        .row(described(SettingsRow::new("capture", "Capture screenshot").icon(&rune_theme_opencode::icons::PHOTO), &k.capture, "Saves to ~/Anomaly/Shots.").control(capture).build(p));

    let vault = ShortcutRecorder::new("vault-recorder", &k.vault, |s: &mut Studio| &mut s.shortcuts.vault)
        .field(220.0)
        .label("Open vault")
        .reserved(reserved(s, 2))
        .reset_to(chord(VAULT))
        .on_change(|_, _, _| Ok(()))
        .build(p);
    let field = SettingsSection::new("field", "Field layout")
        .caption(p, "Problems show under the field")
        .row(SettingsRow::new("vault", "Open vault").icon(&rune_theme_opencode::icons::LOCK).description("From anywhere, with the vault locked or not.").control(vault).build(p));

    page(p, "shortcuts", [keyboard.build(p), global.build(p), field.build(p)])
}

/// The row's line: the recorder's problem while it shows one, else `copy`.
fn described(row: SettingsRow, state: &ShortcutRecorderState, copy: &str) -> SettingsRow {
    match problem(state) {
        Some(problem) => row.problem(problem),
        None => row.description(copy),
    }
}

/// Chords the app or the system already uses, plus the other recorders' own.
fn reserved(s: &Studio, except: usize) -> Reserved {
    let mut reserved = Reserved::new()
        .with_spec("mod+k", "Quick Jump")
        .with_spec("mod+shift+4", "macOS screenshots")
        .with_spec("mod+shift+3", "macOS screenshots")
        .with_spec("mod+space", "Spotlight")
        .with_spec("mod+comma", "Settings");
    let k = &s.shortcuts;
    let owners = [(&k.dictation, "Toggle dictation"), (&k.capture, "Capture screenshot"), (&k.vault, "Open vault")];
    for (index, (state, owner)) in owners.into_iter().enumerate() {
        if index != except
            && let Some(shortcut) = state.shortcut()
        {
            reserved = reserved.with(shortcut.clone(), owner);
        }
    }
    reserved
}

fn down(s: &Studio, index: usize) -> bool {
    let k = &s.shortcuts;
    k.held == Some(index) || (index < k.latched.len() && k.latched[index])
}

fn strip(s: &Studio, p: Paint) -> El {
    let keys = STRIP.iter().enumerate().map(|(index, key)| {
        keycap(p, format!("strip-{}", key.id), key.legend, KeySize::Large, down(s, index))
            .role("button")
            .on_drag(move |s: &mut Studio, d: &mut Drag, _: &mut Tx| press(s, index, d.phase))
    });
    row()
        .key("strip-row")
        .w_full()
        .px(p.m.row_px)
        .py(p.m.row_py + 8.0)
        .center_y()
        .child(tray(p, "strip", KeySize::Large, keys))
}

fn press(s: &mut Studio, index: usize, phase: Phase) {
    let k = &mut s.shortcuts;
    match phase {
        Phase::Down => k.held = Some(index),
        Phase::Move => {}
        Phase::Up => {
            k.held = None;
            let modifier = STRIP.get(index).is_some_and(|key| key.modifier);
            match k.latched.get_mut(index).filter(|_| modifier) {
                Some(latched) => *latched = !*latched,
                None => k.last_key = Some(index),
            }
        }
    }
}

fn latched(s: &Studio, p: Paint) -> El {
    let k = &s.shortcuts;
    let mut keys: Vec<Held> = STRIP
        .iter()
        .zip(k.latched)
        .filter(|(_, on)| *on)
        .map(|(key, _)| Held::new(key.id, key.legend, true))
        .collect();
    if let Some(key) = k.last_key.and_then(|index| STRIP.get(index).map(|key| (index, key))) {
        keys.push(Held::new("key", key.1.legend, k.held == Some(key.0)));
    }
    if keys.is_empty() {
        return text("Nothing held").key("latched-empty").font(p.row_title()).color(p.faint());
    }
    tray_held(p, "latched-tray", KeySize::Small, &keys)
}
