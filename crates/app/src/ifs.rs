//! The firmware owns IFS heating, cutter, sensors and motion.
use model::ifs::Status;
use serde_json::Value;
use slint::{ComponentHandle, Model, ModelRc, VecModel};

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Load,
    Unload,
    Material,
    Color,
    SetColor(String),
    CopyFrom(i32),
    MarkLoaded,
    Spool(i32),
    ClearError,
}
impl Action {
    pub fn parse(action: &str, value: &str) -> Option<Self> {
        Some(match action {
            "load" => Self::Load,
            "unload" => Self::Unload,
            "material" => Self::Material,
            "color" => Self::Color,
            "copy-from" => Self::CopyFrom(value.parse().ok()?),
            "set-color" => Self::SetColor(model::ifs::hex(value)?),
            "mark-loaded" => Self::MarkLoaded,
            "spool" => Self::Spool(if value == "spool-clear" {
                0
            } else {
                value.strip_prefix("spool:").unwrap_or(value).parse().ok()?
            }),
            "clear-error" => Self::ClearError,
            _ => return None,
        })
    }
    pub fn operation(&self) -> crate::operation::Kind {
        self.motion().unwrap_or(crate::operation::Kind::Configure)
    }
    pub fn motion(&self) -> Option<crate::operation::Kind> {
        match self {
            Self::Load => Some(crate::operation::Kind::Load),
            Self::Unload => Some(crate::operation::Kind::Unload),
            _ => None,
        }
    }
}
pub fn is_motion(script: &str) -> bool {
    script.lines().any(|line| {
        matches!(
            line.split_whitespace()
                .next()
                .unwrap_or("")
                .to_ascii_uppercase()
                .as_str(),
            "IN_ZCOLOR"
                | "CHANGE_TOOL"
                | "TOOL_UNLOAD"
                | "LANE_UNLOAD"
                | "INSERT_PRUTOK_IFS"
                | "REMOVE_PRUTOK_IFS"
                | "IFS_REMOVE_PRUTOK"
                | "_IFS_REMOVE_PRUTOK"
                | "IFS_REMOVE_CURRENT_PRUTOK"
                | "_IFS_REMOVE_CURRENT_PRUTOK"
                | "PURGE_PRUTOK_IFS"
        )
    })
}
pub fn is_command(script: &str) -> bool {
    is_motion(script)
        || script.lines().any(|line| {
            matches!(
                line.split_whitespace()
                    .next()
                    .unwrap_or("")
                    .to_ascii_uppercase()
                    .as_str(),
                "CHANGE_ZCOLOR"
                    | "RUN_ZCOLOR"
                    | "SET_COLOR"
                    | "SET_MATERIAL"
                    | "SET_MAP"
                    | "SET_SPOOL_ID"
                    | "SET_EXTRUDER_SLOT"
                    | "_SET_EXTRUDER_SLOT"
                    | "RESET_ZCOLOR"
            )
        })
}
fn error(message: &str) -> moonraker::Error {
    moonraker::Error::Rpc {
        code: 400,
        message: message.into(),
    }
}
fn save_colour(slot: i32, hex: &str, material: &str) -> Result<String, moonraker::Error> {
    let hex = model::ifs::hex(hex).ok_or_else(|| error("Invalid filament colour"))?;
    if !material
        .bytes()
        .all(|c| c.is_ascii_alphanumeric() || b" _-+.".contains(&c))
    {
        return Err(error("Unsupported IFS material name"));
    }
    Ok(format!(
        "CHANGE_ZCOLOR SLOT={slot} HEX={hex} TYPE={}\nRESPOND TYPE=command MSG=action:prompt_end",
        serde_json::to_string(material).unwrap()
    ))
}

