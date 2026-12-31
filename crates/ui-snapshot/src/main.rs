//! `ui-snapshot <out-dir> [screen…]` renders each screen of the app at 800x480
//! with the software renderer (the one the printer uses) and writes PNGs.

use std::{fs::File, io::BufWriter, path::PathBuf, rc::Rc};

use anyhow::Context;
use rivet::AppWindow;
use slint::{
    platform::{
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
        Platform, WindowAdapter,
    },
    ComponentHandle, PhysicalSize, PlatformError, Rgb8Pixel, Rgba8Pixel,
};

const WIDTH: u32 = 800;
const HEIGHT: u32 = 480;
const ALL: &[&str] = &[
    "offline",
    "startup",
    "klippy-offline",
    "error",
    "home",
    "home-empty",
    "printing",
    "paused",
    "done",
    "control",
    "settings",
    "fans",
    "tune",
    "more",
    "heating",
    "tools",
    "console",
    "console-keyboard",
    "macros",
    "macros-all",
    "motion",
    "light",
    "speed",
    "zoffset",
    "extruder",
    "motion-more",
    "file-actions",
    "layer-pause",
    "ambient",
    "ambient-long",
    "ambient-hours",
    "retraction",
    "dryer",
    "spools",
    "devices",
    "heating-bed",
    "files",
    "files-empty",
    "files-select",
    "files-find",
    "file",
    "file-rename",
    "file-move",
    "queue",
    "queue-empty",
    "dialog",
    "estop",
    "runout",
    "prompt",
    "prompt-long-labels",
    "exclude",
    "messages",
    "heat-presets",
    "filament",
    "filament-heating",
    "filament-unloading",
    "filament-finished",
    "resume-heating",
    "resume-temperature",
    "filament-purge",
    "filament-own",
    "extruder-own",
    "calibrate",
    "bed-mesh",
    "screws",
    "probe",
    "shaper",
    "shaper-result",
    "belts",
    "pid",
    "pa",
    "tmc",
    "set-screen",
    "set-lock",
    "set-sound",
    "set-language",
    "set-safety",
    "set-system",
    "set-network",
    "set-theme",
    "theme-picker",
    "touch-test",
    "theme-light",
    "macro-params",
    "wifi-join",
    "set-printers",
    "set-updates",
    "lock",
    "limits",
    "sensors",
    "history",
    "service",
    "camera",
    "temp-graph",
    "keypad",
    "keypad-heating",
    "toast",
];

struct Headless(Rc<MinimalSoftwareWindow>);

impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(self.0.clone())
    }
}

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let out = PathBuf::from(args.next().unwrap_or_else(|| "snapshots".into()));
    let screens: Vec<String> = args.collect();
    let screens: Vec<&str> = if screens.is_empty() {
        ALL.to_vec()
    } else {
        screens.iter().map(String::as_str).collect()
    };
    std::fs::create_dir_all(&out)?;
    // RIVET_PARTIAL=1: as the printer draws, only what changed on a frame that
    // keeps the last one (after each screen, a temperature step is drawn on top).
    let partial = std::env::var_os("RIVET_PARTIAL").is_some();
    let window = MinimalSoftwareWindow::new(if partial {
        RepaintBufferType::ReusedBuffer
    } else {
        RepaintBufferType::NewBuffer
    });
    window.set_size(PhysicalSize::new(WIDTH, HEIGHT));
    slint::platform::set_platform(Box::new(Headless(window.clone())))
        .map_err(|e| anyhow::anyhow!("set platform: {e}"))?;

    let ui = AppWindow::new()?;
    ui.set_large_text(std::env::var_os("RIVET_LARGE_TEXT").is_some());
    ui.set_backlight_available(true);
    // `RIVET_LANG=ru` renders the Russian interface to check string lengths.
    rivet::apply_language(&std::env::var("RIVET_LANG").unwrap_or_default());
    ui.set_russian(std::env::var("RIVET_LANG").is_ok_and(|l| l == "ru"));
    // The app's helpers that screens call (no engine here).
    ui.on_file_title(|path| rivet::files::title(&path).into());
    ui.on_folder_of(|path| model::folder_of(&path).into());
    ui.on_name_ok(|path, name| model::renamed(&path, &name).is_some());
    ui.set_link_state("ready".into());
    ui.set_extruder_temp(187.0);
    ui.set_extruder_target(240.0);
    ui.set_bed_temp(23.0);
    {
        let weak = ui.as_weak();
        ui.on_draw_resonance(move |aspect| {
            rivet::resonance::set_aspect(f64::from(aspect));
            if let Some(ui) = weak.upgrade() {
                rivet::resonance::show_now(&ui);
            }
        });
    }
    ui.show()?;

    let mut buf = vec![Rgb8Pixel::default(); (WIDTH * HEIGHT) as usize];
    for screen in screens {
        show(&ui, screen);
        if let Ok(state) = std::env::var("RIVET_PRINT_LIGHT") {
            ui.set_show_print_light(true);
            ui.set_has_light(true);
            ui.set_light_on(state == "on");
        }
        if let Some(percent) = std::env::var("RIVET_PRINT_FAN_PERCENT")
            .ok()
            .and_then(|v| v.parse::<i32>().ok())
        {
            ui.set_show_print_fan(true);
            ui.set_show_ambient_fan(std::env::var_os("RIVET_AMBIENT_FAN").is_some());
            ui.set_has_part_fan(true);
            ui.set_fan_percent(percent);
        }
        slint::platform::update_timers_and_animations();
        window.request_redraw();
        window.draw_if_needed(|renderer| {
            renderer.render(&mut buf, WIDTH as usize);
        });
        let path = out.join(format!("{screen}.png"));
        write_png(&path, &buf).with_context(|| format!("write {}", path.display()))?;
        println!("{}", path.display());
        if partial {
            ui.set_extruder_temp(ui.get_extruder_temp() + 7.0);
            slint::platform::update_timers_and_animations();
            window.draw_if_needed(|renderer| {
                renderer.render(&mut buf, WIDTH as usize);
            });
            let path = out.join(format!("{screen}-partial.png"));
            write_png(&path, &buf).with_context(|| format!("write {}", path.display()))?;
            println!("{}", path.display());
        }
        // RIVET_FB_RAW=1: also the AD5M's framebuffer image (BGRX, both pages of
        // its 800×960 virtual screen), for the USB installer's pictures.
        if std::env::var_os("RIVET_FB_RAW").is_some() {
            let page: Vec<u8> = buf.iter().flat_map(|p| [p.b, p.g, p.r, 0xff]).collect();
            let path = out.join(format!("{screen}.fb"));
            std::fs::write(&path, [page.as_slice(), page.as_slice()].concat())
                .with_context(|| format!("write {}", path.display()))?;
            println!("{}", path.display());
        }
    }
    Ok(())
}

fn backup_pair(status: &mut serde_json::Value) {
    for index in [1, 2] {
        status["zmod_color"]["slots"][index]["HEX"] = "45A8F9".into();
        status[format!("AFC_lane lane{}", index + 1)]["color"] = "#45A8F9".into();
    }
}

fn simulate_transfer(ui: &AppWindow, name: &str, status: &mut serde_json::Value) {
    if name.ends_with("-transfer") {
        backup_pair(status);
        rivet::ifs::reset_feed(ui);
        rivet::ifs::show(ui, &model::ifs::Status::from_status(status));
        status["zmod_color"]["slots"][2]["hasFilament"] = false.into();
        status["zmod_color"]["active_tool_id"] = 1.into();
    }
}

