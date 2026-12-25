//! Keep firmware actions in their own footer and render actual colour swatches.
use slint::{ModelRc, VecModel};

pub fn show(ui: &crate::AppWindow, prompt: model::Prompt) {
    let mut body = 0;
    let mut footer = 0;
    let mut palette = true;
    let buttons: Vec<crate::PromptButton> = prompt
        .buttons
        .into_iter()
        .map(|b| {
            let hex = model::ifs::hex(&b.style);
            let rgb = hex
                .as_deref()
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .unwrap_or_default();
            let index = if b.footer {
                let i = footer;
                footer += 1;
                i
            } else {
                let i = body;
                body += 1;
                palette &=
                    hex.is_some() && b.gcode.split_whitespace().next() == Some("CHANGE_ZCOLOR");
                i
            };
            crate::PromptButton {
                label: if b.label == "_" || b.label.is_empty() {
                    hex.as_ref()
                        .map(|h| format!("#{h}"))
                        .unwrap_or(b.label)
                        .into()
                } else {
                    b.label.into()
                },
                gcode: b.gcode.into(),
                style: if b.style == "red" {
                    "error".into()
                } else {
                    b.style.into()
                },
                footer: b.footer,
                index,
                colored: hex.is_some(),
                color: slint::Color::from_rgb_u8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8),
            }
        })
        .collect();
    ui.set_prompt_palette(palette && body > 0);
    ui.set_prompt_body_count(body);
    ui.set_prompt_footer_count(footer);
    ui.set_prompt_buttons(ModelRc::new(VecModel::from(buttons)));
    ui.set_prompt_title(prompt.title.into());
    ui.set_prompt_text(prompt.text.join("\n").into());
}
#[cfg(test)]
mod tests {
    #[test]
    fn firmware_parser_keeps_footer_separate_from_colour_choices() {
        let mut state = model::PrinterState::default();
        for line in [
            "// action:prompt_begin Colours",
            "// action:prompt_button _|CHANGE_ZCOLOR SLOT=1 HEX=FF8800 TYPE=PLA|FF8800",
            "// action:prompt_footer_button Cancel|RESPOND TYPE=command MSG=action:prompt_end",
            "// action:prompt_show",
        ] {
            state.prompt_line(line);
        }
        let prompt = state.prompt.unwrap();
        assert!(!prompt.buttons[0].footer);
        assert!(prompt.buttons[1].footer);
        assert_eq!(
            model::ifs::hex(&prompt.buttons[0].style).as_deref(),
            Some("FF8800")
        );
    }
}
