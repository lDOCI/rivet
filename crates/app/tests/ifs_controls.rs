use i_slint_backend_testing::ElementHandle;
use rivet::AppWindow;
use slint::ComponentHandle;
use std::{cell::RefCell, rc::Rc};
fn screen() -> AppWindow {
    i_slint_backend_testing::init_no_event_loop();
    let ui = AppWindow::new().unwrap();
    rivet::apply_language("en");
    ui.set_link_state("ready".into());
    ui.set_print_state("paused".into());
    ui.set_screen("ifs".into());
    let status = serde_json::from_str(include_str!(
        "../../model/tests/fixtures/ad5x/ifs-status.json"
    ))
    .unwrap();
    rivet::ifs::show(&ui, &model::ifs::Status::from_status(&status));
    ui.show().unwrap();
    ui
}
#[test]
fn spoolman_requires_both_service_and_firmware_support() {
    let ui = screen();
    assert!(ElementHandle::find_by_accessible_label(&ui, "Spoolman")
        .next()
        .is_none());
    ui.set_has_spoolman(true);
    assert!(ElementHandle::find_by_accessible_label(&ui, "Spoolman")
        .next()
        .is_some());
    ui.set_ifs_afc(false);
    assert!(ElementHandle::find_by_accessible_label(&ui, "Spoolman")
        .next()
        .is_none());
}
#[test]
fn load_and_unload_cannot_be_started_while_busy_or_printing() {
    let ui = screen();
    let events = Rc::new(RefCell::new(Vec::new()));
    let sink = events.clone();
    ui.on_ifs_action(move |name, slot, _| sink.borrow_mut().push((name.to_string(), slot)));
    let tap = |label| {
        ElementHandle::find_by_accessible_label(&ui, label)
            .next()
            .unwrap()
            .invoke_accessible_default_action()
    };
    tap("Load");
    assert_eq!(&*events.borrow(), &[("load".to_owned(), 1)]);
    ui.set_extrude_busy(true);
    tap("Load");
    tap("Unload");
    assert_eq!(events.borrow().len(), 1);
    ui.set_extrude_busy(false);
    ui.set_ifs_start_busy(true);
    tap("Load");
    tap("Unload");
    assert_eq!(events.borrow().len(), 1);
    ui.set_ifs_start_busy(false);
    ui.set_print_state("printing".into());
    tap("Load");
    assert_eq!(events.borrow().len(), 1);
    ui.set_print_state("paused".into());
    ui.set_ifs_selected(3);
    tap("Load");
    assert_eq!(events.borrow().len(), 1);
}

#[test]
fn home_slot_shortcut_opens_ifs_without_starting_motion() {
    let ui = screen();
    // Real AD5X startup: native HTTP discovery has not run, UART is online.
    let mut status: serde_json::Value = serde_json::from_str(include_str!(
        "../../model/tests/fixtures/ad5x/ifs-status.json"
    ))
    .unwrap();
    status["zmod_color"]["ifs"] = serde_json::json!(false);
    rivet::ifs::show(&ui, &model::ifs::Status::from_status(&status));
    let events = Rc::new(RefCell::new(Vec::new()));
    let sink = events.clone();
    ui.on_ifs_action(move |name, slot, _| sink.borrow_mut().push((name.to_string(), slot)));
    for state in ["standby", "printing"] {
        ui.set_print_state(state.into());
        ui.set_screen("home".into());
        ElementHandle::find_by_accessible_label(&ui, "Slot 1 PLA")
            .next()
            .expect("IFS shortcut on the AD5X home screen")
            .invoke_accessible_default_action();
        assert_eq!(ui.get_screen().as_str(), "ifs");
        assert_eq!(ui.get_ifs_selected(), 0);
        assert!(
            events.borrow().is_empty(),
            "the shortcut must never move filament"
        );
    }
    ui.set_has_ifs(false);
    ui.set_screen("home".into());
    assert!(ElementHandle::find_by_accessible_label(&ui, "IFS")
        .next()
        .is_none());
}

