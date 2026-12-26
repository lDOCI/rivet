use model::{subscription_for, PrinterState};
use serde_json::{json, Value};
#[test]
fn ad5x_status_deltas_preserve_slots_and_clear_an_empty_extruder() {
    let mut state = PrinterState::default();
    let status: Value =
        serde_json::from_str(include_str!("fixtures/ad5x/ifs-status.json")).unwrap();
    state.apply_status(status);
    assert!(state
        .snapshot()
        .ifs
        .slots
        .iter()
        .any(|s| s.id == 3 && s.active));
    state.apply_status(json!({"zmod_color":{"extruder_sensor":false},"zmod_ifs":{"State":22}}));
    let s = state.snapshot();
    assert_eq!(s.ifs.slots.len(), 4);
    assert!(!s.ifs.slots.iter().any(|s| s.active));
    assert!(s.ifs.busy);
}
#[test]
fn ad5x_force_reading_is_grams_and_sensor_errors_are_not_weights() {
    let mut state = PrinterState::default();
    state.apply_status(json!({"temperature_sensor weightValue":{"temperature":128.5}}));
    assert_eq!(state.snapshot().load_g, Some(128.5));
    state.apply_status(json!({"temperature_sensor weightValue":{"temperature":-199.0}}));
    assert_eq!(state.snapshot().load_g, None);
}
#[test]
fn only_installed_ad5x_sensors_and_ifs_objects_are_subscribed() {
    let names = [
        "zmod_color",
        "zmod_ifs",
        "AFC",
        "AFC_lane lane1",
        "temperature_sensor weightValue",
        "temperature_sensor head",
    ]
    .map(str::to_owned);
    let sub = subscription_for(&names);
    for name in names {
        assert!(sub["objects"].get(&name).is_some(), "{name}");
    }
    let ordinary = subscription_for(&[]);
    assert!(ordinary["objects"].get("zmod_ifs").is_none());
}

#[test]
fn print_switches_slot_only_after_the_sensor_and_tool_agree() {
    let mut state = PrinterState::default();
    let mut initial: Value =
        serde_json::from_str(include_str!("fixtures/ad5x/ifs-status.json")).unwrap();
    initial["print_stats"] = json!({"state":"printing"});
    state.apply_status(initial);
    let active = |s: &PrinterState| {
        s.snapshot()
            .ifs
            .slots
            .iter()
            .filter(|x| x.active)
            .map(|x| x.id)
            .collect::<Vec<_>>()
    };
    assert_eq!(active(&state), [3]);
    state.apply_status(json!({"zmod_color":{"extruder_sensor":false, "active_tool_id":-1}}));
    assert!(active(&state).is_empty());
    state.apply_status(json!({"zmod_color":{"channel":2, "active_tool_id":1}}));
    assert!(active(&state).is_empty());
    state.apply_status(json!({"zmod_color":{"extruder_sensor":true}}));
    assert_eq!(active(&state), [2]);
    state.apply_status(json!({"zmod_color":{"active_tool_id":0, "channel":1}}));
    assert_eq!(active(&state), [1]);
    state.apply_status(json!({"zmod_color":{"active_tool_id":-1}}));
    assert!(active(&state).is_empty());
}
