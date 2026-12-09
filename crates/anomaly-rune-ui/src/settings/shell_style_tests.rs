use super::*;
use crate::settings::sidebar::{SIDEBAR_MAX, SIDEBAR_MIN, TRAFFIC_LIGHTS_END, toggle_x};
use crate::theme::DensityProfile;

#[test]
fn labels_and_indices_round_trip_and_the_default_is_the_floating_panel() {
    assert_eq!(ShellStyle::default(), ShellStyle::FloatingPanel);
    let labels: Vec<&str> = ShellStyle::ALL.iter().map(|s| s.label()).collect();
    assert_eq!(labels, ["Panel", "Hairline", "Island"]);
    for (at, style) in ShellStyle::ALL.into_iter().enumerate() {
        assert_eq!(style.index(), at);
        assert_eq!(ShellStyle::from_index(at), style);
    }
    assert_eq!(ShellStyle::from_index(3), ShellStyle::FloatingPanel, "past the end falls back");
    assert_eq!(ShellStyle::from_index(usize::MAX), ShellStyle::FloatingPanel);
}

#[test]
fn the_floating_panel_keeps_todays_insets_and_room() {
    for profile in DensityProfile::ALL {
        let p = Paint::new(true, profile, 2.0);
        let state = SidebarState::new(240.0);
        assert_eq!(ShellStyle::FloatingPanel.sidebar_px(p), (p.m.sidebar_px + EDGE, EDGE));
        assert_eq!(state.room(p), 240.0 - p.m.sidebar_px - 2.0 * EDGE);
        assert_eq!(state.room(p), state.room_in(p, ShellStyle::FloatingPanel));
    }
}

#[test]
fn room_takes_off_every_inset_so_foot_controls_never_clip() {
    for profile in DensityProfile::ALL {
        let p = Paint::new(false, profile, 2.0);
        let narrowest = SidebarState::new(SIDEBAR_MIN).room(p);
        for width in [SIDEBAR_MIN, 240.0, SIDEBAR_MAX] {
            let state = SidebarState::new(width);
            for style in ShellStyle::ALL {
                let (left, right) = style.sidebar_px(p);
                let room = state.room_in(p, style);
                let drawn = width.max(style.sidebar_min(p));
                assert_eq!(left + room + right, drawn, "{style:?} {profile:?} at {width}");
                assert!(room >= narrowest, "{style:?} leaves {room} pt at {width}, under the default's {narrowest}");
            }
            // The island's controls stay inside its shape: its window inset and its own padding.
            let island = state.room_in(p, ShellStyle::FloatingSidebar);
            let drawn = width.max(ShellStyle::FloatingSidebar.sidebar_min(p));
            assert_eq!(island, drawn - ISLAND_INSET - 2.0 * ISLAND_PAD);
        }
    }
}

#[test]
fn each_style_floors_its_drag_where_its_controls_keep_the_default_room() {
    for profile in DensityProfile::ALL {
        let p = Paint::new(true, profile, 2.0);
        assert_eq!(ShellStyle::FloatingPanel.sidebar_min(p), SIDEBAR_MIN);
        for style in ShellStyle::ALL {
            let floor = style.sidebar_min(p);
            assert!((SIDEBAR_MIN..SIDEBAR_MAX).contains(&floor), "{style:?} {profile:?}: {floor}");
            let at_floor = SidebarState::new(floor).room_in(p, style);
            assert_eq!(at_floor, SidebarState::new(SIDEBAR_MIN).room(p), "{style:?} {profile:?}");
        }
    }
}

