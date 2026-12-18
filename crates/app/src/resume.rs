//! Compare the actual pause temperature with the active file before resuming.
use std::io::{self, BufRead, BufReader, Read};

use moonraker::{Client, Error};
use serde_json::{json, Value};
use std::time::Duration;

const QUERY_TIMEOUT: Duration = Duration::from_secs(5);

fn error(message: &str) -> Error {
    Error::Rpc {
        code: 400,
        message: message.into(),
    }
}

#[derive(Clone, Debug)]
pub struct Choice {
    pub confirmation: bool,
    pub saved: f64,
    pub suggested: f64,
    pub can_keep: bool,
    pub keep_temperature: f64,
    macro_object: String,
    value: Value,
    file: Value,
    position: Value,
    minimum: f64,
    maximum: f64,
}

impl Choice {
    fn from_status(
        object: &str,
        status: &Value,
        file_temp: Option<f64>,
    ) -> Result<Option<Self>, Error> {
        let value = &status[object]["last_extruder_temp"];
        let Some(restore) = value["restore"].as_bool() else {
            return Ok(None);
        };
        let Some(stored) = value["temp"].as_f64() else {
            return Ok(None);
        };
        let current = status["extruder"]["target"].as_f64().unwrap_or(0.0);
        let saved = if restore { stored } else { current };
        let config = &status["configfile"]["settings"]["extruder"];
        let minimum = config["min_extrude_temp"]
            .as_f64()
            .unwrap_or(170.0)
            .max(1.0);
        let maximum = config["max_temp"]
            .as_f64()
            .ok_or_else(|| error("Missing nozzle temperature limit before resume"))?;
        let valid = |t: f64| t.is_finite() && t >= minimum && t <= maximum;
        let file_temp = file_temp.filter(|t| valid(*t));
        // A filament loading preset can differ from the actual print target.
        // Prefer the file, and offer the current heater target as an explicit
        // alternative instead of silently adopting a purge temperature.
        let suggested = file_temp
            .or_else(|| valid(current).then_some(current))
            .or_else(|| valid(saved).then_some(saved))
            .ok_or_else(|| {
                error("Set the nozzle to the printing temperature, then press Resume again")
            })?;
        let confirmation =
            !(file_temp.is_some() && valid(saved) && (suggested - saved).abs() <= 1.0);
        let keep_temperature = if valid(current) { current } else { saved };
        Ok(Some(Self {
            confirmation,
            saved,
            suggested,
            can_keep: valid(keep_temperature) && (keep_temperature - suggested).abs() > 1.0,
            keep_temperature,
            macro_object: object.into(),
            value: value.clone(),
            file: status["virtual_sdcard"]["file_path"].clone(),
            position: status["virtual_sdcard"]["file_position"].clone(),
            minimum,
            maximum,
        }))
    }

    fn script(&self, temperature: f64, status: &Value) -> Result<String, Error> {
        if status["pause_resume"]["is_paused"].as_bool() != Some(true)
            || status[&self.macro_object]["last_extruder_temp"] != self.value
            || status["virtual_sdcard"]["file_path"] != self.file
            || status["virtual_sdcard"]["file_position"] != self.position
        {
            return Err(error("The paused print changed. Press Resume again"));
        }
        if !temperature.is_finite() || temperature < self.minimum || temperature > self.maximum {
            return Err(error("The resume temperature is outside the nozzle limits"));
        }
        let mut value = self.value.clone();
        value["temp"] = json!(temperature);
        if value.get("t0").is_some() {
            value["t0"] = json!(temperature);
        }
        let mut fields = Vec::new();
        for (key, v) in value
            .as_object()
            .ok_or_else(|| error("Invalid saved resume state"))?
        {
            if !key.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') {
                return Err(error("Unsupported saved resume field"));
            }
            let literal = match v {
                Value::Bool(true) => "True".into(),
                Value::Bool(false) => "False".into(),
                Value::Number(n) => n.to_string(),
                _ => {
                    return Err(error(
                        "Unsupported saved resume value; keeping the print paused",
                    ))
                }
            };
            fields.push(format!("'{key}': {literal}"));
        }
        let name = self.macro_object.split_once(' ').unwrap().1;
        if !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') {
            return Err(error("Unsupported resume macro name"));
        }
        Ok(format!(
            "SET_GCODE_VARIABLE MACRO={name} VARIABLE=last_extruder_temp VALUE=\"{{{}}}\"\nSET_HEATER_TEMPERATURE HEATER=extruder TARGET={temperature:.1}\nTEMPERATURE_WAIT SENSOR=extruder MINIMUM={:.1} MAXIMUM={:.1}\n",
            fields.join(", "), temperature - 2.0, temperature + 2.0,
        ))
    }
}

