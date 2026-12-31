//! Z-Mod AD5X status. Physical slots are one-based; slicer tools are zero-based.
use serde_json::{json, Value};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Slot {
    pub id: i32,
    pub material: String,
    pub hex: String,
    /// Z-Mod's physical slot colour. AFC can report a different spool colour.
    pub slot_hex: Option<String>,
    pub unsupported_material: bool,
    pub present: Option<bool>,
    pub active: bool,
    pub tools: Vec<String>,
    pub spool_id: i32,
}
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Status {
    pub supported: bool,
    pub extruder_present: bool,
    pub detected: bool,
    pub online: bool,
    pub native_display: bool,
    pub afc: bool,
    pub ready: bool,
    pub busy: bool,
    pub error: String,
    pub afc_error: bool,
    pub slots: Vec<Slot>,
}
pub fn is_object(name: &str) -> bool {
    matches!(name, "zmod_color" | "zmod_ifs" | "AFC") || name.starts_with("AFC_lane ")
}
pub fn query(available: &[String]) -> Value {
    let mut objects = serde_json::Map::new();
    objects.insert("print_stats".into(), json!(["state"]));
    for name in available.iter().filter(|n| is_object(n)) {
        objects.insert(name.clone(), Value::Null);
    }
    json!({"objects": objects})
}
fn integer(v: &Value) -> Option<i32> {
    v.as_i64()
        .and_then(|n| n.try_into().ok())
        .or_else(|| v.as_str()?.parse().ok())
}
pub fn hex(v: &str) -> Option<String> {
    let h = v.trim_start_matches('#');
    (h.len() == 6 && h.bytes().all(|c| c.is_ascii_hexdigit())).then(|| h.to_ascii_uppercase())
}
impl Slot {
    pub fn physical_colour(&self) -> &str {
        self.slot_hex.as_deref().unwrap_or(&self.hex)
    }

    /// Only known material names safe to pass as a single quoted macro argument.
    pub fn copy_colour(&self) -> Option<&str> {
        (self.present == Some(true)
            && !self.unsupported_material
            && !self.material.trim().is_empty()
            && self
                .material
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b" _-+.".contains(&c)))
        .then_some(self.slot_hex.as_deref())
        .flatten()
    }
}

impl Status {
    /// Display a match, never initiate a tool change. Z-Mod's ANALOG_PRUTOK
    /// makes the final decision when the head sensor detects runout.
    pub fn backup_rows<'a>(&'a self, slot: &'a Slot) -> impl Iterator<Item = usize> + 'a {
        let colour = slot.copy_colour();
        let id = slot.id;
        let material = &slot.material;
        let ready = self.ready
            && self.online
            && !self.native_display
            && !self.busy
            && !self.afc_error
            && self.error.is_empty();
        self.slots
            .iter()
            .enumerate()
            .filter_map(move |(row, other)| {
                (ready
                    && colour.is_some()
                    && other.id != id
                    && &other.material == material
                    && other.copy_colour() == colour)
                    .then_some(row)
            })
    }

