//! Temporarily suspend filament alarms for manual feed/retract, on either mod.
use serde_json::{json, Value};

pub fn query(objects: &Value) -> Value {
    let mut fields = serde_json::Map::new();
    fields.insert("print_stats".into(), json!(["state"]));
    fields.insert("configfile".into(), json!(["settings"]));
    for name in objects
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        if is_sensor(name) {
            fields.insert(name.into(), json!(["enabled"]));
        }
    }
    json!({"objects": fields})
}

fn is_sensor(name: &str) -> bool {
    name.starts_with("filament_switch_sensor ") || name.starts_with("filament_motion_sensor ")
}

/// Record only enabled sensors: restoring must preserve the user's disabled ones.
pub fn enabled(status: &Value) -> Result<Vec<String>, moonraker::Error> {
    let error = |message: &str| moonraker::Error::Rpc {
        code: 400,
        message: message.into(),
    };
    let print_state = status["print_stats"]["state"]
        .as_str()
        .ok_or_else(|| error("Missing print state before manual filament motion"))?;
    if print_state == "printing" {
        // Preserve the existing manual-control behavior during a print, but
        // never suspend its filament protection.
        return Ok(Vec::new());
    }
    let mut sensors = Vec::new();
    for (object, state) in status
        .as_object()
        .ok_or_else(|| error("Missing filament sensor status"))?
    {
        if !is_sensor(object) {
            continue;
        }
        let name = object.split_once(' ').unwrap().1;
        if name.is_empty()
            || !name
                .chars()
                .all(|c| c.is_alphanumeric() || "_-. ".contains(c))
        {
            return Err(error("Unsupported filament sensor name"));
        }
        match state["enabled"].as_bool() {
            Some(true) => sensors.push(name.into()),
            Some(false) => {}
            None => return Err(error("Missing filament sensor enabled state")),
        }
    }
    Ok(sensors)
}

/// Bypass a firmware wrapper that saves ENABLE as a persistent preference.
/// Z-Mod, for example, renames the original command to _SET_FILAMENT_SENSOR.
pub fn command(status: &Value) -> Result<&str, moonraker::Error> {
    let wrapper = &status["configfile"]["settings"]["gcode_macro set_filament_sensor"];
    if wrapper.is_null() {
        return Ok("SET_FILAMENT_SENSOR");
    }
    let alias = wrapper["rename_existing"].as_str().unwrap_or_default();
    if alias.is_empty()
        || !alias
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_')
    {
        return Err(moonraker::Error::Rpc {
            code: 400,
            message: "Cannot find the original filament sensor command".into(),
        });
    }
    Ok(alias)
}

pub fn suspend(sensors: &[String], command: &str) -> String {
    set(sensors, command, false)
}
pub fn script(sensors: &[String], command: &str, motion: &str) -> String {
    format!(
        "{}{motion}\n{}",
        suspend(sensors, command),
        restore(sensors, command)
    )
}
pub fn restore(sensors: &[String], command: &str) -> String {
    format!("M400\n{}", set(sensors, command, true))
}
fn set(sensors: &[String], command: &str, enabled: bool) -> String {
    sensors
        .iter()
        .map(|name| {
            format!(
                "{command} SENSOR={} ENABLE={}\n",
                serde_json::to_string(name).unwrap(),
                u8::from(enabled)
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn motion_and_sensor_restoration_are_separate_gcode_lines() {
        let motion =
            "SAVE_GCODE_STATE NAME=RIVET\nM83\nG1 E40 F300\nM400\nRESTORE_GCODE_STATE NAME=RIVET";
        for sensors in [vec![], vec!["runout_sensor".into()]] {
            let code = script(&sensors, "SET_FILAMENT_SENSOR", motion);
            let lines: Vec<_> = code.lines().collect();
            let restore_index = lines
                .iter()
                .position(|line| *line == "RESTORE_GCODE_STATE NAME=RIVET")
                .unwrap();
            assert_eq!(lines[restore_index + 1], "M400");
            assert!(!code.contains("RIVETM400"));
            if !sensors.is_empty() {
                assert_eq!(
                    lines[0],
                    "SET_FILAMENT_SENSOR SENSOR=\"runout_sensor\" ENABLE=0"
                );
                assert_eq!(
                    lines[restore_index + 2],
                    "SET_FILAMENT_SENSOR SENSOR=\"runout_sensor\" ENABLE=1"
                );
            }
        }
    }
    #[test]
    fn both_mods_and_multiple_sensors_keep_previous_states() {
        for names in [
            ["e0_sensor", "ifs_motion_sensor"],
            ["runout_sensor", "encoder"],
        ] {
            let status = json!({
                "print_stats": {"state":"paused"},
                format!("filament_switch_sensor {}",names[0]): {"enabled":true},
                format!("filament_motion_sensor {}",names[1]): {"enabled":true},
                "filament_switch_sensor user_disabled": {"enabled":false}
            });
            let sensors = enabled(&status).unwrap();
            assert_eq!(sensors.len(), 2);
            let settings = json!({"configfile":{"settings":{"gcode_macro set_filament_sensor":{"rename_existing":"_SET_FILAMENT_SENSOR"}}}});
            let plain = json!({});
            let command = if names[0] == "e0_sensor" {
                command(&settings).unwrap()
            } else {
                command(&plain).unwrap()
            };
            let begin = suspend(&sensors, command);
            let end = restore(&sensors, command);
            assert!(begin.starts_with(command));
            assert!(!begin.contains("SAVE_VARIABLE"));
            for name in names {
                assert!(begin.contains(&format!("SENSOR=\"{name}\" ENABLE=0")));
                assert!(end.contains(&format!("SENSOR=\"{name}\" ENABLE=1")));
            }
            assert!(end.starts_with("M400\n"));
            assert!(!end.contains("user_disabled"));
        }
    }
    #[test]
    fn only_actual_objects_are_queried_and_printing_cannot_disable_protection() {
        let q = query(&json!([
            "extruder",
            "filament_switch_sensor a",
            "filament_motion_sensor b"
        ]));
        assert_eq!(q["objects"].as_object().unwrap().len(), 4);
        assert!(enabled(&json!({"print_stats":{"state":"printing"}, "filament_switch_sensor runout":{"enabled":true}})).unwrap().is_empty());
        assert!(enabled(&json!({"filament_switch_sensor a":{}})).is_err());
        assert!(enabled(&json!({"filament_switch_sensor a\nM112":{"enabled":true}})).is_err());
        assert!(enabled(&json!({"print_stats":{"state":"standby"}}))
            .unwrap()
            .is_empty());
    }
    #[test]
    fn original_command_from_real_klipper_mod_configuration() {
        let cfg: Value = serde_json::from_str(include_str!(
            "../../model/tests/fixtures/ad5m-pro/configfile.json"
        ))
        .unwrap();
        let status = &cfg["result"]["status"];
        assert_eq!(command(status).unwrap(), "SET_FILAMENT_SENSOR");
        assert!(command(
            &json!({"configfile":{"settings":{"gcode_macro set_filament_sensor":{}}}})
        )
        .is_err());
    }
}
