//! Z-Mod's per-print external spool path; never change saved SILENT preferences.
use serde_json::{json, Value};

fn error(message: &str) -> moonraker::Error {
    moonraker::Error::Rpc {
        code: 400,
        message: message.into(),
    }
}

pub fn script(file: &str, status: &Value) -> Result<String, moonraker::Error> {
    if !status["zmod_color"].is_object() {
        return Err(error("External spool requires Z-Mod AD5X"));
    }
    if !matches!(
        status["print_stats"]["state"].as_str(),
        Some("standby" | "complete" | "cancelled")
    ) {
        return Err(error("Finish the current print before starting another"));
    }
    if file.is_empty()
        || file.starts_with('/')
        || file.split('/').any(|p| p == ".." || p.is_empty())
        || file
            .chars()
            .any(|c| c.is_control() || matches!(c, '"' | '\\' | ';' | '#'))
    {
        return Err(error("Unsupported print filename"));
    }
    let leveling = status["save_variables"]["variables"]["print_leveling"]
        .as_i64()
        .unwrap_or(0);
    if !(0..=1).contains(&leveling) {
        return Err(error("Unknown Z-Mod leveling preference"));
    }
    Ok(format!(
        "PRINT_PREPARED COMMAND=SET_ZCOLOR SILENT=2 LEVELING={leveling} FILENAME=\"{file}\""
    ))
}

pub async fn start(client: &moonraker::Client, file: &str) -> Result<(), moonraker::Error> {
    let (ifs, _) = crate::ifs::inspect(client).await?;
    if ifs.busy {
        return Err(error("Wait for the IFS operation to finish"));
    }
    let result = client
        .call(
            "printer.objects.query",
            json!({"objects": {
                "zmod_color": null, "print_stats": ["state"], "save_variables": ["variables"]
            }}),
        )
        .await?;
    client
        .gcode(&script(file, &result["status"])?)
        .await
        .map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_print_only_preserves_leveling_and_quotes_unicode_paths() {
        let status = json!({"zmod_color":{},"print_stats":{"state":"standby"},"save_variables":{"variables":{"print_leveling":1,"silent":0}}});
        assert_eq!(script("папка/Модель PETG.gcode", &status).unwrap(), "PRINT_PREPARED COMMAND=SET_ZCOLOR SILENT=2 LEVELING=1 FILENAME=\"папка/Модель PETG.gcode\"");
        for file in [
            "../x.gcode",
            "/x.gcode",
            "a\nM112",
            "a\" S=1",
            "a\\x",
            "a;M112",
        ] {
            assert!(script(file, &status).is_err(), "{file:?}");
        }
        let mut busy = status.clone();
        busy["print_stats"]["state"] = json!("paused");
        assert!(script("a.gcode", &busy).is_err());
        busy["print_stats"]["state"] = json!("printing");
        assert!(script("a.gcode", &busy).is_err());
        assert!(script("a.gcode", &json!({"print_stats":{"state":"standby"}})).is_err());
    }
}
