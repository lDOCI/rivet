//! A stopped motion sensor must not lock the user out of resuming a print.
use i_slint_backend_testing::ElementHandle;
use model::PrinterState;
use rivet::AppWindow;
use serde_json::json;
use slint::ComponentHandle;
use std::{cell::Cell, rc::Rc};

#[test]
fn resume_after_tangle_uses_presence_instead_of_motion() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = AppWindow::new().unwrap();
    rivet::apply_language("en");
    ui.set_link_state("ready".into());
    ui.set_screen("home".into());
    ui.show().unwrap();
    let count = Rc::new(Cell::new(0));
    let sink = count.clone();
    ui.on_resume_print(move || sink.set(sink.get() + 1));
    let mut state = PrinterState::default();
    state.apply_status(json!({
        "print_stats": {"state": "paused"},
        "filament_switch_sensor runout": {"enabled": true, "filament_detected": true},
        "filament_motion_sensor encoder": {"enabled": true, "filament_detected": false}
    }));
    let push = |state: &PrinterState| {
        let snap = state.snapshot();
        ui.set_print_state(snap.print_state.into());
        ui.set_filament_out(snap.filament_out);
        ui.set_resume_needs_filament(snap.resume_needs_filament);
    };
    let tap_resume = || {
        ElementHandle::find_by_accessible_label(&ui, "Resume print")
            .next()
            .expect("runout resume button")
            .invoke_accessible_default_action();
    };
    push(&state);
    // The alarm screen is already open while the user untangles the strand.
    ui.set_runout(true);
    tap_resume();
    assert_eq!(
        count.get(),
        1,
        "motion runout must allow the resume request"
    );
    state.apply_status(json!({
        "filament_switch_sensor runout": {"filament_detected": false}
    }));
    push(&state);
    tap_resume();
    assert_eq!(
        count.get(),
        1,
        "an empty presence switch still blocks resume"
    );
    state.apply_status(json!({
        "filament_switch_sensor runout": {"filament_detected": true}
    }));
    push(&state);
    tap_resume();
    assert_eq!(
        count.get(),
        2,
        "inserting filament must unlock resume without restarting"
    );
    ui.set_extrude_busy(true);
    tap_resume();
    assert_eq!(count.get(), 2, "resume waits for manual extrusion to stop");
    ui.set_extrude_busy(false);
    tap_resume();
    assert_eq!(count.get(), 3);
}