pub fn script(
    action: &Action,
    slot: i32,
    status: &Status,
    print_state: &str,
) -> Result<String, moonraker::Error> {
    if matches!(action, Action::ClearError) {
        return if status.afc
            && status.afc_error
            && !status.busy
            && matches!(print_state, "standby" | "complete" | "cancelled" | "paused")
        {
            Ok("AFC_RESET".into())
        } else {
            Err(error("IFS is not ready to clear its error"))
        };
    }
    if !status.can_control(print_state) {
        return Err(error(
            "IFS is busy, unavailable or controlled by the native screen",
        ));
    }
    let s = status
        .slots
        .iter()
        .find(|s| s.id == slot)
        .ok_or_else(|| error("Unknown IFS slot"))?;
    Ok(match action {
        Action::Load => {
            if s.present != Some(true) {
                return Err(error("No filament detected in this IFS slot"));
            }
            if status.afc {
                format!("CHANGE_TOOL LANE=lane{slot}")
            } else {
                format!("IN_ZCOLOR SLOT={slot} NAPR=0")
            }
        }
        Action::Unload => {
            if s.present != Some(true) && !s.active {
                return Err(error("No filament detected in this IFS slot"));
            }
            if status.afc {
                format!("LANE_UNLOAD LANE=lane{slot}")
            } else {
                format!("IN_ZCOLOR SLOT={slot} NAPR=1")
            }
        }
        Action::MarkLoaded => {
            if !status.extruder_present {
                return Err(error("The extruder sensor sees no filament"));
            }
            format!("SET_EXTRUDER_SLOT SLOT={slot}")
        }
        Action::CopyFrom(source) => {
            let from = status
                .slots
                .iter()
                .find(|other| other.id == *source && other.id != slot)
                .ok_or_else(|| error("Invalid IFS source slot"))?;
            let hex = from
                .copy_colour()
                .ok_or_else(|| error("IFS source is empty or missing material or colour"))?;
            save_colour(slot, hex, &from.material)?
        }
        Action::SetColor(value) => {
            let hex = model::ifs::hex(value).ok_or_else(|| error("Invalid filament colour"))?;
            if s.material.is_empty() || s.material == "?" {
                // The firmware asks for a material before storing both fields.
                format!("CHANGE_ZCOLOR SLOT={slot} HEX={hex}")
            } else {
                save_colour(slot, &hex, &s.material)?
            }
        }
        Action::Material => {
            let hex = model::ifs::hex(s.physical_colour())
                .ok_or_else(|| error("Set the IFS slot colour before changing its material"))?;
            format!("CHANGE_ZCOLOR SLOT={slot} HEX={hex}")
        }
        Action::Color => {
            if s.material.is_empty()
                || !s
                    .material
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b" _-+?.".contains(&c))
            {
                return Err(error("Unsupported IFS material name"));
            }
            format!(
                "CHANGE_ZCOLOR SLOT={slot} TYPE={}",
                serde_json::to_string(&s.material).unwrap()
            )
        }
        Action::Spool(id) if status.afc && *id >= 0 => {
            format!("SET_SPOOL_ID LANE=lane{slot} SPOOL_ID={id}")
        }
        _ => return Err(error("This IFS action is unavailable")),
    })
}
pub async fn inspect(client: &moonraker::Client) -> Result<(Status, String), moonraker::Error> {
    let list = client.call("printer.objects.list", Value::Null).await?;
    let available: Vec<String> = list["objects"]
        .as_array()
        .ok_or_else(|| error("Missing IFS object list"))?
        .iter()
        .filter_map(|n| n.as_str().map(str::to_owned))
        .collect();
    let result = client
        .call("printer.objects.query", model::ifs::query(&available))
        .await?;
    let print_state = result["status"]["print_stats"]["state"]
        .as_str()
        .ok_or_else(|| error("Missing print state before IFS operation"))?;
    Ok((Status::from_status(&result["status"]), print_state.into()))
}
// Compact home label only. Preserve the exact material in details and commands.
fn summary(material: &str) -> String {
    if material.chars().count() > 4 {
        if let Some((base, suffix)) = material.split_once('-') {
            if !base.is_empty() && !suffix.is_empty() {
                return format!("{base}\n-{suffix}");
            }
        }
    }
    material.to_owned()
}

pub fn reset_feed(ui: &crate::AppWindow) {
    ui.set_ifs_last_fed(Default::default());
    let transfer = ui.global::<crate::IfsTransfer>();
    transfer.set_origin(-1);
    transfer.set_target(-1);
}

