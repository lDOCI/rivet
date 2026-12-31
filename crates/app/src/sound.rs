//! Use the firmware's audio path and avoid competing with its END_PRINT tune.
use serde_json::{json, Value};

/// Runtime values matter on Z-Mod: the MIDI call in _STOP is conditional.
pub struct Config {
    pub settings: Value,
    pub status: Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Completion {
    Rivet,
    Firmware,
    Muted,
}

fn is_zmod(settings: &Value) -> bool {
    settings.get("gcode_macro save_zmod_data").is_some()
        && settings.get("gcode_macro play_midi").is_some()
}

/// Query only objects that this firmware provides; Klipper Mod needs no extra call.
pub fn runtime_query(settings: &Value) -> Option<Value> {
    is_zmod(settings).then(|| {
        json!({"objects": {
            "save_variables": ["variables"],
            "gcode_macro PLAY_MIDI": ["mute"]
        }})
    })
}

impl Config {
    pub fn midi_end(&self) -> &str {
        self.status["save_variables"]["variables"]["midi_end"]
            .as_str()
            .unwrap_or_default()
    }

    pub fn firmware_muted(&self) -> bool {
        is_zmod(&self.settings)
            && self.status["gcode_macro PLAY_MIDI"]["mute"]
                .as_f64()
                .is_some_and(|mute| mute != 0.0)
    }

    pub fn completion(&self) -> Completion {
        if self.firmware_muted() {
            Completion::Muted
        } else if end_print_has_sound_with_state(
            &self.settings,
            is_zmod(&self.settings) && matches!(self.midi_end().trim(), "" | "0"),
        ) {
            Completion::Firmware
        } else {
            Completion::Rivet
        }
    }
}

// Z-Mod starts its MIDI player asynchronously. Never overwrite an existing
// file, and only remove the short-lived copy we created ourselves.
pub fn holiday_midi(cfg: &Config, directory: &std::path::Path) -> Option<std::path::PathBuf> {
    use std::io::Write;
    if !is_zmod(&cfg.settings) || cfg.completion() != Completion::Rivet {
        return None;
    }
    let path = directory.join("Rivet2027.mid");
    let mut file = std::fs::File::create_new(&path).ok()?;
    if file
        .write_all(include_bytes!("../../../assets/rivet-2027.mid"))
        .is_err()
    {
        let _ = std::fs::remove_file(&path);
        return None;
    }
    Some(path)
}

/// PLAY_MIDI's default file is defined by the firmware (different on each mod).
pub fn test_gcode(settings: &Value) -> &'static str {
    if is_zmod(settings) {
        // A short tone shipped by Z-Mod, instead of its long default melody.
        "PLAY_MIDI FILE=Tone1.mid"
    } else if settings.get("gcode_macro play_midi").is_some() {
        "PLAY_MIDI"
    } else {
        "M300 S1000 P500"
    }
}

/// Follow helper macros too: Z-Mod's end macro delegates to other macros.
/// Treat conditional sound as firmware-owned; its own mute settings must win.
#[cfg(test)]
fn end_print_has_sound(settings: &Value) -> bool {
    end_print_has_sound_with_state(settings, false)
}

