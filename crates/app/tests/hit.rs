//! Back takes the taps that land beside it: fingers on the AD5M's panel land
//! right of and below where they aim (a recording of taps on Back).

use rivet::AppWindow;
use slint::{
    platform::{PointerEventButton, WindowEvent},
    ComponentHandle, LogicalPosition,
};

fn tap(ui: &AppWindow, x: f32, y: f32) {
    let position = LogicalPosition::new(x, y);
    let w = ui.window();
    w.dispatch_event(WindowEvent::PointerPressed {
        position,
        button: PointerEventButton::Left,
    });
    w.dispatch_event(WindowEvent::PointerReleased {
        position,
        button: PointerEventButton::Left,
    });
    w.dispatch_event(WindowEvent::PointerExited);
}

#[test]
fn back_takes_taps_beside_it() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = AppWindow::new().unwrap();
    ui.window().set_size(slint::PhysicalSize::new(800, 480));
    ui.set_link_state("ready".into());
    ui.show().unwrap();
    // Recorded taps on Back (the button draws at x 104–168, y 16–80).
    for (x, y) in [
        (152.0, 29.0),
        (175.0, 54.0),
        (183.0, 55.0),
        (148.0, 75.0),
        (176.0, 56.0),
    ] {
        ui.set_screen("light".into());
        tap(&ui, x, y);
        assert_eq!(ui.get_screen(), "control", "a tap at {x},{y} missed Back");
    }
    // Further right is the title: no back.
    ui.set_screen("light".into());
    tap(&ui, 320.0, 48.0);
    assert_eq!(ui.get_screen(), "light");
}

#[test]
fn touch_calibration_measures_and_fixes_the_miss() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = AppWindow::new().unwrap();
    ui.window().set_size(slint::PhysicalSize::new(800, 480));
    ui.set_link_state("ready".into());
    ui.on_cal_begin(rivet::touchcal::begin);
    ui.on_cal_point(|i, x, y| rivet::touchcal::tap(i as usize, x, y));
    let weak = ui.as_weak();
    ui.on_cal_finish(move || {
        let ui = weak.upgrade().unwrap();
        let (was, now) = rivet::touchcal::finish().unwrap_or((-1.0, -1.0));
        ui.set_cal_miss_before(was);
        ui.set_cal_miss_after(now);
    });
    ui.on_cal_undo(rivet::touchcal::undo);
    ui.show().unwrap();
    ui.set_overlay("touch-cal".into());
    // The finger lands 20 px right and 3 px low of each cross.
    for (x, y) in rivet::touchcal::TARGETS {
        tap(&ui, x + 20.0, y + 3.0);
    }
    assert!(
        (ui.get_cal_miss_before() - 20.2).abs() < 0.5,
        "{}",
        ui.get_cal_miss_before()
    );
    assert!(ui.get_cal_miss_after() < 1.0);
    rivet::touchcal::undo();
}

#[test]
fn fan_shortcut_returns_to_the_screen_that_opened_it() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = AppWindow::new().unwrap();
    ui.window().set_size(slint::PhysicalSize::new(800, 480));
    rivet::apply_language("en");
    ui.set_link_state("ready".into());
    ui.set_has_part_fan(true);
    ui.set_show_print_fan(true);
    ui.set_has_light(true);
    ui.set_show_print_light(true);
    ui.show().unwrap();
    for (screen, state, large, x, y) in [
        ("home", "printing", false, 500.0, 320.0),
        ("home", "paused", true, 700.0, 40.0),
        ("control", "printing", false, 700.0, 180.0),
        ("tune", "printing", false, 400.0, 340.0),
    ] {
        ui.set_large_text(large);
        ui.set_print_state(state.into());
        ui.set_screen(screen.into());
        if screen == "tune" {
            // Fans is the penultimate row, below the fold.
            ui.window().dispatch_event(WindowEvent::PointerScrolled {
                position: LogicalPosition::new(420.0, 250.0),
                delta_x: 0.0,
                delta_y: -800.0,
            });
        }
        tap(&ui, x, y);
        assert_eq!(ui.get_screen(), "fans");
        tap(&ui, 150.0, 45.0);
        assert_eq!(ui.get_screen(), screen);
    }
}

#[test]
fn ambient_fan_is_read_only_and_tapping_wakes_the_print_screen() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = AppWindow::new().unwrap();
    ui.window().set_size(slint::PhysicalSize::new(800, 480));
    ui.set_link_state("ready".into());
    ui.set_has_part_fan(true);
    ui.set_show_ambient_fan(true);
    ui.set_fan_percent(20);
    ui.set_print_state("printing".into());
    ui.set_screen("control".into());
    ui.set_ambient(true);
    ui.show().unwrap();
    tap(&ui, 510.0, 360.0);
    assert!(!ui.get_ambient());
    assert_eq!(ui.get_screen(), "home");
    assert!(!ui.get_show_print_fan());
}