/// Put the window into the state a snapshot name stands for. The overlay ones
/// sit on top of a real screen.
fn show(ui: &AppWindow, name: &str) {
    if matches!(name, "z-saved" | "z-unverified" | "z-native") {
        show(ui, "zoffset");
        ui.set_toast_detail("-0.125".into());
        ui.set_toast_kind(name.into());
        return;
    }
    if name.starts_with("ifs") {
        ui.set_overlay("".into());
        ui.set_prompt_shown(false);
        ui.set_ifs_external_next(false);
        ui.set_ifs_external_active(false);
        ui.set_ifs_start_busy(false);
    }
    if matches!(
        name,
        "ifs-home"
            | "ifs-printing-home"
            | "ifs-printing-stale"
            | "ifs-printing-backup"
            | "ifs-printing-transfer"
            | "ifs-home-backup"
            | "ifs-external-home"
            | "ifs-home-abs-cf"
            | "ifs-printing-petg-cf15"
            | "ifs-home-petg-cf15"
    ) {
        show(
            ui,
            if name.starts_with("ifs-printing-") {
                "printing"
            } else {
                "home"
            },
        );
        let mut status: serde_json::Value = serde_json::from_str(include_str!(
            "../../model/tests/fixtures/ad5x/ifs-status.json"
        ))
        .unwrap();
        if name.ends_with("-backup") {
            backup_pair(&mut status);
        }
        if name == "ifs-printing-stale" {
            status["zmod_color"]["slots"][2]["hasFilament"] = serde_json::json!(false);
        }
        if name.ends_with("cf15") || name.ends_with("abs-cf") {
            let material = if name.ends_with("cf15") {
                "PETG-CF15"
            } else {
                "ABS-CF"
            };
            status["zmod_color"]["slots"][2]["Material"] = material.into();
        }
        simulate_transfer(ui, name, &mut status);
        rivet::ifs::show(ui, &model::ifs::Status::from_status(&status));
        ui.set_ifs_external_next(name == "ifs-external-home");
        return;
    }
    if matches!(name, "ifs-palette" | "ifs-material" | "ifs-mapping") {
        show(ui, "ifs-basic");
        let mut state = model::PrinterState::default();
        state.prompt_line("// action:prompt_begin Colours");
        if name == "ifs-palette" {
            for hex in [
                "FFFFFF", "000000", "FEF043", "F64E3B", "FF8800", "7CCC43", "14B8A6", "2196F3",
                "4F46E5", "AB47BC", "EC4899", "795548", "9E9E9E", "C8AD7F", "BFC0C0", "FFD700",
            ] {
                state.prompt_line(&format!(
                    "// action:prompt_button _|CHANGE_ZCOLOR SLOT=3 HEX={hex} TYPE=PETG|{hex}"
                ));
            }
        } else if name == "ifs-material" {
            for material in [
                "PLA", "PETG", "ABS", "ASA", "TPU", "PLA-CF", "PETG-CF", "PA", "PC", "PVA", "HIPS",
                "?",
            ] {
                state.prompt_line(&format!("// action:prompt_button {material}|CHANGE_ZCOLOR SLOT=3 TYPE={material} HEX=FF8800|FF8800"));
            }
        } else {
            state.prompt_line("// action:prompt_text Выберите катушки для цветов модели");
            for (i, hex) in ["FEF043", "FFFFFF", "111111", "F64E3B"].iter().enumerate() {
                state.prompt_line(&format!(
                    "// action:prompt_button Цвет {}|SET_MAP SRC={} DST=1|{hex}",
                    i + 1,
                    i
                ));
                state.prompt_line(&format!(
                    "// action:prompt_button Катушка {}|SET_MAP SRC={} DST=2|{hex}",
                    i + 1,
                    i
                ));
            }
        }
        state.prompt_line(
            "// action:prompt_footer_button Отмена|RESPOND TYPE=command MSG=action:prompt_end",
        );
        if name == "ifs-mapping" {
            state.prompt_line("// action:prompt_footer_button Печатать|PRINT_ZCOLOR|primary");
        }
        state.prompt_line("// action:prompt_show");
        let mut prompt = state.prompt.unwrap();
        prompt.title = if name == "ifs-palette" {
            "Цвет прутка"
        } else if name == "ifs-material" {
            "Материал"
        } else {
            "Цвета модели"
        }
        .into();
        rivet::prompts::show(ui, prompt);
        ui.set_prompt_shown(true);
        return;
    }
    if name.starts_with("ifs") {
        let mut status: serde_json::Value = serde_json::from_str(include_str!(
            "../../model/tests/fixtures/ad5x/ifs-status.json"
        ))
        .unwrap();
        if name == "ifs-copy" {
            status["zmod_color"]["slots"][2]["HEX"] = "45A8F9".into();
        }
        if name == "ifs-backup" {
            backup_pair(&mut status);
        }
        if name == "ifs-stale" {
            status["zmod_color"]["slots"][2]["hasFilament"] = serde_json::json!(false);
        }
        if name == "ifs-offline" {
            status["zmod_ifs"]["available"] = serde_json::json!(false);
        }
        if name == "ifs-native" {
            status["zmod_color"]["display"] = serde_json::json!(true);
        }
        if name == "ifs-basic" {
            status.as_object_mut().unwrap().remove("AFC");
        }
        if name == "ifs-error" {
            status["AFC"]["error_state"] = serde_json::json!(true);
            status["AFC"]["message"]["message"] =
                serde_json::json!("lane3: Filament did not reach the extruder sensor");
        }
        ui.set_print_state(
            if name == "ifs-printing" {
                "printing"
            } else {
                "paused"
            }
            .into(),
        );
        ui.set_has_spoolman(name == "ifs-spoolman");
        ui.set_screen("ifs".into());
        ui.set_ifs_selected(if name == "ifs-empty" { 3 } else { 2 });
        ui.set_extrude_busy(name == "ifs-loading");
        ui.set_operation_stage(if name == "ifs-loading" { "heating" } else { "" }.into());
        ui.set_extruder_temp(187.0);
        ui.set_extruder_target(240.0);
        simulate_transfer(ui, name, &mut status);
        rivet::ifs::show(ui, &model::ifs::Status::from_status(&status));
        match name {
            "ifs-copy" => {
                ui.set_ifs_selected(1);
                ui.set_ifs_edit_slot(2);
                ui.set_ifs_copy_index(2);
                ui.set_ifs_copy_source(3);
                ui.set_screen(name.into());
            }
            "ifs-color" | "ifs-custom" => {
                ui.set_ifs_selected(0);
                ui.set_ifs_edit_slot(1);
                ui.set_ifs_edit_color(slint::Color::from_rgb_u8(254, 240, 67));
                // Open the actual picker through the same screen state.
                ui.set_screen(name.into());
            }
            "ifs-mark-loaded" => {
                ui.set_ifs_selected(0);
                ui.set_ifs_edit_slot(1);
                ui.set_overlay("ifs-mark-loaded".into());
            }
            "ifs-external" | "ifs-external-selected" => {
                ui.set_print_state("standby".into());
                ui.set_ifs_external_next(name == "ifs-external-selected");
                ui.set_screen("ifs-external".into());
            }
            _ => {}
        }
        return;
    }
    ui.set_has_ifs(false);

    if name == "spool-colors" || name.starts_with("spool-home-") {
        show(
            ui,
            if name == "spool-colors" {
                "spools"
            } else {
                "home"
            },
        );
        let examples = [
            (
                12,
                "PLA · Silk Gold / Blue",
                "FFD166,247BA0",
                "coaxial",
                "Polymaker · 480 г · #12",
            ),
            (
                18,
                "PLA · Silk Tri-color",
                "EF476F,35C9B0,8B5CF6",
                "coaxial",
                "eSun · 620 г · #18",
            ),
            (
                23,
                "PLA · Rainbow",
                "FF5A7D,FFB547,F6E05E,45C486,4386EF",
                "longitudinal",
                "SUNLU · 740 г · #23",
            ),
            (9, "PETG · Blue", "3B82F6", "coaxial", "eSun · 910 г · #9"),
        ];
        let selected = match name {
            "spool-home-triple" => 1,
            "spool-home-gradient" => 2,
            _ => 0,
        };
        let appearance = |colors: &str, direction: &str| {
            rivet::spool_color::Appearance::from_filament(
                &serde_json::json!({"multi_color_hexes": colors, "multi_color_direction": direction}),
            )
        };
        let rows: Vec<rivet::FormRow> = examples
            .iter()
            .enumerate()
            .map(|(i, (id, title, colors, direction, sub))| {
                let a = appearance(colors, direction);
                rivet::FormRow {
                    kind: "link".into(),
                    key: format!("spool:{id}").into(),
                    title: (*title).into(),
                    sub: (*sub).into(),
                    value: if i == selected {
                        if ui.get_russian() {
                            "активна"
                        } else {
                            "active"
                        }
                    } else {
                        ""
                    }
                    .into(),
                    has_swatch: a.has_color(),
                    swatch: a.swatch(),
                    shown: true,
                    ..Default::default()
                }
            })
            .collect();
        ui.set_spool_rows(slint::ModelRc::new(slint::VecModel::from(rows)));
        let (_, title, colors, direction, _) = examples[selected];
        let active = appearance(colors, direction);
        ui.set_has_spoolman(true);
        ui.set_has_active_spool(true);
        ui.set_spool_material("PLA".into());
        ui.set_active_spool(title.into());
        ui.set_spool_color(active.primary());
        ui.set_spool_swatch(active.swatch());
        ui.set_has_spool_swatch(active.has_color());
        return;
    }

    if matches!(name, "pid-both" | "pid-running") {
        show(ui, "pid");
        ui.set_pid_heater(2);
        ui.set_calib_busy(name == "pid-running");
        return;
    }
    // Review states use the real screens with representative live values.
    let base = match name {
        "home-heating" => Some("home"),
        "bed-mesh-heating" => Some("bed-mesh"),
        "shaper-measuring" | "shaper-calculating" => Some("shaper"),
        _ => None,
    };
    if let Some(base) = base {
        show(ui, base);
        ui.set_extruder_temp(187.0);
        ui.set_extruder_target(240.0);
        ui.set_bed_temp(38.0);
        ui.set_bed_target(60.0);
        if name == "bed-mesh-heating" {
            ui.set_level_bed(60);
            ui.set_calib_busy(true);
        } else if name.starts_with("shaper-") {
            ui.set_calib_busy(true);
            ui.set_shaper_progress(
                if name == "shaper-measuring" {
                    "sweep"
                } else {
                    "calculating"
                }
                .into(),
            );
            ui.set_shaper_progress_axis("X".into());
            ui.set_shaper_seconds_left(72);
        }
        return;
    }
    // The default theme unless the scene picks another.
    rivet::theme::apply(ui, 0, 0);
    ui.set_link_state("ready".into());
    ui.set_overlay("".into());
    ui.set_runout(false);
    ui.set_calib_busy(false);
    ui.set_shaper_progress("".into());
    ui.set_shaper_seconds_left(-1);
    ui.set_shaper_progress_axis("".into());
    ui.set_prompt_shown(false);
    ui.set_operation_stage("".into());
    ui.set_operation_kind("".into());
    ui.set_extrude_busy(false);
    ui.set_resume_busy(false);
    ui.set_locked(false);
    ui.set_filament_out(false);
    ui.set_resume_needs_filament(false);
    ui.set_ambient(false);
    ui.set_toast_kind("".into());
    ui.set_screen("home".into());
    ui.set_print_state("standby".into());
    ui.set_last_name("".into());
    let print = |state: &str, progress: f32| {
        ui.set_print_state(state.into());
        ui.set_filename("fan_duct_2.gcode".into());
        ui.set_progress(progress);
        ui.set_elapsed_minutes(35);
        ui.set_remaining_minutes(48);
        ui.set_extruder_target(240.0);
        ui.set_extruder_temp(239.0);
        ui.set_bed_target(80.0);
        ui.set_bed_temp(80.0);
    };
    match name {
        "home" => {
            // The prototype page's values.
            ui.set_extruder_temp(24.0);
            ui.set_extruder_target(0.0);
            ui.set_bed_temp(23.0);
            ui.set_bed_target(0.0);
            ui.set_last_material("PETG".into());
            ui.set_files_local(24);
            ui.set_files_usb(3);
            ui.set_loaded_material("PETG".into());
            ui.set_loaded_color(slint::Color::from_rgb_u8(0x44, 0x66, 0xcc));
            ui.set_last_thumb(fake_preview());
            ui.set_has_last_thumb(true);
            ui.set_last_name(sample("Корпус вентилятора №2").into());
            ui.set_last_minutes(83);
            ui.set_last_days_ago(1);
        }
        "printing" => {
            ui.set_print_thumb(fake_preview());
            ui.set_has_print_thumb(true);
            print("printing", 0.42);
            ui.set_layer(76);
            ui.set_total_layers(180);
            // The prototype page's values.
            ui.set_filename(sample("Корпус вентилятора №2").into());
            ui.set_extruder_temp(240.0);
            ui.set_eta_clock("15:20".into());
            ui.set_has_light(true);
        }
        "tune" => {
            // The prototype page's values.
            ui.set_screen("tune".into());
            ui.set_speed_percent(100.0);
            ui.set_flow_percent(100.0);
            ui.set_z_offset(-0.12);
            ui.set_tune_z_start(-0.12);
            ui.set_pressure_advance(0.04);
            ui.set_fan_percent(60);
            ui.set_extruder_temp(240.0);
            ui.set_bed_temp(80.0);
        }
        "more" => {
            // The prototype page's state: every row this printer can have.
            print("printing", 0.42);
            ui.set_screen("more".into());
            ui.set_has_light(true);
            ui.set_light_on(true);
            ui.set_has_pause_layer(true);
            ui.set_has_timelapse(true);
            ui.set_timelapse_on(true);
            ui.set_has_auto_shutdown(true);
        }
        "files" | "files-empty" | "files-select" | "files-find" | "file" | "file-rename"
        | "file-move" => {
            // The prototype page's files: names, print time and filament from metadata.
            let names = [
                (sample("Корпус вентилятора №2"), 83, "PETG"),
                ("Benchy", 52, "PLA"),
                (sample("Держатель катушки v3"), 185, "PETG"),
                (sample("Крышка электроники"), 41, "PLA"),
                (sample("Калибровочный куб"), 18, "PLA"),
                (sample("Органайзер для отвёрток"), 130, "PLA"),
                ("Ваза", 95, "PETG"),
            ];
            let items: Vec<rivet::FileItem> = if name == "files-empty" {
                Vec::new()
            } else {
                names
                    .iter()
                    .enumerate()
                    .map(|(i, (n, minutes, material))| rivet::FileItem {
                        path: format!("{n}.gcode").as_str().into(),
                        name: (*n).into(),
                        rank: i as i32,
                        has_meta: true,
                        minutes: *minutes,
                        material: (*material).into(),
                        thumb: fake_preview(),
                        has_thumb: true,
                        ..Default::default()
                    })
                    .collect()
            };
            ui.set_files_local(24);
            ui.set_files_usb(3);
            ui.set_loaded_material("PETG".into());
            ui.set_queue_count(2);
            let folders: Vec<slint::SharedString> =
                vec!["".into(), "Детали".into(), "Подарки".into()];
            ui.set_move_folders(slint::ModelRc::new(slint::VecModel::from(folders)));
            if name == "files-find" {
                ui.set_files_query("кор".into());
                ui.set_files_sort("name".into());
            }
            rivet::files::set_all(ui, items);
            if name == "files-select" {
                // Two files picked, as the prototype's select mode.
                use slint::Model;
                let files = ui.get_files();
                for i in [0, 3] {
                    if let Some(mut f) = files.row_data(i) {
                        f.selected = true;
                        files.set_row_data(i, f);
                    }
                }
                ui.set_selected_count(2);
                ui.set_select_mode(true);
            }
            if name == "files-find" || name == "file-rename" || name == "file-move" {
                ui.set_screen(name.into());
                ui.set_open_path(format!("{}.gcode", sample("Корпус вентилятора №2")).into());
                ui.set_open_name(sample("Корпус вентилятора №2").into());
                ui.set_rename_text(sample("Корпус вентилятора №3").into());
            } else if name == "file" {
                ui.set_screen("file".into());
                ui.set_open_path(format!("{}.gcode", sample("Корпус вентилятора №2")).into());
                ui.set_open_name(sample("Корпус вентилятора №2").into());
                ui.set_file_info(rivet::FileInfo {
                    path: format!("{}.gcode", sample("Корпус вентилятора №2")).into(),
                    color: slint::Color::from_rgb_u8(0x44, 0x66, 0xcc),
                    has_color: true,
                    minutes: 83,
                    filament: "PETG".into(),
                    grams: 18,
                    layers: 180,
                    nozzle: 0.4,
                    nozzle_check: 1,
                    height: 64.0,
                    thumb: fake_preview(),
                    has_thumb: true,
                });
            } else {
                ui.set_screen("files".into());
            }
        }
        "light" => {
            ui.set_screen("light".into());
            // The prototype page's state: on, 80 %, on at startup.
            ui.set_has_light(true);
            ui.set_light_on(true);
            ui.set_light_level(80.0);
            ui.set_light_on_start(true);
        }
        "speed" => {
            // The prototype page's values: 100 % / 100 %, the head at 86 mm/s.
            ui.set_screen("speed".into());
            ui.set_speed_percent(100.0);
            ui.set_flow_percent(100.0);
            ui.set_live_velocity(86.0);
        }
        "motion-more" => {
            ui.set_screen("motion-more".into());
            ui.set_homed_x(true);
            ui.set_homed_y(true);
            ui.set_homed_z(true);
            ui.set_axis_min_x(-112.0);
            ui.set_axis_max_x(112.0);
            ui.set_axis_min_y(-112.0);
            ui.set_axis_max_y(112.0);
            ui.set_axis_min_z(-10.0);
            ui.set_axis_max_z(230.0);
            ui.set_goto_x(0.0);
            ui.set_goto_y(0.0);
            ui.set_goto_z(10.0);
        }
        "ambient" => {
            // The prototype page's values.
            print("printing", 0.42);
            ui.set_layer(76);
            ui.set_total_layers(180);
            ui.set_eta_clock("15:20".into());
            ui.set_ambient(true);
        }
        "ambient-hours" => {
            print("printing", 0.42);
            ui.set_remaining_minutes(9 * 60 + 58);
            ui.set_eta_clock("05:42".into());
            ui.set_ambient(true);
        }
        "ambient-long" => {
            // Hours left: the time must still fit beside the ring.
            print("printing", 0.12);
            ui.set_layer(28);
            ui.set_total_layers(450);
            ui.set_remaining_minutes(10 * 60 + 47);
            ui.set_eta_clock("05:42".into());
            ui.set_ambient(true);
        }
        "layer-pause" => {
            print("printing", 0.42);
            ui.set_screen("layer-pause".into());
            ui.set_layer(76);
            ui.set_total_layers(180);
            ui.set_has_pause_layer(true);
            ui.set_pause_layer_pick(120.0);
        }
        "retraction" => {
            ui.set_screen("retraction".into());
            ui.set_has_retraction(true);
            ui.set_retract_length(0.8);
            ui.set_retract_speed(40.0);
            ui.set_unretract_extra(0.0);
            ui.set_unretract_speed(30.0);
        }
        "dryer" => {
            ui.set_screen("dryer".into());
            ui.set_dryer_minutes_left(-1);
        }
        "spools" | "devices" => {
            ui.set_screen(name.into());
            let row = |kind: &str, key: &str, title: &str, sub: &str, value: &str, on: bool| {
                rivet::FormRow {
                    kind: kind.into(),
                    key: key.into(),
                    title: title.into(),
                    sub: sub.into(),
                    value: value.into(),
                    on,
                    shown: true,
                    ..Default::default()
                }
            };
            let spools = vec![
                row(
                    "link",
                    "spool:12",
                    "PETG · синий",
                    "Polymaker · 640 г · #12",
                    "активна",
                    false,
                ),
                row(
                    "link",
                    "spool:9",
                    "PLA · белый",
                    "eSun · 910 г · #9",
                    "",
                    false,
                ),
                row(
                    "link",
                    "spool:4",
                    "PLA · чёрный",
                    "eSun · 210 г · #4",
                    "",
                    false,
                ),
                row(
                    "link",
                    "spool:15",
                    "TPU · красный",
                    "Overture · 450 г · #15",
                    "",
                    false,
                ),
            ];
            ui.set_spool_rows(slint::ModelRc::new(slint::VecModel::from(spools)));
            ui.set_has_active_spool(true);
            let power = vec![row(
                "toggle",
                "power:camera",
                "Розетка камеры",
                "",
                "",
                false,
            )];
            ui.set_power_rows(slint::ModelRc::new(slint::VecModel::from(power)));
            let pins = vec![row(
                "toggle",
                "pin:light_relay",
                "Реле подсветки",
                "",
                "",
                true,
            )];
            ui.set_pin_rows(slint::ModelRc::new(slint::VecModel::from(pins)));
        }
        "file-actions" => {
            ui.set_screen("file-actions".into());
            ui.set_open_name(sample("Корпус вентилятора №2").into());
            ui.set_queue_count(2);
            let folders: Vec<slint::SharedString> = vec!["".into(), "Детали".into()];
            ui.set_move_folders(slint::ModelRc::new(slint::VecModel::from(folders)));
        }
        "queue" | "queue-empty" => {
            ui.set_screen("queue".into());
            ui.set_queue_state("paused".into());
            let jobs: &[(&str, &str)] = if name == "queue" {
                &[
                    ("1 · Benchy", "52 мин · PLA"),
                    ("2 · Крышка электроники", "41 мин · PLA"),
                ]
            } else {
                &[]
            };
            let rows: Vec<rivet::FormRow> = jobs
                .iter()
                .map(|(t, sub)| rivet::FormRow {
                    kind: "link".into(),
                    key: (*t).into(),
                    title: (*t).into(),
                    sub: (*sub).into(),
                    shown: true,
                    ..Default::default()
                })
                .collect();
            ui.set_queue_count(rows.len() as i32);
            ui.set_queue_minutes(93);
            ui.set_queue_rows(slint::ModelRc::new(slint::VecModel::from(rows)));
        }
        "zoffset" => {
            // The prototype page's values: −0.12, unchanged since the screen opened.
            ui.set_screen("zoffset".into());
            ui.set_z_offset(-0.12);
            ui.set_tune_z_start(-0.12);
        }
        "tools" | "macros" | "macros-all" | "console" | "console-keyboard" => {
            ui.set_screen(
                name.trim_end_matches("-keyboard")
                    .trim_end_matches("-all")
                    .into(),
            );
            let macros: Vec<slint::SharedString> = [
                "AUTO_BED_LEVEL",
                "BELTS_TEST",
                "LOAD_FILAMENT",
                "PAUSE",
                "PURGE_FILAMENT",
                "RESUME",
            ]
            .iter()
            .map(|m| (*m).into())
            .collect();
            ui.set_macros(slint::ModelRc::new(slint::VecModel::from(macros)));
            // "macros": the favourites tab; "macros-all": none starred yet, so all of them.
            let favorites: Vec<String> = if name == "macros" {
                vec!["LOAD_FILAMENT".into(), "AUTO_BED_LEVEL".into()]
            } else {
                Vec::new()
            };
            rivet::macros::set_favorites(ui, &favorites);
            let lines = [
                ("> G28", 0),
                ("ok", 1),
                ("> QUERY_ENDSTOPS", 0),
                ("x:open y:open z:TRIGGERED", 1),
                ("// Notice: z-offset should not be saved to endstop", 2),
                ("!! Move out of range: 0.000 0.000 -12.000", 3),
            ]
            .map(|(text, kind)| rivet::ConsoleLine {
                text: text.into(),
                kind,
            });
            ui.set_console_lines(slint::ModelRc::new(slint::VecModel::from(lines.to_vec())));
            ui.set_console_keyboard(name == "console-keyboard");
            ui.set_console_text(if name == "console-keyboard" {
                "G28 X0".into()
            } else {
                "".into()
            });
        }
        "motion" => {
            ui.set_screen("motion".into());
            ui.set_homed_x(true);
            ui.set_homed_y(true);
            ui.set_homed_z(true);
            ui.set_position_x(10.0);
            ui.set_position_y(-20.5);
            ui.set_position_z(3.0);
        }
        "extruder" => {
            ui.set_screen("extruder".into());
            ui.set_can_extrude(true);
            ui.set_min_extrude_temp(170.0);
            ui.set_extruder_temp(240.0);
            ui.set_extruder_target(240.0);
            ui.set_has_spoolman(true);
            ui.set_has_active_spool(true);
            ui.set_active_spool("PETG · синий · 640 г".into());
            ui.set_has_retraction(true);
            ui.set_retract_length(0.8);
        }
        "filament-heating" | "filament-unloading" | "filament-finished" | "resume-heating"
        | "resume-temperature" => {
            print("paused", 0.42);
            ui.set_extruder_temp(if name == "filament-heating" || name == "resume-heating" {
                190.0
            } else {
                250.0
            });
            ui.set_extruder_target(250.0);
            let resume = name.starts_with("resume-");
            let done = name == "filament-finished";
            ui.set_operation_kind(if resume { "resume" } else { "unload" }.into());
            ui.set_operation_stage(
                if done {
                    "done"
                } else if name == "filament-unloading" {
                    "moving"
                } else {
                    "heating"
                }
                .into(),
            );
            ui.set_extrude_busy(!resume && !done);
            ui.set_resume_busy(resume);
            if name == "resume-temperature" {
                ui.set_extruder_temp(120.0);
                ui.set_extruder_target(120.0);
                ui.set_resume_saved_temperature(120.0);
                ui.set_resume_suggested_temperature(250.0);
                ui.set_resume_can_keep(true);
                ui.set_resume_keep_temperature(120.0);
                ui.set_operation_stage("temperature".into());
            }
        }
        "heating" | "heating-bed" => {
            ui.set_screen("heating".into());
            ui.set_heating_heater(i32::from(name == "heating-bed"));
            ui.set_max_nozzle(350.0);
            ui.set_max_bed(130.0);
            // The prototype's values, whatever an earlier scene left behind.
            ui.set_extruder_temp(187.0);
            ui.set_extruder_target(240.0);
            ui.set_bed_temp(23.0);
            ui.set_bed_target(0.0);
            // As in the prototype: rising, about 38 s to go; the links row shown.
            ui.set_nozzle_eta(38);
            ui.set_has_heat_links(true);
        }
        "offline" | "startup" | "klippy-offline" | "error" => {
            ui.set_link_state(name.into());
            ui.set_klippy_message("MCU 'mcu' shutdown: Timer too close".into());
            // The prototype pages' state: a print cut at 42 %, attempt 7 in 3 s.
            ui.set_error_kind("timer".into());
            ui.set_print_state("error".into());
            ui.set_progress(0.42);
            ui.set_retry_attempt(7);
            ui.set_retry_in(3);
        }
        "home-empty" => {}
        "paused" => print("paused", 0.42),
        "done" | "new-year" => {
            print("complete", 1.0);
            ui.set_new_year(name == "new-year");
            ui.set_elapsed_minutes(83);
            ui.set_bed_temp(61.0);
            ui.set_bed_target(0.0);
            // The prototype page's values, as the history entry gives them.
            ui.set_filename(sample("Корпус вентилятора №2").into());
            ui.set_last_name(sample("Корпус вентилятора №2").into());
            ui.set_last_clock("14:02".into());
            ui.set_last_material("PETG".into());
            ui.set_last_grams(18);
        }
        "dialog" => {
            ui.set_screen("home".into());
            ui.set_print_state("printing".into());
            ui.set_filename(format!("{}.gcode", sample("Корпус вентилятора №2")).into());
            ui.set_progress(0.42);
            ui.set_overlay("cancel-print".into());
        }
        "macro-params" => {
            // KlipperMod's LOAD_MATERIAL-like template: two with defaults, one typed.
            let p = |n: &str, v: &str, d: &str| rivet::MacroParam {
                name: n.into(),
                value: v.into(),
                default: d.into(),
            };
            ui.set_macro_pending("LOAD_MATERIAL".into());
            ui.set_macro_params(slint::ModelRc::new(slint::VecModel::from(vec![
                p("TEMP", "250", "220"),
                p("LENGTH", "", "100"),
                p("MATERIAL", "", ""),
            ])));
            ui.set_screen("macro-params".into());
        }
        "time-zone" => {
            let zones: Vec<slint::SharedString> = rivet::timezone::ZONES
                .iter()
                .map(|z| z.replace('_', " ").into())
                .collect();
            ui.set_time_zones(slint::ModelRc::new(slint::VecModel::from(zones)));
            ui.set_time_zone("Europe/Moscow".into());
            ui.set_zone_settable(true);
            ui.set_screen("time-zone".into());
        }
        "touch-test" => ui.set_overlay("touch-test".into()),
        "usb-installing" | "usb-done" | "usb-removed" | "usb-error" => {
            ui.set_installer_step(name.trim_start_matches("usb-").into());
            ui.set_overlay("installer".into());
        }
        "theme-light" => {
            // A white background picked: dark text, cards a little darker.
            rivet::theme::set_own(None, Some(0xffffff));
            rivet::theme::apply(ui, 2, rivet::theme::OWN_BASE_INDEX);
            ui.set_screen("control".into());
        }
        "heat-presets" => ui.set_screen("heat-presets".into()),
        "calibrate" | "bed-mesh" | "screws" | "probe" | "shaper" | "pid" | "pa" | "tmc"
        | "shaper-result" | "belts" => {
            // The AD5M Pro's own config and the prototype pages' mesh and screws.
            let cfg: serde_json::Value = serde_json::from_str(include_str!(
                "../../model/tests/fixtures/ad5m-pro/configfile.json"
            ))
            .unwrap();
            let cfg = cfg.get("result").unwrap_or(&cfg)["status"]["configfile"]["settings"].clone();
            let objects: Vec<String> = [
                "probe",
                "bed_mesh",
                "screws_tilt_adjust",
                "tmc2209 stepper_x",
                "tmc2209 stepper_y",
                "tmc2209 stepper_z",
                "tmc2209 extruder",
                "gcode_macro LOAD_CELL_TARE",
            ]
            .iter()
            .map(|s| s.to_string())
            .collect();
            let mesh: Vec<Vec<f64>> = (0..5)
                .map(|r| {
                    (0..5)
                        .map(|c| {
                            -0.3 + 0.12 * (c as f64) + 0.05 * (r as f64)
                                - 0.04 * ((c * r) as f64 / 4.0)
                        })
                        .collect()
                })
                .collect();
            let status = serde_json::json!({
                "bed_mesh": { "profile_name": "default", "profiles": { "default": {}, "PETG-80": {} }, "probed_matrix": mesh,
                    "mesh_min": [-105.0, -105.0], "mesh_max": [105.0, 105.0] }
            });
            let info = model::CalibInfo::read(&cfg, &status, &objects);
            rivet::calib::show(ui, info);
            ui.set_pressure_advance(0.04);
            ui.set_pa_smooth(0.04);
            ui.set_probe_range(0.004);
            if name == "shaper-result" || name == "belts" {
                resonance_fixture();
            }
            ui.set_screen(name.into());
        }
        "set-screen" | "set-lock" | "set-sound" | "set-language" | "set-safety" | "set-system"
        | "set-network" | "set-printers" | "set-updates" | "wifi-join" | "set-theme"
        | "theme-picker" => {
            // The AD5M Pro as it answered: T113, 110 MB, KlipperMod's versions.
            ui.set_sys_cpu("T113-S3 · 2 × · 18%".into());
            ui.set_sys_memory("54 / 110 MB".into());
            ui.set_sys_disk("1.2 / 7.1 GB".into());
            ui.set_net_wifi("wlan0".into());
            ui.set_net_ip("192.168.0.20".into());
            ui.set_net_mac("8c:aa:b5:12:34:56".into());
            ui.set_host_name("AD5M".into());
            ui.set_ver_klipper("v0.13.0-285".into());
            ui.set_ver_moonraker("v0.9.3".into());
            ui.set_ver_rivet(env!("CARGO_PKG_VERSION").into());
            // A newer release waiting, as Moonraker reports it.
            ui.set_ver_rivet_sub("обновить до v0.1.1-alpha".into());
            ui.set_rivet_update(true);
            ui.set_rivet_update_sub("Rivet v0.1.1-alpha, экран перезапустится".into());
            ui.set_ver_mainsail("v2.19.0".into());
            ui.set_ver_mainsail_sub("актуально".into());
            ui.set_ver_fluidd("v1.37.7".into());
            ui.set_ver_fluidd_sub("актуально".into());
            ui.set_has_stock_macro(true);
            ui.set_time_zone("Europe/Moscow".into());
            // Networks as the prototype page lists them.
            let row = |key: &str, title: &str, sub: &str| rivet::FormRow {
                kind: "link".into(),
                key: key.into(),
                title: title.into(),
                sub: sub.into(),
                shown: true,
                ..Default::default()
            };
            ui.set_wifi_available(true);
            ui.set_wifi_rows(slint::ModelRc::new(slint::VecModel::from(vec![
                row("0", "HomeNet_5G", "5 ГГц · WPA2 · сильный сигнал"),
                row("1", "Office", "2.4 ГГц · WPA2 · средний сигнал"),
            ])));
            ui.set_join_ssid("HomeNet".into());
            ui.set_join_auth("psk".into());
            ui.set_join_password("hunter22".into());
            ui.on_mask(|n| "•".repeat(n.max(0) as usize).into());
            if name == "set-theme" || name == "theme-picker" {
                // Orange on black: every accent and surface follows.
                rivet::theme::show_choices(ui);
                rivet::theme::apply(ui, 1, 1);
            }
            ui.set_screen(name.into());
        }
        "lock" => {
            print("printing", 0.42);
            ui.set_remaining_minutes(48);
            ui.set_set_pin("1234".into());
            ui.set_locked(true);
        }
        "limits" => {
            ui.set_screen("limits".into());
            ui.set_limit_velocity(600.0);
            ui.set_limit_accel(20000.0);
            ui.set_limit_corner(25.0);
            ui.set_limit_cruise(0.5);
        }
        "sensors" => {
            ui.set_screen("sensors".into());
            ui.set_runout_name("runout_sensor".into());
            ui.set_runout_enabled(true);
            ui.set_runout_sees(true);
            ui.set_motion_name("encoder".into());
            ui.set_motion_enabled(false);
            ui.set_has_air(true);
            ui.set_has_load_cell(true);
            ui.set_load_g(-40);
        }
        "history" => {
            ui.set_screen("history".into());
            ui.set_history_total(770);
            ui.set_history_minutes(999 * 60);
            ui.set_history_km(8.1);
            let r = |t: &str, sub: &str, v: &str| rivet::FormRow {
                kind: "link".into(),
                key: t.into(),
                title: t.into(),
                sub: sub.into(),
                value: v.into(),
                shown: true,
                ..Default::default()
            };
            let rows = vec![
                r(
                    sample("Корпус вентилятора №2"),
                    "вчера · 1 ч 23 мин · PETG",
                    "✓",
                ),
                r("Benchy", "вчера · 31 мин · PLA", "■"),
                r(
                    sample("Держатель катушки v3"),
                    "3 дня назад · 3 ч 05 мин",
                    "✓",
                ),
            ];
            ui.set_history_rows(slint::ModelRc::new(slint::VecModel::from(rows)));
        }
        "service" => {
            ui.set_screen("service".into());
            let s = |key: &str, used: f32, every: f32| rivet::ServiceItem {
                key: key.into(),
                title: "".into(),
                used,
                every,
            };
            let items = vec![
                s("filter", 82.0, 300.0),
                s("nozzle", 311.0, 500.0),
                s("rails", 96.0, 100.0),
            ];
            ui.set_service_items(slint::ModelRc::new(slint::VecModel::from(items)));
        }
        "camera" => ui.set_screen("camera".into()),
        "filament" => {
            ui.set_screen("filament".into());
            ui.set_filament_step(1);
        }
        "filament-purge" => {
            ui.set_screen("filament".into());
            ui.set_filament_step(3);
        }
        "filament-own" => {
            ui.set_screen("filament".into());
            ui.set_filament_step(3);
            ui.set_filament_purge(150);
        }
        "extruder-own" => {
            ui.set_screen("extruder".into());
            ui.set_can_extrude(true);
            ui.set_extruder_temp(240.0);
            ui.set_extruder_target(240.0);
            ui.set_extrude_length(4);
            ui.set_extrude_custom(120);
        }
        "temp-graph" => {
            ui.set_screen("temp-graph".into());
            // The prototype's curves: the nozzle to 220°, the bed to 80°, from 25°.
            let top = 250.0_f32;
            let aspect = 2.17_f32;
            let line = |target: f32, rise: f32| {
                let mut d = String::new();
                for k in 0..=100 {
                    let t = k as f32 / 100.0;
                    let v = 25.0 + (target - 25.0) * (t / rise).min(1.0);
                    // The plot is about 2.2 times wider than high here.
                    let (x, y) = (t * 1000.0 * aspect, (1.0 - v / top) * 1000.0);
                    d.push_str(&format!("{}{x:.1} {y:.1} ", if k == 0 { "M" } else { "L" }));
                }
                d
            };
            let lines = vec![
                rivet::GraphLine {
                    path: line(220.0, 0.45).into(),
                    color: slint::Color::from_rgb_u8(0xf9, 0x73, 0x16),
                    legend: "Сопло 220° / 220°".into(),
                },
                rivet::GraphLine {
                    path: line(80.0, 0.42).into(),
                    color: slint::Color::from_rgb_u8(0x60, 0xa5, 0xfa),
                    legend: "Стол 80° / 80°".into(),
                },
            ];
            let grid: Vec<(slint::SharedString, f32)> = [60.0_f32, 120.0, 180.0, 240.0]
                .iter()
                .map(|v| (format!("{v:.0}°").into(), 1.0 - v / top))
                .collect();
            ui.set_graph_lines(slint::ModelRc::new(slint::VecModel::from(lines)));
            ui.set_graph_grid(slint::ModelRc::new(slint::VecModel::from(grid)));
        }
        "messages" => {
            ui.set_screen("messages".into());
            let m = |kind: &str, title: &str, sub: &str, days: i32, clock: &str, unread: bool| {
                rivet::MessageRow {
                    kind: kind.into(),
                    title: title.into(),
                    sub: sub.into(),
                    days,
                    clock: clock.into(),
                    unread,
                }
            };
            let rows = vec![
                m(
                    "done",
                    sample("Корпус вентилятора №2"),
                    "",
                    0,
                    "14:02",
                    true,
                ),
                m(
                    "klipper",
                    "",
                    "Option 'max_accel_to_decel' in section 'printer' is deprecated",
                    -1,
                    "",
                    false,
                ),
                m("stopped", "Benchy", "", 1, "", false),
                m("save", "", "", -1, "", false),
            ];
            ui.set_messages(slint::ModelRc::new(slint::VecModel::from(rows)));
            ui.set_unread(true);
        }
        "exclude" => {
            print("printing", 0.42);
            ui.set_screen("exclude".into());
            // Four parts on a 224 mm bed as a slicer would label them: an L-shaped
            // housing, a round lid, a long bar, and a small clip already skipped.
            let bed = 112.0_f32;
            let o = |name: &str, pts: &[(f32, f32)], excluded: bool, current: bool| {
                let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
                let mut shape = String::new();
                for (i, (x, y)) in pts.iter().enumerate() {
                    (x0, y0, x1, y1) = (x0.min(*x), y0.min(*y), x1.max(*x), y1.max(*y));
                    let (px, py) = (
                        (x + bed) / (2.0 * bed) * 1000.0,
                        (bed - y) / (2.0 * bed) * 1000.0,
                    );
                    shape.push_str(&format!(
                        "{}{px:.1} {py:.1} ",
                        if i == 0 { "M" } else { "L" }
                    ));
                }
                shape.push('Z');
                let f = |v: f32| (v + bed) / (2.0 * bed);
                rivet::PlateObject {
                    name: name.into(),
                    title: name.into(),
                    shape: shape.into(),
                    cx: f((x0 + x1) / 2.0),
                    cy: 1.0 - f((y0 + y1) / 2.0),
                    x: f(x0),
                    y: 1.0 - f(y1),
                    w: (x1 - x0) / (2.0 * bed),
                    h: (y1 - y0) / (2.0 * bed),
                    excluded,
                    current,
                }
            };
            let lid: Vec<(f32, f32)> = (0..16)
                .map(|k| {
                    let a = k as f32 / 16.0 * std::f32::consts::TAU;
                    (30.0 + 26.0 * a.cos(), 40.0 + 26.0 * a.sin())
                })
                .collect();
            let objects = vec![
                o(
                    "Корпус",
                    &[
                        (-80.0, 10.0),
                        (-20.0, 10.0),
                        (-20.0, 35.0),
                        (-50.0, 35.0),
                        (-50.0, 75.0),
                        (-80.0, 75.0),
                    ],
                    false,
                    true,
                ),
                o("Крышка", &lid, false, false),
                o(
                    "Планка",
                    &[(-70.0, -60.0), (40.0, -60.0), (40.0, -45.0), (-70.0, -45.0)],
                    false,
                    false,
                ),
                o(
                    "Клипса",
                    &[(62.0, -30.0), (78.0, -30.0), (78.0, -14.0), (62.0, -14.0)],
                    true,
                    false,
                ),
            ];
            ui.set_plate_objects(slint::ModelRc::new(slint::VecModel::from(objects)));
        }
        "prompt" | "prompt-long-labels" => {
            ui.set_prompt_title("Смена филамента".into());
            ui.set_prompt_text("Вставьте новый пруток и нажмите «Загрузить». Когда пойдёт чистый цвет — «Продолжить».".into());
            let b = |label: &str, style: &str| rivet::PromptButton {
                label: label.into(),
                gcode: label.into(),
                style: style.into(),
                ..Default::default()
            };
            let buttons = vec![
                b(
                    if name == "prompt-long-labels" {
                        "Продолжить при 250°"
                    } else {
                        "Выгрузить"
                    },
                    if name == "prompt-long-labels" {
                        "primary"
                    } else {
                        ""
                    },
                ),
                b(
                    if name == "prompt-long-labels" {
                        "Оставить 120°"
                    } else {
                        "Загрузить"
                    },
                    if name == "prompt-long-labels" {
                        "warning"
                    } else {
                        ""
                    },
                ),
                b(
                    if name == "prompt-long-labels" {
                        "Отмена"
                    } else {
                        "Продолжить"
                    },
                    if name == "prompt-long-labels" {
                        ""
                    } else {
                        "primary"
                    },
                ),
            ];
            ui.set_prompt_buttons(slint::ModelRc::new(slint::VecModel::from(buttons)));
            ui.set_prompt_shown(true);
        }
        "runout" => {
            print("paused", 0.42);
            ui.set_layer(76);
            ui.set_total_layers(180);
            ui.set_has_load_macros(true);
            ui.set_can_extrude(true);
            ui.set_filament_out(true);
            ui.set_resume_needs_filament(true);
            ui.set_runout(true);
        }
        "estop" => {
            ui.set_link_state("error".into());
            ui.set_print_state("error".into());
            ui.set_progress(0.42);
            ui.set_error_kind("estop".into());
            ui.set_klippy_message("Shutdown due to webhooks request".into());
        }
        "keypad-heating" => {
            ui.set_screen("heating".into());
            ui.set_extruder_temp(187.0);
            ui.set_extruder_target(240.0);
            ui.set_keypad_title("Nozzle, °C".into());
            ui.set_keypad_hint("0 … 350".into());
            ui.set_keypad_current("240".into());
            ui.set_keypad_max(350.0);
            ui.set_overlay("keypad".into());
        }
        "keypad" => {
            ui.set_screen("control".into());
            ui.set_keypad_title("Nozzle, °C".into());
            ui.set_keypad_hint("0 … 350".into());
            ui.set_keypad_current("240".into());
            ui.set_keypad_max(350.0);
            ui.set_overlay("keypad".into());
        }
        "fans" => {
            let row = |object: &str, key: &str, title: &str, kind, percent, trigger, value| {
                rivet::FanRow {
                    object: object.into(),
                    key: key.into(),
                    title: title.into(),
                    kind,
                    percent,
                    trigger,
                    trigger_value: value,
                }
            };
            let model = |rows: Vec<rivet::FanRow>| slint::ModelRc::new(slint::VecModel::from(rows));
            ui.set_fan_bars(model(vec![
                row("fan", "fan", "Fan", 0, 60.0, 0, 0.0),
                row(
                    "fan_generic chamber_fan",
                    "chamber_fan",
                    "Chamber fan",
                    1,
                    0.0,
                    0,
                    0.0,
                ),
            ]));
            // With air modes the engine shows no inside/outside rows (set_fans).
            ui.set_fan_extras(model(vec![]));
            ui.set_fan_autos(model(vec![
                row(
                    "heater_fan hotend_fan",
                    "hotend_fan",
                    "Hotend fan",
                    2,
                    100.0,
                    1,
                    50.0,
                ),
                row(
                    "controller_fan stepper_driver_fan",
                    "stepper_driver_fan",
                    "Stepper driver fan",
                    2,
                    0.0,
                    2,
                    0.0,
                ),
            ]));
            // As in the prototype: air off; inside/outside fans belong to the air modes.
            ui.set_air_mode(0);
            ui.set_print_state("standby".into());
            ui.set_screen("fans".into());
        }
        "toast" => {
            ui.set_screen("control".into());
            ui.set_toast_detail("Must home axis first".into());
            ui.set_toast_kind("rpc".into());
        }
        "control" => {
            ui.set_screen("control".into());
            // The prototype page's values.
            ui.set_extruder_temp(187.0);
            ui.set_extruder_target(240.0);
            ui.set_fan_percent(60);
            ui.set_has_light(true);
            ui.set_light_on(true);
            ui.set_light_level(80.0);
            ui.set_z_offset(-0.12);
            // The prototype shows the Devices tile: one output pin is enough.
            let pin = rivet::FormRow {
                kind: "toggle".into(),
                key: "pin:light_relay".into(),
                title: "Light relay".into(),
                shown: true,
                ..Default::default()
            };
            ui.set_pin_rows(slint::ModelRc::new(slint::VecModel::from(vec![pin])));
        }
        screen => {
            ui.set_print_state("standby".into());
            ui.set_screen(screen.into());
        }
    }
}