// During runout the old port empties before the new channel is confirmed.
// Only show a transfer after the head sensor and IFS agree on a loaded slot.
fn track_feed(ui: &crate::AppWindow, status: &Status, rows: &[crate::IfsSlot]) {
    if !status.online
        || status.native_display
        || status.afc_error
        || !status.error.is_empty()
        || ui.get_link_state() != "ready"
        || !matches!(ui.get_print_state().as_str(), "printing" | "paused")
    {
        reset_feed(ui);
        return;
    }
    let previous = ui.get_ifs_last_fed();
    let transfer = ui.global::<crate::IfsTransfer>();
    if transfer.get_origin() >= 0 {
        let target = rows.get(transfer.get_target() as usize);
        let source = rows.get(transfer.get_origin() as usize);
        if !target.is_some_and(|s| s.in_nozzle && s.id == previous.id)
            || !source.is_some_and(|s| s.known && !s.present)
        {
            reset_feed(ui);
            return;
        }
    }
    if status.busy || !status.ready {
        return;
    }
    let Some((to, current)) = rows.iter().enumerate().find(|(_, s)| s.in_nozzle) else {
        return;
    };
    if previous.id != current.id
        && previous.backup
        && !previous.copy_hex.is_empty()
        && previous.material == current.material
        && previous.copy_hex == current.copy_hex
    {
        if let Some(from) = rows
            .iter()
            .position(|s| s.id == previous.id && s.known && !s.present)
        {
            transfer.set_target(to as i32);
            transfer.set_origin(from as i32);
        }
    }
    if previous != *current {
        ui.set_ifs_last_fed(current.clone());
    }
}