pub async fn inspect(client: &Client) -> Result<Option<Choice>, Error> {
    let list = client
        .call_timeout("printer.objects.list", Value::Null, QUERY_TIMEOUT)
        .await?;
    let Some(object) = list["objects"].as_array().and_then(|objects| {
        objects
            .iter()
            .filter_map(Value::as_str)
            .find(|s| s.eq_ignore_ascii_case("gcode_macro RESUME"))
    }) else {
        return Ok(None);
    };
    let mut objects = json!({"extruder":["target"],"configfile":["settings"],"virtual_sdcard":null,"pause_resume":["is_paused"]});
    objects[object] = json!(["last_extruder_temp"]);
    let reply = client
        .call_timeout(
            "printer.objects.query",
            json!({"objects":objects}),
            QUERY_TIMEOUT,
        )
        .await?;
    let status = &reply["status"];
    // Rivet runs on the printer. Stream the actual file up to the paused byte
    // position; no whole-file allocation and no dependence on volatile UI state.
    let file = status["virtual_sdcard"]["file_path"].as_str().map(|file| {
        let file = std::path::PathBuf::from(file);
        if file.is_absolute() {
            file
        } else {
            std::path::Path::new(
                status["configfile"]["settings"]["virtual_sdcard"]["path"]
                    .as_str()
                    .unwrap_or("/"),
            )
            .join(file)
        }
    });
    let position = status["virtual_sdcard"]["file_position"].as_u64();
    let temperature = tokio::task::spawn_blocking(move || {
        let file = std::fs::File::open(file?).ok()?;
        target_before(file, position?).ok().flatten()
    })
    .await
    .unwrap_or(None);
    Choice::from_status(object, status, temperature)
}

pub async fn prepare(client: &Client, choice: &Choice, keep: bool) -> Result<(), Error> {
    let mut objects = json!({"pause_resume":["is_paused"],"virtual_sdcard":null});
    objects[&choice.macro_object] = json!(["last_extruder_temp"]);
    let reply = client
        .call_timeout(
            "printer.objects.query",
            json!({"objects":objects}),
            QUERY_TIMEOUT,
        )
        .await?;
    let temperature = if keep {
        choice.keep_temperature
    } else {
        choice.suggested
    };
    let code = choice.script(temperature, &reply["status"])?;
    tracing::info!(
        saved = choice.saved,
        temperature,
        keep,
        "confirmed resume temperature"
    );
    client.gcode(&code).await
}

/// Bound both memory and the read to the paused position, in bytes.
pub fn target_before(reader: impl Read, mut position: u64) -> io::Result<Option<f64>> {
    let mut reader = BufReader::new(reader);
    let mut line = Vec::new();
    let mut oversized = false;
    let mut target = None;
    while position > 0 {
        let bytes = reader.fill_buf()?;
        if bytes.is_empty() {
            break;
        }
        let count = (bytes.len() as u64).min(position) as usize;
        for &b in &bytes[..count] {
            if b == b'\n' {
                if !oversized {
                    apply_line(&line, &mut target);
                }
                line.clear();
                oversized = false;
            } else if line.len() < 8192 {
                line.push(b);
            } else {
                oversized = true;
            }
        }
        reader.consume(count);
        position -= count as u64;
    }
    Ok(target)
}

