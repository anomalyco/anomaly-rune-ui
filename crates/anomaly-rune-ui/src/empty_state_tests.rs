use super::*;
use crate::theme::DensityProfile;

#[test]
fn builds_bare_and_complete_in_light_and_dark() {
    for dark in [false, true] {
        for profile in DensityProfile::ALL {
            let p = Paint::new(dark, profile, 2.0);
            let _ = EmptyState::new("bare", &rune_kit::glyphs::INFO, "Nothing here").build(p);
            let _ = EmptyState::new("full", &rune_kit::glyphs::INFO, "No notes yet")
                .description("Notes you dictate land here.")
                .action(rune::row().key("new"))
                .hint(&["⌘", "N"])
                .build(p);
            let _ = EmptyState::new("hint-only", &rune_kit::glyphs::INFO, "No results").hint(&["esc"]).build(p);
        }
    }
}
