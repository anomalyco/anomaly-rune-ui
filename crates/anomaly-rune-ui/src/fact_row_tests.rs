use rune::{App, AppSpec, Cx, El, Env, Runtime, col};

use super::*;
use crate::settings::SettingsCard;
use crate::theme::DensityProfile;

// ---------------------------------------------------------------------------------------------
// Formatting.

#[test]
fn six_and_eight_digit_codes_split_in_half() {
    assert_eq!(format_otp_code("482910"), "482 910");
    assert_eq!(format_otp_code("48291024"), "4829 1024");
}

#[test]
fn other_lengths_group_in_threes_fours_or_halves() {
    assert_eq!(format_otp_code("123456789"), "123 456 789");
    assert_eq!(format_otp_code("123456789012"), "123 456 789 012");
    assert_eq!(format_otp_code("1234567890123456"), "1234 5678 9012 3456");
    // Odd lengths split in two, the longer half last.
    assert_eq!(format_otp_code("12345"), "12 345");
    assert_eq!(format_otp_code("1234567"), "123 4567");
    assert_eq!(format_otp_code("1234567890"), "12345 67890");
    // Short codes stay whole.
    assert_eq!(format_otp_code(""), "");
    assert_eq!(format_otp_code("1234"), "1234");
}

#[test]
fn codes_drop_their_own_spaces_and_keep_letters() {
    assert_eq!(format_otp_code(" 482 910 "), "482 910");
    assert_eq!(format_otp_code("AB12C"), "AB 12C", "alphanumeric codes group by character");
    assert_eq!(format_otp_code("é1ü2ß3"), "é1ü 2ß3", "grouping counts characters, not bytes");
}

#[test]
fn groups_chunk_by_character_and_zero_leaves_it_whole() {
    assert_eq!(group_chars("ABCDEFGHIJ", 4), "ABCD EFGH IJ");
    assert_eq!(group_chars("ABCD", 4), "ABCD");
    assert_eq!(group_chars("ABCDEF", 0), "ABCDEF");
    assert_eq!(group_chars("", 3), "");
}

#[test]
fn the_mask_is_twelve_dots_whatever_the_secret() {
    assert_eq!(MASK.chars().count(), 12);
    assert!(MASK.chars().all(|c| c == '•'));
    for secret in ["a", "hunter2", &"x".repeat(200)] {
        assert_eq!(SecretRow::new("s", "Secret", secret, false).shown(), MASK, "never its length");
    }
}

#[test]
fn a_revealed_secret_shows_whole_or_grouped() {
    let row = |revealed| SecretRow::new("s", "Key", "ABCDEFGHIJ", revealed);
    assert_eq!(row(true).shown(), "ABCDEFGHIJ");
    assert_eq!(row(true).group(4).shown(), "ABCD EFGH IJ");
    assert_eq!(row(false).group(4).shown(), MASK);
    assert_eq!(row(true).group(0).shown(), "ABCDEFGHIJ", "a zero group is no grouping");
}

#[test]
fn copy_buttons_copy_the_raw_value() {
    let state = CopyButtonState::new();
    let secret = SecretRow::new("s", "Key", "sk-live-1234", false).group(4).copy(&state, |h: &mut Host| &mut h.copy_secret);
    assert_eq!(secret.copies(), Some("sk-live-1234"), "the real secret, unmasked and ungrouped");
    let otp = OtpRow::new("o", "Code", "482 910", 12.0, 30.0).copy(&state, |h: &mut Host| &mut h.copy_code);
    assert_eq!(otp.copies(), Some("482910"), "the bare code");
    let fact = FactRow::new("f", "Path", "~/x").copy(&state, |h: &mut Host| &mut h.copy_fact, "/home/x");
    assert_eq!(fact.copies(), Some("/home/x"));
    assert_eq!(FactRow::new("f", "Path", "~/x").copies(), None);
}

#[test]
fn the_countdown_turns_to_warning_at_five_seconds() {
    assert_eq!(otp_tone(30.0), Tone::Accent);
    assert_eq!(otp_tone(5.01), Tone::Accent);
    assert_eq!(otp_tone(OTP_WARNING_SECS), Tone::Warning);
    assert_eq!(otp_tone(0.4), Tone::Warning);
    assert_eq!(otp_tone(f32::NAN), Tone::Warning, "an unknown clock never reads as plenty of time");
}

#[test]
fn seconds_round_up_and_the_track_stays_in_range() {
    assert_eq!(otp_seconds(4.2), 5);
    assert_eq!(otp_seconds(30.0), 30);
    assert_eq!(otp_seconds(0.0), 0);
    assert_eq!(otp_seconds(-3.0), 0);
    assert_eq!(otp_seconds(f32::INFINITY), 0);
    assert_eq!(otp_fraction(15.0, 30.0), 0.5);
    assert_eq!(otp_fraction(45.0, 30.0), 1.0);
    assert_eq!(otp_fraction(-1.0, 30.0), 0.0);
    assert_eq!(otp_fraction(10.0, 0.0), 0.0);
    assert_eq!(otp_fraction(f32::NAN, 30.0), 0.0);
}