fn apply_line(line: &[u8], target: &mut Option<f64>) {
    let line = String::from_utf8_lossy(line);
    let line = line
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_uppercase();
    if line.starts_with("M104") || line.starts_with("M109") {
        let tail = &line[4..];
        if tail.starts_with(|c: char| c.is_ascii_digit()) {
            return;
        }
        let param = |name: &str| {
            tail.split_whitespace()
                .find_map(|s| s.strip_prefix(name).and_then(|v| v.parse::<f64>().ok()))
        };
        if param("T").is_some_and(|t| t != 0.0) {
            *target = None;
            return;
        }
        *target = param("S").or_else(|| param("R"));
    } else if line.starts_with("START_PRINT ") || line.starts_with("PRINT_START ") {
        *target = line.split_whitespace().find_map(|s| {
            s.strip_prefix("EXTRUDER_TEMP=")
                .and_then(|v| v.parse().ok())
        });
    } else if line.starts_with("SET_HEATER_TEMPERATURE ")
        && line.split_whitespace().any(|s| s == "HEATER=EXTRUDER")
    {
        *target = line
            .split_whitespace()
            .find_map(|s| s.strip_prefix("TARGET=").and_then(|v| v.parse().ok()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status(zmod: bool) -> Value {
        let mut value = json!({"restore":true,"temp":120.0});
        if zmod {
            value = json!({"restore":true,"temp":120.0,"heater_bed_temp":75,"fan_speed":0.4,"x":10,"y":20,"t":0,"t0":120,"t1":0,"t2":0,"t3":0});
        }
        json!({"gcode_macro RESUME":{"last_extruder_temp":value},"extruder":{"target":0},"configfile":{"settings":{"extruder":{"min_extrude_temp":100,"max_temp":300}}},"virtual_sdcard":{"file_path":"/gcodes/print.gcode","file_position":42},"pause_resume":{"is_paused":true}})
    }

    #[test]
    fn replayed_pause_at_120_requires_choice_and_repairs_only_temperature_on_both_mods() {
        for zmod in [false, true] {
            let s = status(zmod);
            let choice = Choice::from_status("gcode_macro RESUME", &s, Some(250.0))
                .unwrap()
                .unwrap();
            assert_eq!(choice.suggested, 250.0);
            let code = choice.script(250.0, &s).unwrap();
            assert!(code.contains("'temp': 250.0"));
            assert!(code.contains(
                "TARGET=250.0\nTEMPERATURE_WAIT SENSOR=extruder MINIMUM=248.0 MAXIMUM=252.0"
            ));
            assert!(!code.contains("SAVE_VARIABLE"));
            if zmod {
                for field in [
                    "'heater_bed_temp': 75",
                    "'fan_speed': 0.4",
                    "'x': 10",
                    "'t0': 250.0",
                    "'t1': 0",
                ] {
                    assert!(code.contains(field), "{field}");
                }
            }
            let mut changed = s.clone();
            changed["pause_resume"]["is_paused"] = json!(false);
            assert!(choice.script(250.0, &changed).is_err());
            changed = s.clone();
            changed["virtual_sdcard"]["file_position"] = json!(43);
            assert!(choice.script(250.0, &changed).is_err());
            changed = s.clone();
            changed["gcode_macro RESUME"]["last_extruder_temp"]["temp"] = json!(200);
            assert!(choice.script(250.0, &changed).is_err());
            assert!(choice.script(400.0, &s).is_err());
            assert!(choice.script(0.0, &s).is_err());
            assert!(
                choice.script(120.0, &s).unwrap().contains("TARGET=120.0"),
                "an intentional low-temperature choice is explicit"
            );
        }
    }

    #[test]
    fn normal_pause_and_intentionally_cold_file_keep_their_temperature() {
        let mut s = status(false);
        s["gcode_macro RESUME"]["last_extruder_temp"]["temp"] = json!(250.0);
        let normal = Choice::from_status("gcode_macro RESUME", &s, Some(250.0))
            .unwrap()
            .unwrap();
        assert!(!normal.confirmation);
        assert!(normal
            .script(250.0, &s)
            .unwrap()
            .contains("TEMPERATURE_WAIT SENSOR=extruder MINIMUM=248.0 MAXIMUM=252.0"));
        s["gcode_macro RESUME"]["last_extruder_temp"]["temp"] = json!(120.0);
        assert!(
            !Choice::from_status("gcode_macro RESUME", &s, Some(120.0))
                .unwrap()
                .unwrap()
                .confirmation
        );
        s["extruder"]["target"] = json!(240.0);
        let choice = Choice::from_status("gcode_macro RESUME", &s, Some(250.0))
            .unwrap()
            .unwrap();
        assert_eq!(
            choice.suggested, 250.0,
            "a loading preset must not replace the file's print temperature"
        );
        assert_eq!(choice.keep_temperature, 240.0);
        assert!(choice.can_keep);
        s["gcode_macro RESUME"]["last_extruder_temp"]["restore"] = json!(false);
        let no_restore = Choice::from_status("gcode_macro RESUME", &s, Some(250.0))
            .unwrap()
            .unwrap();
        assert!(no_restore
            .script(250.0, &s)
            .unwrap()
            .contains("'restore': False"));
    }

    #[test]
    fn active_file_temperature_stops_at_the_pause_and_ignores_comments_and_future_commands() {
        let prefix="; M104 S120\nSTART_PRINT EXTRUDER_TEMP=255 BED_TEMP=75\nM104 S255\nG1 X1\nM104 S250\nM25\n";
        let file = format!("{prefix}M104 S0\n");
        assert_eq!(
            target_before(file.as_bytes(), prefix.len() as u64).unwrap(),
            Some(250.0)
        );
        assert_eq!(
            target_before(b"M104 S120\nM25\n".as_slice(), 14).unwrap(),
            Some(120.0)
        );
        let long = format!(";{}\nM104 S250\n", "x".repeat(100_000));
        assert_eq!(
            target_before(long.as_bytes(), long.len() as u64).unwrap(),
            Some(250.0)
        );
    }
}
