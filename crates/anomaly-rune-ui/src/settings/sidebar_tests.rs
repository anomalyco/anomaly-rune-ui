use super::*;

#[test]
fn width_stays_between_its_bounds() {
    let mut s = SidebarState::new(40.0);
    assert_eq!(s.width, SIDEBAR_MIN);
    s.set_width(9_000.0);
    assert_eq!(s.width, SIDEBAR_MAX);
    s.set_width(f32::NAN);
    assert_eq!(s.width, UTILITY.sidebar_w);
    assert!(s.open && !s.is_dragging());
}

#[test]
fn the_panel_follows_the_sidebar() {
    let mut s = SidebarState::new(240.0);
    assert_eq!(s.panel_left(), 240.0 + PANEL_INSET);
    s.toggle();
    assert!(!s.open);
    assert_eq!(s.panel_left(), PANEL_INSET);
}

#[test]
fn the_collapsed_toggle_sits_past_the_lights_and_the_title_clears_it() {
    assert_eq!(COLLAPSED_X, 101.0);
    for profile in crate::theme::DensityProfile::ALL {
        let p = Paint::new(true, profile, 2.0);
        for style in ShellStyle::ALL {
            assert_eq!(title_clearance(p, true, style), 0.0);
            let title_x = style.collapsed_header_left() + title_clearance(p, false, style) + p.m.gutter;
            assert!(title_x >= COLLAPSED_END + TITLE_CLEARANCE, "{style:?} {profile:?}: title at {title_x}");
        }
    }
}