//! A readable sweep status must still prevent starting a second measurement.
use i_slint_backend_testing::ElementHandle;
use rivet::AppWindow;
use slint::ComponentHandle;
use std::{cell::Cell, rc::Rc};
#[test]
fn sweep_status_is_not_an_enabled_measure_button() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = AppWindow::new().unwrap();
    rivet::apply_language("en");
    ui.set_link_state("ready".into());
    ui.set_screen("shaper".into());
    ui.set_calib_has_accel(true);
    ui.set_calib_busy(true);
    ui.set_shaper_progress("sweep".into());
    ui.set_shaper_progress_axis("X".into());
    ui.set_shaper_seconds_left(72);
    ui.show().unwrap();
    let count = Rc::new(Cell::new(0));
    let sink = count.clone();
    ui.on_calibrate(move |_| sink.set(sink.get() + 1));
    let tap = |label: &str| {
        ElementHandle::find_by_accessible_label(&ui, label)
            .next()
            .expect("measurement/status button")
            .invoke_accessible_default_action()
    };
    tap("X · ~01:12");
    assert_eq!(count.get(), 0);
    ui.set_shaper_progress("calculating".into());
    tap("Calculating…");
    assert_eq!(count.get(), 0);
    ui.set_shaper_progress("".into());
    ui.set_calib_busy(false);
    tap("Measure");
    assert_eq!(count.get(), 1);
}
