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

#[test]
fn copy_requires_a_present_source_and_confirmation() {
    let ui = screen();
    let events = Rc::new(RefCell::new(Vec::new()));
    let sink = events.clone();
    ui.on_ifs_action(move |name, slot, value| {
        sink.borrow_mut()
            .push((name.to_string(), slot, value.to_string()))
    });
    let tap = |label| {
        ElementHandle::find_by_accessible_label(&ui, label)
            .next()
            .unwrap_or_else(|| panic!("missing {label}"))
            .invoke_accessible_default_action()
    };
    tap("Copy from…");
    assert_eq!(ui.get_screen().as_str(), "ifs-copy");
    tap("Slot 4");
    tap("Copy settings");
    assert_eq!(ui.get_ifs_copy_index(), -1);
    tap("Slot 3");
    ui.set_print_state("printing".into());
    tap("Copy settings");
    assert!(events.borrow().is_empty());
    ui.set_print_state("paused".into());
    tap("Copy settings");
    assert_eq!(
        &*events.borrow(),
        &[("copy-from".to_owned(), 1, "3".to_owned())]
    );
    assert_eq!(ui.get_screen().as_str(), "ifs");
}

#[test]
fn flight_follows_the_first_matching_physical_port() {
    use slint::Model;
    let ui = screen();
    let mut status: serde_json::Value = serde_json::from_str(include_str!(
        "../../model/tests/fixtures/ad5x/ifs-status.json"
    ))
    .unwrap();
    let rows = |value: &serde_json::Value| {
        rivet::ifs::show(&ui, &model::ifs::Status::from_status(value));
        ui.get_ifs_slots()
            .iter()
            .filter(|s| s.backup)
            .map(|s| (s.id, s.flight_rows))
            .collect::<Vec<_>>()
    };
    status["zmod_color"]["slots"][0]["Material"] = "PETG".into();
    status["zmod_color"]["slots"][0]["HEX"] = "161616".into();
    assert_eq!(rows(&status), [(1, -2), (3, 2)]);
    status["zmod_color"]["slots"][1]["HEX"] = "161616".into();
    assert_eq!(rows(&status), [(1, -2), (2, 0), (3, 2)]);
    status["zmod_color"]["slots"][0]["hasFilament"] = false.into();
    assert_eq!(rows(&status), [(2, -1), (3, 1)]);
    status["zmod_color"]["slots"][1]["hasFilament"] = false.into();
    assert!(rows(&status).is_empty());
}

#[test]
fn transfer_follows_the_previous_feed_across_the_sensor_gap() {
    let ui = screen();
    let transfer = ui.global::<rivet::IfsTransfer>();
    let mut status: serde_json::Value = serde_json::from_str(include_str!(
        "../../model/tests/fixtures/ad5x/ifs-status.json"
    ))
    .unwrap();
    let show = |v: &serde_json::Value| {
        rivet::ifs::show(&ui, &model::ifs::Status::from_status(v));
        (transfer.get_origin(), transfer.get_target())
    };
    status["zmod_color"]["slots"][1]["HEX"] = "161616".into();
    for (from, to) in [(2, 1), (1, 2)] {
        for case in ["match", "cancel", "offline", "different", "still_present"] {
            rivet::ifs::reset_feed(&ui);
            ui.set_print_state("printing".into());
            let mut s = status.clone();
            s["zmod_color"]["active_tool_id"] = from.into();
            assert_eq!(show(&s), (-1, -1));
            s["zmod_color"]["slots"][from as usize]["hasFilament"] =
                (case == "still_present").into();
            s["zmod_color"]["extruder_sensor"] = false.into();
            s["zmod_color"]["active_tool_id"] = (-1).into();
            assert_eq!(show(&s), (-1, -1));
            if case == "cancel" {
                ui.set_print_state("cancelled".into());
                show(&s);
                ui.set_print_state("printing".into());
            }
            if case == "offline" {
                ui.set_link_state("offline".into());
                show(&s);
                ui.set_link_state("ready".into());
            }
            if case == "different" {
                s["zmod_color"]["slots"][to as usize]["HEX"] = "161617".into();
            }
            s["zmod_color"]["extruder_sensor"] = true.into();
            s["zmod_color"]["active_tool_id"] = to.into();
            let expected = if case == "match" {
                (from, to)
            } else {
                (-1, -1)
            };
            assert_eq!(show(&s), expected, "{case}");
            assert_eq!(show(&s), expected);
        }
    }
}

#[test]
fn four_equal_slots_starting_at_three_follow_zmod_scan_order() {
    use slint::Model;
    let ui = screen();
    let mut status: serde_json::Value = serde_json::from_str(include_str!(
        "../../model/tests/fixtures/ad5x/ifs-status.json"
    ))
    .unwrap();
    for slot in status["zmod_color"]["slots"].as_array_mut().unwrap() {
        slot["Material"] = "PETG".into();
        slot["HEX"] = "45A8F9".into();
        slot["hasFilament"] = true.into();
    }
    for (from, to) in [(3, 1), (1, 2), (2, 4), (4, 0)] {
        status["zmod_color"]["active_tool_id"] = (from - 1).into();
        rivet::ifs::show(&ui, &model::ifs::Status::from_status(&status));
        let active = ui.get_ifs_slots().row_data((from - 1) as usize).unwrap();
        assert!(active.in_nozzle);
        assert_eq!(active.backup, to != 0);
        if to != 0 {
            assert_eq!(from - active.flight_rows, to);
        }
        status["zmod_color"]["slots"][(from - 1) as usize]["hasFilament"] = false.into();
    }
}
