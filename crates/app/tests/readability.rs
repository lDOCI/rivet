use i_slint_backend_testing::ElementHandle;
use rivet::AppWindow;
use slint::ComponentHandle;
use std::{cell::RefCell, rc::Rc};

#[test]
fn large_text_switch_updates_layout_contrast_and_saved_flag_and_can_be_reversed() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = AppWindow::new().unwrap();
    rivet::apply_language("en");
    ui.set_link_state("ready".into());
    ui.set_screen("set-screen".into());
    rivet::theme::apply(&ui, 0, 0);
    ui.show().unwrap();
    let normal_ink = ui.global::<rivet::Tokens>().get_text_dim();
    let normal_caption = ui.global::<rivet::Tokens>().get_caption();
    let saved = Rc::new(RefCell::new(Vec::new()));
    let sink = saved.clone();
    ui.on_setting_changed(move |key, value| {
        sink.borrow_mut().push((key.to_string(), value.to_string()))
    });
    let weak = ui.as_weak();
    ui.on_theme_pick(move |accent, base| {
        rivet::theme::apply(&weak.upgrade().unwrap(), accent as usize, base as usize);
    });
    assert!(!ui.get_large_text());
    let toggle = || {
        ElementHandle::find_by_accessible_label(&ui, "Large text")
            .next()
            .unwrap()
            .invoke_accessible_default_action();
    };
    toggle();
    assert!(ui.get_large_text());
    assert!(ui.global::<rivet::Tokens>().get_caption() > normal_caption);
    assert_ne!(ui.global::<rivet::Tokens>().get_text_dim(), normal_ink);
    assert!(saved.borrow().contains(&("large_text".into(), "1".into())));
    toggle();
    assert!(!ui.get_large_text());
    assert_eq!(ui.global::<rivet::Tokens>().get_caption(), normal_caption);
    assert_eq!(ui.global::<rivet::Tokens>().get_text_dim(), normal_ink);
    assert!(saved.borrow().contains(&("large_text".into(), "0".into())));
}

#[test]
fn pinned_pid_action_is_unique_keeps_both_heaters_and_blocks_another_run() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = AppWindow::new().unwrap();
    rivet::apply_language("en");
    ui.set_link_state("ready".into());
    ui.set_large_text(true);
    ui.set_screen("pid".into());
    ui.set_pid_heater(2);
    ui.set_pid_temp(250.0);
    ui.set_pid_bed_temp(80.0);
    ui.show().unwrap();
    let scripts = Rc::new(RefCell::new(Vec::new()));
    let sink = scripts.clone();
    ui.on_calibrate(move |script| sink.borrow_mut().push(script.to_string()));
    // The accessible tree includes both the button and its text label.
    // Invoking all matching nodes must still produce only one action.
    let start = || {
        for element in ElementHandle::find_by_accessible_label(&ui, "Start") {
            element.invoke_accessible_default_action();
        }
    };
    start();
    assert_eq!(scripts.borrow().len(), 1);
    assert!(scripts.borrow()[0].contains("PID_CALIBRATE HEATER=extruder TARGET=250"));
    assert!(scripts.borrow()[0].contains("PID_CALIBRATE HEATER=heater_bed TARGET=80"));
    ui.set_calib_busy(true);
    start();
    assert_eq!(scripts.borrow().len(), 1);
}

#[test]
fn print_shortcuts_are_independent_and_light_follows_printer_state() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = AppWindow::new().unwrap();
    rivet::apply_language("en");
    ui.set_link_state("ready".into());
    ui.set_screen("set-screen".into());
    ui.set_has_part_fan(true);
    ui.set_has_light(true);
    ui.show().unwrap();
    let saved = Rc::new(RefCell::new(Vec::new()));
    let sink = saved.clone();
    ui.on_setting_changed(move |key, value| {
        sink.borrow_mut().push((key.to_string(), value.to_string()))
    });
    let click = |label: &str| {
        ElementHandle::find_by_accessible_label(&ui, label)
            .next()
            .unwrap()
            .invoke_accessible_default_action();
    };
    assert!(!ui.get_show_print_fan() && !ui.get_show_print_light());
    assert!(!ui.get_show_ambient_fan());
    click("Fan on screensaver");
    assert!(ui.get_show_ambient_fan() && !ui.get_show_print_fan());
    assert_eq!(
        saved.borrow().last(),
        Some(&("show_ambient_fan".into(), "1".into()))
    );
    for enabled in [true, false, true] {
        let value = if enabled { "1" } else { "0" };
        click("Print light shortcut");
        assert_eq!(ui.get_show_print_light(), enabled);
        assert_ne!(ui.get_show_print_fan(), enabled);
        assert_eq!(
            saved.borrow().last(),
            Some(&("show_print_light".into(), value.into()))
        );
        click("Print fan indicator");
        assert_eq!(ui.get_show_print_fan(), enabled);
        assert_eq!(
            saved.borrow().last(),
            Some(&("show_print_fan".into(), value.into()))
        );
    }

    assert!(ui.get_show_ambient_fan());
    click("Fan on screensaver");
    assert!(!ui.get_show_ambient_fan() && ui.get_show_print_fan());
    assert_eq!(
        saved.borrow().last(),
        Some(&("show_ambient_fan".into(), "0".into()))
    );
    let levels = Rc::new(RefCell::new(Vec::new()));
    let out = levels.clone();
    ui.on_set_light_level(move |level| out.borrow_mut().push(level));
    ui.set_screen("home".into());
    ui.set_print_state("printing".into());
    ui.set_light_on(true);
    click("Light");
    ui.set_light_on(false);
    ui.set_print_state("paused".into());
    ui.set_large_text(true);
    click("Light");
    assert_eq!(*levels.borrow(), [0.0, 100.0]);
    ui.set_has_light(false);
    assert!(ElementHandle::find_by_accessible_label(&ui, "Light")
        .next()
        .is_none());
}