/// A stand-in preview, shaped like a slicer's (a model on a transparent background,
/// 140×110) and put through the same steps as a fetched one.
fn fake_preview() -> slint::Image {
    let (w, h) = (140u32, 110u32);
    let mut data = Vec::with_capacity((w * h * 4) as usize);
    for i in 0..w * h {
        let (x, y) = ((i % w) as f32, (i / w) as f32);
        let inside = ((x - 70.0).powi(2) / 2.0 + (y - 55.0).powi(2)).sqrt() < 30.0;
        let shade = (y / 2.0) as u8;
        data.extend(if inside {
            [120 - shade, 140 - shade, 230, 255]
        } else {
            [0; 4]
        });
    }
    let img = rivet::thumbs::prepare(rivet::thumbs::Rgba {
        width: w,
        height: h,
        data,
    });
    let buf =
        slint::SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&img.data, img.width, img.height);
    slint::Image::from_rgba8(buf)
}

/// Sample file names in the scene's language (README pictures are English).
fn sample(ru: &'static str) -> &'static str {
    if std::env::var("RIVET_LANG").as_deref() != Ok("en") {
        return ru;
    }
    match ru {
        "Корпус вентилятора №2" => "Fan duct v2",
        "Держатель катушки v3" => "Spool holder v3",
        "Крышка электроники" => "Electronics cover",
        "Калибровочный куб" => "Calibration cube",
        "Органайзер для отвёрток" => "Screwdriver organiser",
        "Корпус вентилятора №3" => "Fan duct v3",
        other => other,
    }
}

fn write_png(path: &PathBuf, buf: &[Rgb8Pixel]) -> anyhow::Result<()> {
    let mut encoder = png::Encoder::new(BufWriter::new(File::create(path)?), WIDTH, HEIGHT);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    let bytes: Vec<u8> = buf.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    writer.write_image_data(&bytes)?;
    Ok(())
}

/// The vibration screens from the AD5M Pro's own SHAPER_CALIBRATE CSVs, read
/// the way the printer does (newest files in Klipper's /tmp). There is no real
/// belt check yet, so the belts get made-up responses (78 and 71 Hz, as the
/// prototype page).
fn resonance_fixture() {
    let dir = std::env::temp_dir().join("rivet-snapshot");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    for (name, text) in [
        (
            "calibration_data_x_20260726_132933.csv",
            include_str!("../../model/tests/fixtures/ad5m-pro/resonance/calibration_data_x_20260726_132933.csv"),
        ),
        (
            "calibration_data_y_20260726_133151.csv",
            include_str!("../../model/tests/fixtures/ad5m-pro/resonance/calibration_data_y_20260726_133151.csv"),
        ),
    ] {
        let _ = std::fs::write(dir.join(name), text);
    }
    let peak = |f: f64, at: f64, width: f64| 1.0 / (1.0 + ((f - at) / width).powi(2));
    for (name, main, second) in [("belt_a", 78.0, 40.0), ("belt_b", 71.0, 38.0)] {
        let mut csv = String::from("freq,psd_x,psd_y,psd_z,psd_xyz\n");
        let mut f = 0.0;
        while f < 150.0 {
            let p = 1.0e4 * (peak(f, main, 4.0) + 0.25 * peak(f, second, 6.0)) + 300.0;
            csv.push_str(&format!("{f:.1},0,0,0,{p:.3e}\n"));
            f += 1.6;
        }
        let _ = std::fs::write(
            dir.join(format!("resonances_axis_20260726_120000_{name}.csv")),
            csv,
        );
    }
    rivet::resonance::load_latest(&dir);
}