fn end_print_has_sound_with_state(settings: &Value, skip_empty_zmod_midi: bool) -> bool {
    fn visit(
        settings: &Value,
        name: &str,
        seen: &mut Vec<String>,
        skip_empty_zmod_midi: bool,
    ) -> bool {
        let name = name.to_ascii_lowercase();
        if seen.contains(&name) {
            return false;
        }
        seen.push(name.clone());
        let Some(code) = settings[format!("gcode_macro {name}")]["gcode"].as_str() else {
            return false;
        };
        code.lines().any(|line| {
            let line = line.split(['#', ';']).next().unwrap_or_default().trim();
            let command = line.split_whitespace().next().unwrap_or_default();
            // Handle only Z-Mod's known conditional call. Other/custom audio
            // remains firmware-owned, even when midi_end is empty.
            if skip_empty_zmod_midi
                && name == "_stop"
                && code
                    .replace('"', "'")
                    .contains("printer.save_variables.variables['midi_end']")
                && matches!(
                    line.to_ascii_uppercase().as_str(),
                    "PLAY_MIDI FILE={ZMIDI_END}" | "PLAY_MIDI FILE=\"{ZMIDI_END}\""
                )
            {
                return false;
            }
            matches!(
                command.to_ascii_uppercase().as_str(),
                "PLAY_MIDI" | "M300" | "BEEP" | "TONE"
            ) || (command.eq_ignore_ascii_case("RUN_SHELL_COMMAND")
                && line.to_ascii_lowercase().contains("cmd=audio"))
                || visit(settings, command, seen, skip_empty_zmod_midi)
        })
    }
    visit(settings, "END_PRINT", &mut Vec::new(), skip_empty_zmod_midi)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn zmod(midi_end: Option<&str>, mute: u32) -> Config {
        // The conditional MIDI call used by Z-Mod's base.cfg _STOP helper.
        let settings = json!({
            "gcode_macro save_zmod_data": {"gcode": ""},
            "gcode_macro play_midi": {"gcode": "RUN_SHELL_COMMAND CMD=audio_midi"},
            "gcode_macro end_print": {"gcode": "_COMMON_END_PRINT\n_USER_END_PRINT"},
            "gcode_macro _common_end_print": {"gcode": "_STOP"},
            "gcode_macro _stop": {"gcode": "{% set zmidi_end = printer.save_variables.variables['midi_end']|default(\"\")|string %}\n{% if zmidi_end != \"\" %}\nPLAY_MIDI FILE={zmidi_end}\n{% endif %}"},
            "gcode_macro _user_end_print": {"gcode": ""}
        });
        let mut status = json!({
            "save_variables": {"variables": {}},
            "gcode_macro PLAY_MIDI": {"mute": mute}
        });
        if let Some(file) = midi_end {
            status["save_variables"]["variables"]["midi_end"] = json!(file);
        }
        Config { settings, status }
    }

    #[test]
    fn holiday_midi_respects_mute_firmware_and_existing_files() {
        let dir = std::env::temp_dir().join(format!("rivet-midi-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        assert!(holiday_midi(&zmod(None, 1), &dir).is_none());
        assert!(holiday_midi(&zmod(Some("custom.mid"), 0), &dir).is_none());
        let path = holiday_midi(&zmod(None, 0), &dir).unwrap();
        assert!(std::fs::read(&path).unwrap().starts_with(b"MThd"));
        std::fs::write(&path, b"existing").unwrap();
        assert!(holiday_midi(&zmod(None, 0), &dir).is_none());
        assert_eq!(std::fs::read(&path).unwrap(), b"existing");
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn zmod_empty_end_midi_gets_rivets_signal() {
        for file in [None, Some(""), Some("0")] {
            let cfg = zmod(file, 0);
            // This static test was the regression: it ignored the condition.
            assert!(end_print_has_sound(&cfg.settings));
            assert_eq!(cfg.completion(), Completion::Rivet);
            assert_eq!(test_gcode(&cfg.settings), "PLAY_MIDI FILE=Tone1.mid");
        }
    }

    #[test]
    fn zmod_configured_midi_prevents_two_players() {
        let cfg = zmod(Some("Print_End.mid"), 0);
        assert_eq!(cfg.completion(), Completion::Firmware);
    }

    #[test]
    fn unmute_takes_effect_without_a_restart_or_forcing_global_settings() {
        let mut cfg = zmod(Some(""), 1);
        assert!(cfg.firmware_muted());
        assert_eq!(cfg.completion(), Completion::Muted);
        cfg.status["gcode_macro PLAY_MIDI"]["mute"] = json!(0);
        assert!(!cfg.firmware_muted());
        assert_eq!(cfg.completion(), Completion::Rivet);
    }

    #[test]
    fn custom_end_audio_is_preserved_when_zmods_midi_is_empty() {
        let mut cfg = zmod(Some(""), 0);
        cfg.settings["gcode_macro _user_end_print"]["gcode"] = json!("M300 S440 P200");
        assert_eq!(cfg.completion(), Completion::Firmware);
        cfg.settings["gcode_macro _user_end_print"]["gcode"] = json!("");
        cfg.settings["gcode_macro _stop"]["gcode"] = json!("PLAY_MIDI FILE=custom.mid");
        assert_eq!(cfg.completion(), Completion::Firmware);
    }

    #[test]
    fn klipper_mod_already_plays_a_midi() {
        let cfg: Value = serde_json::from_str(include_str!(
            "../../model/tests/fixtures/ad5m-pro/configfile.json"
        ))
        .unwrap();
        let settings = &cfg["result"]["status"]["configfile"]["settings"];
        assert!(end_print_has_sound(settings));
        assert_eq!(test_gcode(settings), "PLAY_MIDI");
        assert!(runtime_query(settings).is_none());
        let cfg = Config {
            settings: settings.clone(),
            status: Value::Null,
        };
        assert_eq!(cfg.completion(), Completion::Firmware);
    }

    #[test]
    fn follows_helpers_and_stops_at_cycles() {
        let mut cfg = json!({
            "gcode_macro end_print": {"gcode": "_FINISH"},
            "gcode_macro _finish": {"gcode": "END_PRINT\nPLAY_MIDI FILE=test.mid"}
        });
        assert!(end_print_has_sound(&cfg));
        cfg["gcode_macro _finish"]["gcode"] = json!("END_PRINT\nM104 S0 ; PLAY_MIDI");
        assert!(!end_print_has_sound(&cfg));
        assert_eq!(test_gcode(&cfg), "M300 S1000 P500");
    }

    #[test]
    fn conditional_firmware_audio_keeps_its_own_mute_policy() {
        assert!(end_print_has_sound(&json!({
            "gcode_macro end_print": {"gcode": "{% if enabled %}\n M300 S440 P200\n{% endif %}"}
        })));
        assert!(!end_print_has_sound(&Value::Null));
    }
}