#[test]
fn monospace_and_tabular_values_take_their_type() {
    let p = Paint::new(true, DensityProfile::Utility, 2.0);
    let plain = FactRow::new("f", "Name", "Kit").value_style(p);
    assert_eq!(plain, p.row_title());
    assert_eq!(FactRow::new("f", "Id", "abc").monospace(true).value_style(p), p.mono());
    assert_eq!(FactRow::new("f", "Count", "12").tabular(true).value_style(p), p.tabular(p.row_title()));
}

#[test]
fn every_row_builds_in_both_appearances_every_density_and_under_reduce_motion() {
    let state = CopyButtonState::new();
    let mut copied = CopyButtonState::new();
    copied.trigger_tx(crate::COPY_DURATION, &mut rune::Tx::default());
    for dark in [false, true] {
        for profile in DensityProfile::ALL {
            for reduced in [false, true] {
                let p = Paint::new(dark, profile, 2.0).with_reduced_motion(reduced);
                for st in [&state, &copied] {
                    let _ = FactRow::new("f", "Account", "kit@example.com").tone(Tone::Success).wrap(true).build(p);
                    let _ = FactRow::new("f", "Id", "0f3a").monospace(true).tabular(true).copy(st, |h: &mut Host| &mut h.copy_fact, "0f3a").build(p);
                    for revealed in [false, true] {
                        let _ = SecretRow::new("s", "Key", "sk-1234", revealed)
                            .group(4)
                            .on_toggle(|h: &mut Host, on| h.revealed = on)
                            .copy(st, |h: &mut Host| &mut h.copy_secret)
                            .build(p);
                    }
                    for remaining in [30.0, 5.0, 0.0, f32::NAN] {
                        let _ = OtpRow::new("o", "Code", "482910", remaining, 30.0).copy(st, |h: &mut Host| &mut h.copy_code).build(p);
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// In a window.

const SECRET: &str = "sk-live-ABCDEFGHIJKL";

#[derive(Default)]
struct Host {
    dark: bool,
    revealed: bool,
    toggles: u32,
    remaining: f32,
    copy_fact: CopyButtonState,
    copy_secret: CopyButtonState,
    copy_code: CopyButtonState,
}

fn view(s: &Host, cx: &mut Cx<Host>) -> El {
    let p = Paint::new(s.dark, DensityProfile::Utility, cx.env().scale);
    let fact = FactRow::new("user", "Username", "kit@example.com")
        .copy(&s.copy_fact, |h: &mut Host| &mut h.copy_fact, "kit@example.com")
        .build(p);
    let secret = SecretRow::new("secret", "API key", SECRET, s.revealed)
        .group(4)
        .on_toggle(|h: &mut Host, on| {
            h.revealed = on;
            h.toggles += 1;
        })
        .copy(&s.copy_secret, |h: &mut Host| &mut h.copy_secret)
        .build(p);
    let otp = OtpRow::new("otp", "One-time code", "482910", s.remaining, 30.0)
        .copy(&s.copy_code, |h: &mut Host| &mut h.copy_code)
        .build(p);
    col().key("root").padding(20.0).child(SettingsCard::new("card").row(fact).row(secret).row(otp).build(p))
}

fn runtime(dark: bool, clip: &rune::clipboard::MemoryClipboard) -> Runtime<Host> {
    let spec = AppSpec::new("facts", (480.0, 320.0), Host::default, view);
    let mut rt = App::new(spec).headless_runtime((480.0, 320.0), Env::new(dark, 2.0));
    rt.use_clipboard(clip);
    rt.update(move |s, _| {
        s.dark = dark;
        s.remaining = 18.0;
    });
    rt.frame(0.0);
    rt
}

fn at(rt: &Runtime<Host>, path: &str) -> rune::ElementInfo {
    let path = format!("root/card/{path}");
    match rt.elements().into_iter().find(|e| e.path == path) {
        Some(found) => found,
        None => panic!("nothing at {path}"),
    }
}

fn press(rt: &mut Runtime<Host>, path: &str, t: f64) {
    let r = at(rt, path).rect;
    let (x, y) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(t);
}

fn clipboard(clip: &rune::clipboard::MemoryClipboard) -> Option<String> {
    clip.text().map(|t| t.to_string())
}

#[test]
fn the_eye_reveals_and_hides_the_secret() {
    for dark in [true, false] {
        let clip = rune::clipboard::memory();
        let mut rt = runtime(dark, &clip);
        assert_eq!(at(&rt, "secret/words/value").text.as_deref(), Some(MASK));
        assert_eq!(at(&rt, "secret/actions/reveal").label.as_deref(), Some("Show API key"));
        let leaks = rt.elements().into_iter().any(|e| {
            e.text.as_deref().is_some_and(|t| t.contains("ABCD")) || e.label.as_deref().is_some_and(|t| t.contains("ABCD"))
        });
        assert!(!leaks, "dark {dark}: nothing on screen or in the tree carries the masked secret");

        press(&mut rt, "secret/actions/reveal", 0.1);
        assert!(rt.state.revealed && rt.state.toggles == 1, "dark {dark}");
        assert_eq!(at(&rt, "secret/words/value").text.as_deref(), Some("sk-l ive- ABCD EFGH IJKL"));
        assert_eq!(at(&rt, "secret/actions/reveal").label.as_deref(), Some("Hide API key"));

        press(&mut rt, "secret/actions/reveal", 0.2);
        assert!(!rt.state.revealed && rt.state.toggles == 2, "dark {dark}");
        assert_eq!(at(&rt, "secret/words/value").text.as_deref(), Some(MASK));
    }
}

#[test]
fn copying_a_masked_secret_copies_it_whole_without_revealing_it() {
    let clip = rune::clipboard::memory();
    let mut rt = runtime(true, &clip);
    press(&mut rt, "secret/actions/copy", 0.1);
    assert_eq!(clipboard(&clip).as_deref(), Some(SECRET));
    assert!(rt.state.copy_secret.is_copied(), "the button shows its checkmark");
    assert!(!rt.state.revealed, "copying never reveals");
    assert_eq!(at(&rt, "secret/words/value").text.as_deref(), Some(MASK));
}

#[test]
fn copying_a_code_or_a_fact_copies_its_raw_text() {
    let clip = rune::clipboard::memory();
    let mut rt = runtime(false, &clip);
    assert_eq!(at(&rt, "otp/words/value").text.as_deref(), Some("482 910"));
    press(&mut rt, "otp/actions/copy", 0.1);
    assert_eq!(clipboard(&clip).as_deref(), Some("482910"));
    press(&mut rt, "user/actions/copy", 0.2);
    assert_eq!(clipboard(&clip).as_deref(), Some("kit@example.com"));
    assert!(rt.state.copy_code.is_copied() && rt.state.copy_fact.is_copied());
}

#[test]
fn a_fact_row_is_a_static_group_whose_buttons_take_focus() {
    let clip = rune::clipboard::memory();
    let rt = runtime(true, &clip);
    for key in ["user", "secret", "otp"] {
        let row = at(&rt, key);
        assert_eq!(row.role, "group", "{key}");
        assert!(!row.focusable, "{key}: the row itself takes no focus and has no press");
    }
    assert!(at(&rt, "secret/actions/reveal").focusable);
    assert!(at(&rt, "user/actions/copy").focusable);
}

#[test]
fn rows_share_the_settings_rail_and_described_height() {
    let clip = rune::clipboard::memory();
    let rt = runtime(true, &clip);
    let m = DensityProfile::Utility.metrics();
    let row = at(&rt, "user").rect;
    let label = at(&rt, "user/words/user-label").rect;
    assert!((label[0] - row[0] - m.row_px).abs() < 0.01, "the label starts on the row's text rail");
    assert!(row[3] >= m.row_h_described - 0.01, "at least a described settings row tall");
}

#[test]
fn the_countdown_reads_its_seconds_and_turns_to_warning() {
    let clip = rune::clipboard::memory();
    let mut rt = runtime(true, &clip);
    let capsule = at(&rt, "otp/actions/countdown");
    assert_eq!(capsule.role, "progressbar");
    assert_eq!(at(&rt, "otp/actions/countdown/secs").text.as_deref(), Some("18s"));
    let calm = at(&rt, "otp/actions/countdown/track/fill").fill;

    rt.update(|s, _| s.remaining = 4.2);
    rt.frame(0.5);
    assert_eq!(at(&rt, "otp/actions/countdown/secs").text.as_deref(), Some("5s"));
    let warned = at(&rt, "otp/actions/countdown/track/fill").fill;
    assert_ne!(calm, warned, "the track takes the warning tone in the last seconds");
    let p = Paint::new(true, DensityProfile::Utility, 2.0);
    assert_eq!(warned, p.tone_mark(Tone::Warning));
}
// ---------------------------------------------------------------------------------------------
// A caller's own copy step, and a secure field.

#[derive(Default)]
struct Vault {
    revealed: bool,
    /// What the custom handler writes: `None` writes nothing and only logs.
    rewrite: Option<String>,
    logged: Vec<String>,
    copy: CopyButtonState,
    edit: rune::TextEdit,
    secure: bool,
}

fn vault_view(s: &Vault, cx: &mut Cx<Vault>) -> El {
    let p = Paint::new(true, DensityProfile::Utility, cx.env().scale);
    let mut row = SecretRow::new("secret", "API key", SECRET, s.revealed)
        .on_toggle(|h: &mut Vault, on| h.revealed = on)
        .copy_with(&s.copy, |h: &mut Vault| &mut h.copy, |h: &mut Vault, secret, tx| {
            h.logged.push(secret.to_owned());
            if let Some(text) = h.rewrite.clone() {
                let _held = tx.copy_secret(text, std::time::Duration::from_secs(30));
            }
        });
    if s.secure {
        row = row.secure_edit(&s.edit);
    }
    col().key("root").padding(20.0).child(SettingsCard::new("card").row(row.build(p)).build(p))
}

fn vault(clip: &rune::clipboard::MemoryClipboard, rewrite: Option<&str>, secure: bool) -> Runtime<Vault> {
    let spec = AppSpec::new("vault", (480.0, 240.0), Vault::default, vault_view);
    let mut rt = App::new(spec).headless_runtime((480.0, 240.0), Env::new(true, 2.0));
    rt.use_clipboard(clip);
    let rewrite = rewrite.map(str::to_owned);
    rt.update(move |s, _| {
        s.rewrite = rewrite;
        s.secure = secure;
        s.edit = rune::TextEdit::new(SECRET);
    });
    rt.frame(0.0);
    rt
}

fn vault_at(rt: &Runtime<Vault>, path: &str) -> rune::ElementInfo {
    let path = format!("root/card/{path}");
    match rt.elements().into_iter().find(|e| e.path == path) {
        Some(found) => found,
        None => panic!("nothing at {path}"),
    }
}

fn vault_press(rt: &mut Runtime<Vault>, path: &str, t: f64) {
    let r = vault_at(rt, path).rect;
    let (x, y) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(t);
}

#[test]
fn a_custom_copy_handler_replaces_the_default_write_and_keeps_the_checkmark() {
    let clip = rune::clipboard::memory();
    let mut rt = vault(&clip, Some("from-the-daemon"), false);
    assert!(!rt.state.copy.is_copied());
    vault_press(&mut rt, "secret/actions/copy", 0.1);
    assert_eq!(rt.state.logged, [SECRET], "the handler gets the real secret, once");
    assert_eq!(clipboard(&clip).as_deref(), Some("from-the-daemon"), "its own write, last in the change, wins");
    assert!(rt.state.copy.is_copied(), "the button still flips to its checkmark");
    assert!(!rt.state.revealed, "copying never reveals");
    assert_eq!(vault_at(&rt, "secret/words/value").text.as_deref(), Some(MASK));
}

#[test]
fn a_handler_that_only_logs_keeps_the_concealed_copy() {
    let clip = rune::clipboard::memory();
    let mut rt = vault(&clip, None, false);
    vault_press(&mut rt, "secret/actions/copy", 0.1);
    assert_eq!(rt.state.logged, [SECRET]);
    assert_eq!(clipboard(&clip).as_deref(), Some(SECRET), "the row's concealed write stands");
    assert!(rt.state.copy.is_copied());
    let state = CopyButtonState::new();
    let row = SecretRow::new("s", "Key", "sk-1", false).copy_with(&state, |h: &mut Vault| &mut h.copy, |_: &mut Vault, _, _| {});
    assert_eq!(row.copies(), Some("sk-1"));
}

#[test]
fn a_secure_field_never_puts_the_secret_in_a_text_node() {
    let clip = rune::clipboard::memory();
    let mut rt = vault(&clip, None, true);
    let leaks = |rt: &Runtime<Vault>| {
        rt.elements().into_iter().any(|e| {
            e.text.as_deref().is_some_and(|t| t.contains("ABCD")) || e.label.as_deref().is_some_and(|t| t.contains("ABCD"))
        })
    };
    assert!(!leaks(&rt), "masked: nothing on screen or in the tree carries it");
    let _ = vault_at(&rt, "secret/words/value");
    vault_press(&mut rt, "secret/actions/reveal", 0.1);
    assert!(rt.state.revealed);
    assert!(!rt.elements().into_iter().any(|e| e.text.as_deref() == Some(SECRET)), "revealed, still no plain text node");
    vault_press(&mut rt, "secret/actions/copy", 0.2);
    assert_eq!(clipboard(&clip).as_deref(), Some(SECRET), "the copy button still copies it whole");
    for dark in [false, true] {
        for revealed in [false, true] {
            let p = Paint::new(dark, DensityProfile::Vault, 2.0).with_reduced_motion(true);
            let _ = SecretRow::new("s", "Key", SECRET, revealed).secure_edit(&rune::TextEdit::new(SECRET)).build(p);
        }
    }
}