#[test]
fn loaded_slot_needs_confirmation_and_palette_reuses_the_picker() {
    let ui = screen();
    let events = Rc::new(RefCell::new(Vec::new()));
    let sink = events.clone();
    ui.on_ifs_action(move |name, slot, _| sink.borrow_mut().push((name.to_string(), slot)));
    let tap = |label| {
        ElementHandle::find_by_accessible_label(&ui, label)
            .next()
            .unwrap()
            .invoke_accessible_default_action()
    };
    tap("Already loaded");
    assert!(events.borrow().is_empty());
    assert_eq!(ui.get_overlay().as_str(), "ifs-mark-loaded");
    tap("Use slot 1");
    assert_eq!(&*events.borrow(), &[("mark-loaded".to_owned(), 1)]);
    tap("Colour");
    assert_eq!(ui.get_screen().as_str(), "ifs-color");
    assert_eq!(ui.get_ifs_edit_slot(), 1);
    let colours = Rc::new(RefCell::new(Vec::new()));
    let output = colours.clone();
    ui.on_ifs_color(move |id, c| output.borrow_mut().push((id, c)));
    tap("Your own");
    assert_eq!(ui.get_screen().as_str(), "ifs-custom");
    // The header's Back button handles pointer events only.
    use slint::platform::{PointerEventButton, WindowEvent};
    ui.window().set_size(slint::PhysicalSize::new(800, 480));
    let position = slint::LogicalPosition::new(140., 46.);
    let button = PointerEventButton::Left;
    ui.window()
        .dispatch_event(WindowEvent::PointerPressed { position, button });
    ui.window()
        .dispatch_event(WindowEvent::PointerReleased { position, button });
    assert_eq!(ui.get_screen().as_str(), "ifs-color");
    assert!(colours.borrow().is_empty());
    tap("Red");
    assert_eq!(ui.get_screen().as_str(), "ifs");
    assert_eq!(
        &*colours.borrow(),
        &[(1, slint::Color::from_rgb_u8(247, 34, 36))]
    );
}

#[test]
fn stale_channel_does_not_fill_empty_slot_or_prevent_residual_unload() {
    use slint::Model;
    let ui = screen();
    let mut status: serde_json::Value = serde_json::from_str(include_str!(
        "../../model/tests/fixtures/ad5x/ifs-status.json"
    ))
    .unwrap();
    ui.set_ifs_selected(2);
    let events = Rc::new(RefCell::new(Vec::new()));
    let sink = events.clone();
    ui.on_ifs_action(move |name, slot, _| sink.borrow_mut().push((name.to_string(), slot)));
    for sensor in [serde_json::json!(false), serde_json::Value::Null] {
        status["zmod_color"]["slots"][2]["hasFilament"] = sensor;
        rivet::ifs::show(&ui, &model::ifs::Status::from_status(&status));
        let slot = ui.get_ifs_slots().row_data(2).unwrap();
        assert!(!slot.present && !slot.in_nozzle);
    }
    ElementHandle::find_by_accessible_label(&ui, "Unload")
        .next()
        .unwrap()
        .invoke_accessible_default_action();
    assert_eq!(&*events.borrow(), &[("unload".to_owned(), 3)]);
    status["zmod_color"]["active_tool_id"] = serde_json::json!(0);
    rivet::ifs::show(&ui, &model::ifs::Status::from_status(&status));
    assert!(ui.get_ifs_slots().row_data(0).unwrap().in_nozzle);
}

#[test]
fn external_spool_is_only_armed_from_idle_and_does_not_move_filament() {
    let ui = screen();
    ui.set_screen("ifs-external".into());
    let tap = |label| {
        ElementHandle::find_by_accessible_label(&ui, label)
            .next()
            .unwrap()
            .invoke_accessible_default_action()
    };
    tap("Use for the next print");
    assert!(!ui.get_ifs_external_next());
    ui.set_print_state("standby".into());
    tap("Use for the next print");
    assert!(ui.get_ifs_external_next());
    tap("Use normal printer settings");
    assert!(!ui.get_ifs_external_next());
}