    pub fn from_status(status: &Value) -> Self {
        let c = &status["zmod_color"];
        let hw = &status["zmod_ifs"];
        let afc = &status["AFC"];
        let online = hw["available"].as_bool() == Some(true);
        // zmod_color.ifs is a cached native-HTTP discovery flag, initially
        // false. The UART driver can already be online before that HTTP poll.
        let detected = c["ifs"].as_bool() == Some(true) || online;
        let state = hw["State"].as_u64();
        let afc_state = afc["current_state"].as_str().unwrap_or_default();
        let mut result = Self {
            supported: c.is_object(),
            extruder_present: c["extruder_sensor"].as_bool() == Some(true),
            detected,
            online,
            native_display: c["display"].as_bool().unwrap_or(true),
            afc: afc.is_object(),
            ready: online && state == Some(5),
            busy: online && state.is_some_and(|s| !matches!(s, 0 | 3 | 5 | 127))
                || matches!(afc_state, "Loading" | "Unloading"),
            afc_error: afc["error_state"].as_bool() == Some(true),
            error: if afc["error_state"].as_bool() == Some(true) {
                afc["message"]["message"]
                    .as_str()
                    .unwrap_or("IFS error")
                    .to_owned()
            } else if state == Some(127) {
                "IFS driver error".into()
            } else {
                String::new()
            },
            ..Self::default()
        };
        // Preserve supplied slot metadata even while the driver reconnects.
        // Motion still requires detected + online + ready in can_control().
        let limit = integer(&c["color_limit"]).unwrap_or(4).clamp(1, 64);
        let active = integer(&c["active_tool_id"]).unwrap_or(-1) + 1;
        for raw in c["slots"].as_array().into_iter().flatten() {
            let Some(id) = integer(&raw["ID"]).filter(|id| (1..=limit).contains(id)) else {
                continue;
            };
            if result.slots.iter().any(|s| s.id == id) {
                continue;
            }
            let lane = &status[format!("AFC_lane lane{id}")];
            result.slots.push(Slot {
                id,
                material: raw["Material"].as_str().unwrap_or("?").to_owned(),
                unsupported_material: c["valid_types"]
                    .as_array()
                    .is_some_and(|types| !types.contains(&raw["Material"])),
                slot_hex: raw["HEX"].as_str().and_then(hex),
                hex: lane["color"]
                    .as_str()
                    .and_then(hex)
                    .or_else(|| raw["HEX"].as_str().and_then(hex))
                    .unwrap_or_default(),
                present: raw["hasFilament"].as_bool(),
                active: active == id && c["extruder_sensor"].as_bool() == Some(true),
                tools: lane["map"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|t| t.as_str().map(str::to_owned))
                    .collect(),
                spool_id: integer(&lane["spool_id"]).unwrap_or(0).max(0),
            });
        }
        result.slots.sort_by_key(|s| s.id);
        result
    }
    pub fn can_control(&self, print_state: &str) -> bool {
        self.detected
            && self.online
            && !self.native_display
            && self.ready
            && !self.busy
            && self.error.is_empty()
            && matches!(print_state, "standby" | "complete" | "cancelled" | "paused")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Value {
        json!({"zmod_color":{"ifs":true,"display":false,"color_limit":4,"extruder_sensor":true,"active_tool_id":2,
            "slots":[{"ID":"1","Material":"PLA","HEX":"#ff8800","hasFilament":true},{"ID":"3","Material":"PETG","HEX":"0000FF","hasFilament":true}]},
            "zmod_ifs":{"available":true,"State":5,"Chan":1},
            "AFC":{"current_state":"Idle"},"AFC_lane lane3":{"map":["T0","T2"],"spool_id":19,"color":"#123456"}})
    }

    #[test]
    fn backup_requires_two_present_physical_slots_with_matching_type_and_hex() {
        let mut f = fixture();
        let matched = |data: &Value| {
            let status = Status::from_status(data);
            status
                .slots
                .iter()
                .all(|slot| status.backup_rows(slot).next().is_some())
        };
        f["AFC_lane lane3"]["color"] = json!("#FF8800");
        f["zmod_color"]["slots"][1]["Material"] = json!("PLA");
        assert!(!matched(&f));
        f["zmod_color"]["slots"][1]["HEX"] = json!("ff8800");
        assert!(matched(&f));
        f["AFC_lane lane3"]["color"] = json!("#666666");
        assert!(matched(&f));
        for (key, value) in [
            ("Material", json!("PETG")),
            ("HEX", json!("FF8801")),
            ("HEX", Value::Null),
            ("hasFilament", json!(false)),
            ("hasFilament", Value::Null),
        ] {
            let mut changed = f.clone();
            changed["zmod_color"]["slots"][1][key] = value;
            assert!(!matched(&changed));
        }
        for (section, key, value) in [
            ("zmod_color", "display", json!(true)),
            ("zmod_ifs", "available", json!(false)),
            ("zmod_ifs", "State", json!(22)),
            ("zmod_color", "valid_types", json!(["ABS"])),
        ] {
            let mut changed = f.clone();
            changed[section][key] = value;
            assert!(!matched(&changed));
        }
    }
    #[test]
    fn startup_http_flag_does_not_hide_slots_from_an_online_driver() {
        let mut f = fixture();
        f["zmod_color"]["ifs"] = json!(false);
        let status = Status::from_status(&f);
        assert_eq!(status.slots.len(), 2);
        assert!(status.detected);
        assert!(status.can_control("paused"));
        f["zmod_ifs"]["available"] = json!(false);
        let status = Status::from_status(&f);
        assert_eq!(status.slots.len(), 2);
        assert!(!status.can_control("paused"));
    }
    #[test]
    fn physical_slot_is_not_slicer_tool_or_ifs_chan() {
        let s = Status::from_status(&fixture());
        assert_eq!(s.slots[1].id, 3);
        assert!(s.slots[1].active);
        assert!(!s.slots[0].active);
        assert_eq!(s.slots[1].tools, vec!["T0", "T2"]);
        assert_eq!(s.slots[1].hex, "123456");
        assert_eq!(s.slots[1].spool_id, 19);
        assert!(s.can_control("paused"));
        assert!(!s.can_control("printing"));
        assert!(!s.can_control(""));
    }
    #[test]
    fn unknown_disconnected_native_busy_and_error_block_motion() {
        for (object, key, value) in [
            ("zmod_ifs", "available", json!(false)),
            ("zmod_ifs", "State", json!(11)),
            ("zmod_ifs", "State", Value::Null),
            ("zmod_color", "display", json!(true)),
            ("AFC", "current_state", json!("Loading")),
            ("AFC", "error_state", json!(true)),
        ] {
            let mut f = fixture();
            f[object][key] = value;
            assert!(!Status::from_status(&f).can_control("standby"));
        }
        assert!(!Status::from_status(&json!({})).detected);
    }
    #[test]
    fn subscription_only_contains_installed_objects() {
        let q = query(&["zmod_color".into(), "zmod_ifs".into()]);
        assert!(q["objects"].get("AFC").is_none());
        assert!(q["objects"].get("zmod_ifs").is_some());
    }
}