pub fn show(ui: &crate::AppWindow, status: &Status) {
    ui.set_has_ifs(status.supported || status.detected);
    ui.set_ifs_head_present(status.extruder_present);
    ui.set_ifs_online(status.online);
    ui.set_ifs_native(status.native_display);
    ui.set_ifs_afc(status.afc);
    ui.set_ifs_ready(status.ready && status.error.is_empty());
    ui.set_ifs_hardware_busy(status.busy);
    ui.set_ifs_error(status.error.as_str().into());
    ui.set_ifs_can_clear_error(status.afc_error);
    // ANALOG_PRUTOK scans physical IDs from 1, skipping the current slot.
    // The animation is a hint only. Actual transfers follow the sensor report.
    let route = status
        .slots
        .iter()
        .position(|s| s.active && s.present == Some(true))
        .and_then(|from| {
            status
                .backup_rows(&status.slots[from])
                .next()
                .map(|to| (from, to))
        });
    let rows: Vec<crate::IfsSlot> = status
        .slots
        .iter()
        .enumerate()
        .map(|(index, s)| {
            let mut matches = status.backup_rows(s);
            let first = matches.next();
            let partner = match route {
                Some((from, to)) if index == from => Some(to),
                Some((from, to)) if index == to => Some(from),
                _ if matches.next().is_none() => first,
                _ => None,
            };
            let flight_rows = partner.map_or(0, |row| index as i32 - row as i32);
            let rgb = u32::from_str_radix(s.physical_colour(), 16).unwrap_or(0x66707b);
            let (r, g, b) = ((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8);
            crate::IfsSlot {
                id: s.id,
                material: s.material.as_str().into(),
                summary: summary(&s.material).into(),
                color: slint::Color::from_rgb_u8(r, g, b),
                dark_ink: u32::from(r) * 299 + u32::from(g) * 587 + u32::from(b) * 114 > 145_000,
                present: s.present == Some(true),
                known: s.present.is_some(),
                // During a load the head sensor can trip before Z-Mod changes
                // channel. Keep the raw channel for unloading residual filament.
                active: s.active,
                backup: first.is_some(),
                flight_rows,
                crosses_active: partner.is_some_and(|row| {
                    row < index
                        && status.slots[row..index]
                            .iter()
                            .any(|other| other.active && other.present == Some(true))
                }),
                copy_hex: s.copy_colour().unwrap_or_default().into(),
                in_nozzle: status.online && s.active && s.present == Some(true),
                tools: s.tools.join(", ").into(),
                spool_id: s.spool_id,
            }
        })
        .collect();
    track_feed(ui, status, &rows);
    let shown = ui.get_ifs_slots();
    if let Some(vec) = shown.as_any().downcast_ref::<VecModel<crate::IfsSlot>>() {
        if vec.row_count() == rows.len() {
            for (i, row) in rows.into_iter().enumerate() {
                if vec.row_data(i).as_ref() != Some(&row) {
                    vec.set_row_data(i, row);
                }
            }
            return;
        }
    }
    ui.set_ifs_slots(ModelRc::new(VecModel::from(rows)));
}

#[cfg(test)]
mod tests {
    use super::*;
    fn status() -> Status {
        Status {
            detected: true,
            online: true,
            ready: true,
            slots: vec![model::ifs::Slot {
                id: 3,
                material: "PETG".into(),
                hex: "FF8800".into(),
                present: Some(true),
                tools: vec!["T0".into()],
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    #[test]
    fn copy_only_saves_physical_colour_and_material_to_destination() {
        let mut s = status();
        s.slots.push(model::ifs::Slot {
            id: 1,
            material: "PLA-CF".into(),
            slot_hex: Some("45A8F9".into()),
            spool_id: 42,
            ..s.slots[0].clone()
        });
        let action = Action::parse("copy-from", "1").unwrap();
        assert_eq!(action.motion(), None);
        assert_eq!(script(&action,3,&s,"paused").unwrap(),"CHANGE_ZCOLOR SLOT=3 HEX=45A8F9 TYPE=\"PLA-CF\"\nRESPOND TYPE=command MSG=action:prompt_end");
        assert!(script(&action, 1, &s, "paused").is_err());
        assert!(script(&action, 3, &s, "printing").is_err());
        assert!(script(&Action::CopyFrom(2), 3, &s, "paused").is_err());
        s.busy = true;
        assert!(script(&action, 3, &s, "paused").is_err());
        s.busy = false;
        for bad in ["?", "", "PLA\nM112"] {
            s.slots[1].material = bad.into();
            assert!(script(&action, 3, &s, "paused").is_err());
        }
        s.slots[1].material = "PLA".into();
        s.slots[1].present = Some(false);
        assert!(script(&action, 3, &s, "paused").is_err());
    }
    #[test]
    fn already_loaded_is_metadata_only_and_requires_the_head_sensor() {
        let mut s = status();
        assert!(script(&Action::MarkLoaded, 3, &s, "paused").is_err());
        s.extruder_present = true;
        assert_eq!(
            script(&Action::MarkLoaded, 3, &s, "paused").unwrap(),
            "SET_EXTRUDER_SLOT SLOT=3"
        );
        assert_eq!(Action::MarkLoaded.motion(), None);
        assert!(script(&Action::MarkLoaded, 3, &s, "printing").is_err());
    }
    #[test]
    fn colour_save_preserves_material_and_closes_only_the_generated_menu() {
        let mut s = status();
        let code = script(&Action::SetColor("#00aaff".into()), 3, &s, "paused").unwrap();
        assert_eq!(code,"CHANGE_ZCOLOR SLOT=3 HEX=00AAFF TYPE=\"PETG\"\nRESPOND TYPE=command MSG=action:prompt_end");
        s.slots[0].material = "?".into();
        assert_eq!(
            script(&Action::SetColor("00AAFF".into()), 3, &s, "paused").unwrap(),
            "CHANGE_ZCOLOR SLOT=3 HEX=00AAFF"
        );
        assert!(script(&Action::SetColor("00AAFF\nM112".into()), 3, &s, "paused").is_err());
    }
    #[test]
    fn commands_address_physical_slots_and_never_emit_raw_extrusion() {
        let mut s = status();
        assert_eq!(
            script(&Action::Load, 3, &s, "paused").unwrap(),
            "IN_ZCOLOR SLOT=3 NAPR=0"
        );
        assert_eq!(
            script(&Action::Unload, 3, &s, "paused").unwrap(),
            "IN_ZCOLOR SLOT=3 NAPR=1"
        );
        s.afc = true;
        assert_eq!(
            script(&Action::Load, 3, &s, "standby").unwrap(),
            "CHANGE_TOOL LANE=lane3"
        );
        assert_eq!(
            script(&Action::Spool(19), 3, &s, "standby").unwrap(),
            "SET_SPOOL_ID LANE=lane3 SPOOL_ID=19"
        );
    }
    #[test]
    fn reject_empty_slot_bad_state_bad_parameters_and_command_injection() {
        let mut s = status();
        assert!(script(&Action::Load, 0, &s, "standby").is_err());
        assert!(script(&Action::Load, 3, &s, "printing").is_err());
        s.slots[0].hex.clear();
        assert!(script(&Action::Material, 3, &s, "standby").is_err());
        s.slots[0].material = "PLA\nM112".into();
        assert!(script(&Action::Color, 3, &s, "standby").is_err());
        s.slots[0].present = Some(false);
        assert!(script(&Action::Load, 3, &s, "standby").is_err());
        s.native_display = true;
        assert!(script(&Action::Unload, 3, &s, "paused").is_err());
    }
}
