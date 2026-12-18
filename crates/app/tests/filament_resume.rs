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
    ui.set_resume_busy(true);
    tap_resume();
    assert_eq!(count.get(), 3, "a pending resume cannot be sent again");
    ui.set_runout(false);
    ElementHandle::find_by_accessible_label(&ui, "Resume")
        .next()
        .unwrap()
        .invoke_accessible_default_action();
    assert_eq!(count.get(), 3, "the ordinary paused page is locked too");
    ui.set_resume_busy(false);
    ElementHandle::find_by_accessible_label(&ui, "Resume")
        .next()
        .unwrap()
        .invoke_accessible_default_action();
    assert_eq!(count.get(), 4);
}

#[test]
fn firmware_unload_locks_loading_and_done_appears_only_after_completion() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = AppWindow::new().unwrap();
    rivet::apply_language("en");
    ui.set_link_state("ready".into());
    ui.set_print_state("paused".into());
    ui.set_screen("home".into());
    ui.set_runout(true);
    ui.set_has_load_macros(true);
    ui.set_can_extrude(true);
    ui.show().unwrap();
    let calls = Rc::new(Cell::new(0));
    let sink = calls.clone();
    ui.on_run_gcode(move |_| sink.set(sink.get() + 1));
    ui.set_operation_kind("unload".into());
    ui.set_operation_stage("heating".into());
    ui.set_extrude_busy(true);
    let load = || {
        ElementHandle::find_by_accessible_label(&ui, "Load a new strand")
            .next()
            .unwrap()
            .invoke_accessible_default_action()
    };
    load();
    assert_eq!(calls.get(), 0);
    assert!(ElementHandle::find_by_accessible_label(&ui, "Done")
        .next()
        .is_none());
    assert!(
        ElementHandle::find_by_accessible_label(&ui, "Emergency stop")
            .next()
            .is_some()
    );
    let checks = Rc::new(Cell::new(0));
    let sink = checks.clone();
    ui.on_check_operation(move || sink.set(sink.get() + 1));
    ui.set_operation_stage("uncertain".into());
    ElementHandle::find_by_accessible_label(&ui, "Check completion")
        .next()
        .unwrap()
        .invoke_accessible_default_action();
    assert_eq!(checks.get(), 1);
    assert!(
        ui.get_extrude_busy(),
        "checking is not a new load or an unlock"
    );
    ui.set_operation_stage("moving".into());
    load();
    assert_eq!(calls.get(), 0);
    ui.set_operation_stage("done".into());
    ui.set_extrude_busy(false);
    ElementHandle::find_by_accessible_label(&ui, "Done")
        .next()
        .unwrap()
        .invoke_accessible_default_action();
    assert_eq!(ui.get_operation_stage(), "");
    load();
    assert_eq!(calls.get(), 1);
}

#[test]
fn recovered_pause_requires_explicit_temperature_choice_before_any_resume() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = AppWindow::new().unwrap();
    rivet::apply_language("en");
    ui.set_link_state("ready".into());
    ui.set_screen("home".into());
    ui.set_print_state("paused".into());
    ui.set_operation_kind("resume".into());
    ui.set_resume_busy(true);
    ui.set_resume_saved_temperature(120.0);
    ui.set_resume_suggested_temperature(250.0);
    ui.set_resume_can_keep(true);
    ui.set_resume_keep_temperature(120.0);
    ui.set_operation_stage("temperature".into());
    ui.set_extruder_target(120.0);
    let decision = Rc::new(Cell::new(-2));
    let sink = decision.clone();
    ui.on_resume_temperature(move |value| sink.set(value));
    let resumes = Rc::new(Cell::new(0));
    let sink = resumes.clone();
    ui.on_resume_print(move || sink.set(sink.get() + 1));
    ui.show().unwrap();
    assert_eq!(
        decision.get(),
        -2,
        "opening the choice must not select a temperature"
    );
    ElementHandle::find_by_accessible_label(&ui, "Resume")
        .next()
        .unwrap()
        .invoke_accessible_default_action();
    assert_eq!(resumes.get(), 0);
    ElementHandle::find_by_accessible_label(&ui, "Resume at 250°")
        .next()
        .unwrap()
        .invoke_accessible_default_action();
    assert_eq!(decision.get(), 1);
    assert_eq!(
        resumes.get(),
        0,
        "confirmation goes through heating and state validation first"
    );
    assert!(ui.get_resume_busy());
    ui.set_operation_stage("temperature".into());
    ElementHandle::find_by_accessible_label(&ui, "Cancel")
        .next()
        .unwrap()
        .invoke_accessible_default_action();
    assert_eq!(decision.get(), -1);
    ui.set_operation_stage("temperature".into());
    ElementHandle::find_by_accessible_label(&ui, "Keep 120°")
        .next()
        .unwrap()
        .invoke_accessible_default_action();
    assert_eq!(
        decision.get(),
        0,
        "intentional low-temperature materials need an explicit choice"
    );
}