#[test]
fn full_bleed_styles_share_the_page_and_paint_their_own_sidebar() {
    for dark in [false, true] {
        let p = Paint::new(dark, DensityProfile::Utility, 2.0);
        assert_eq!(ShellStyle::FloatingPanel.ground(p), p.k.c.bg_deep);
        assert_eq!(ShellStyle::FloatingPanel.sidebar_fill(p), None);
        for style in [ShellStyle::FlushHairline, ShellStyle::FloatingSidebar] {
            assert!(style.full_bleed());
            assert_eq!(style.ground(p), p.k.c.bg_base);
            assert!(style.sidebar_fill(p).is_some());
            let seam = style.seam(p);
            assert!(seam.a > 0.0 && seam.a < 0.2, "{style:?}: a whisper, not a line ({})", seam.a);
        }
    }
    let dark = Paint::new(true, DensityProfile::Utility, 2.0);
    let light = Paint::new(false, DensityProfile::Utility, 2.0);
    assert_eq!(ShellStyle::FlushHairline.sidebar_fill(dark), Some(srgb(0x0e_0e_10)));
    assert_eq!(ShellStyle::FlushHairline.sidebar_fill(light), Some(srgb(0xf7_f7_f8)));
    assert_eq!(ShellStyle::FloatingSidebar.sidebar_fill(dark), Some(srgb(0x1b_1b_1d)));
    assert_eq!(ShellStyle::FloatingSidebar.sidebar_fill(light), Some(srgb(0xf3_f3_f5)));
}

#[test]
fn the_island_frames_the_traffic_lights_with_room_to_spare() {
    for profile in DensityProfile::ALL {
        let p = Paint::new(true, profile, 2.0);
        for style in ShellStyle::ALL {
            let open = SidebarState::new(SIDEBAR_MIN).fitted(p, style);
            let x = toggle_x(p, open, style);
            assert!(x > TRAFFIC_LIGHTS_END + 8.0, "{style:?}: the open toggle clears the lights at {x}");
            assert_eq!(x + 28.0, open.width - style.sidebar_px(p).1, "{style:?}: on the content's end edge");
        }
    }
}

#[test]
fn a_content_inset_scrim_takes_the_panes_shape() {
    let mut state = SidebarState::new(240.0);
    assert_eq!(ShellStyle::FloatingPanel.content_frame(Some(&state), 220.0), (248.0, PANEL_INSET, PANEL_RADIUS));
    assert_eq!(ShellStyle::FlushHairline.content_frame(Some(&state), 220.0), (240.0, 0.0, 0.0));
    assert_eq!(ShellStyle::FloatingSidebar.content_frame(Some(&state), 220.0), (240.0, 0.0, 0.0));
    state.toggle();
    assert_eq!(ShellStyle::FloatingPanel.content_frame(Some(&state), 220.0).0, PANEL_INSET);
    assert_eq!(ShellStyle::FloatingSidebar.content_frame(Some(&state), 220.0).0, 0.0);
    assert_eq!(ShellStyle::FloatingPanel.content_frame(None, 220.0).0, 228.0);
}

#[test]
fn the_resize_handle_sits_on_each_seam() {
    let w = 240.0;
    assert_eq!(ShellStyle::FloatingPanel.handle_x(w, 8.0), w, "fills the gap beside the panel");
    assert_eq!(ShellStyle::FlushHairline.handle_x(w, 8.0), w - 4.0, "centred on the hairline");
    assert_eq!(ShellStyle::FloatingSidebar.handle_x(w, 8.0), w, "just past the island's rim");
}

#[test]
fn nav_items_dress_for_their_shell() {
    let p = Paint::new(true, DensityProfile::Utility, 2.0);
    let panel = ShellStyle::FloatingPanel.nav(p);
    assert_eq!((panel.radius, panel.height, panel.icon), (p.m.radii.sm, p.m.row_h_compact, p.m.icon));
    assert_eq!(panel.selected_fill, p.k.c.pressed);
    assert!(!panel.accent_icons && !panel.strong_selected);
    let hairline = ShellStyle::FlushHairline.nav(p);
    assert!(hairline.strong_selected && !hairline.accent_icons);
    let island = ShellStyle::FloatingSidebar.nav(p);
    assert!(island.accent_icons);
    assert_eq!(island.height, p.m.row_h_compact + 2.0);
}

#[test]
fn a_collapsed_island_takes_its_shadow_with_it() {
    let reach = ISLAND_DROPS.iter().flatten().map(|(y, blur, _)| y + blur).fold(0.0, f32::max);
    assert!(ISLAND_CLEAR >= reach, "{ISLAND_CLEAR} clears a {reach} pt fall");
}
