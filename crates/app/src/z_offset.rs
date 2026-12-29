//! Z-Mod writes the manual part of Z during SET_GCODE_OFFSET. Its end/cancel
//! macro clears only the live origin. Never write that zero back to the file.
use moonraker::{Client, Error};
use serde_json::{json, Value};

#[derive(Debug, PartialEq)]
pub enum Outcome {
    Saved(f64),
    Native,
    Unverified,
}

fn check(status: &Value, expected: f64) -> Outcome {
    match status["gcode_macro _SCREEN"]["screen"].as_bool() {
        Some(true) => return Outcome::Native,
        Some(false) => {}
        None => return Outcome::Unverified,
    }
    let vars = &status["save_variables"]["variables"];
    let (Some(saved), Some(temp), Some(live)) = (
        vars["gcode_offsets"]["z"].as_f64(),
        status["gcode_macro _TEST_POINT"]["temp_z_offset"].as_f64(),
        status["gcode_move"]["homing_origin"][2].as_f64(),
    ) else {
        return Outcome::Unverified;
    };
    // Rivet sends three decimal places. Compare with the value at the tap,
    // not just two potentially stale values returned by the same query.
    if (expected - live).abs() <= 0.00051 && (live - temp - saved).abs() <= 0.00051 {
        Outcome::Saved(saved)
    } else {
        Outcome::Unverified
    }
}

async fn read(client: &Client) -> Result<Value, Error> {
    let mut reply = client
        .call(
            "printer.objects.query",
            json!({"objects": {
                "gcode_macro _SCREEN": ["screen"],
                "gcode_macro _TEST_POINT": ["temp_z_offset"],
                "gcode_move": ["homing_origin"],
                "save_variables": ["variables"]
            }}),
        )
        .await?;
    Ok(reply["status"].take())
}

pub async fn verify(client: &Client, expected: f64, enable: &str) -> Result<Outcome, Error> {
    let mut status = read(client).await?;
    let result = check(&status, expected);
    if result == Outcome::Unverified {
        return Ok(result);
    }
    // SAVE_ZMOD_DATA also runs GET_ZMOD_DATA. Avoid rewriting global settings
    // and dumping the full configuration when reload is already enabled.
    if !enabled(&status) {
        client.gcode(enable).await?;
        status = read(client).await?;
        if !enabled(&status) {
            return Ok(Outcome::Unverified);
        }
        return Ok(check(&status, expected));
    }
    Ok(result)
}

fn enabled(status: &Value) -> bool {
    status["save_variables"]["variables"]["load_zoffset"].as_i64() == Some(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn printing() -> Value {
        json!({
            "gcode_macro _SCREEN":{"screen":false},
            "gcode_macro _TEST_POINT":{"temp_z_offset":0.025},
            "gcode_move":{"homing_origin":[0,0,-0.1]},
            "save_variables":{"variables":{"gcode_offsets":{"z":-0.125},"load_zoffset":1}}
        })
    }

    #[test]
    fn temporary_correction_is_not_part_of_next_print() {
        let mut s = printing();
        assert_eq!(check(&s, -0.1), Outcome::Saved(-0.125));
        assert_eq!(check(&s, -0.15), Outcome::Unverified);
        s["save_variables"]["variables"]["load_zoffset"] = json!(0);
        assert!(!enabled(&s));
        s["save_variables"]["variables"]["gcode_offsets"]["z"] = json!(-0.1);
        assert_eq!(check(&s, -0.1), Outcome::Unverified);
    }

    #[test]
    fn cancel_clears_live_origin_but_start_restores_manual_value() {
        let mut s = printing();
        s["gcode_move"]["homing_origin"][2] = json!(0);
        s["gcode_macro _TEST_POINT"]["temp_z_offset"] = json!(0);
        assert_eq!(check(&s, 0.0), Outcome::Unverified);
        assert_eq!(check(&s, -0.1), Outcome::Unverified);
        s["gcode_move"]["homing_origin"][2] = json!(-0.125);
        assert_eq!(check(&s, -0.125), Outcome::Saved(-0.125));
    }

    #[test]
    fn do_not_claim_native_or_missing_values_are_saved() {
        let mut s = printing();
        s["save_variables"] = Value::Null;
        assert_eq!(check(&s, -0.1), Outcome::Unverified);
        s["gcode_macro _SCREEN"]["screen"] = json!(true);
        assert_eq!(check(&s, -0.1), Outcome::Native);
    }
}
