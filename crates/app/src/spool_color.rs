//! Spoolman's single, coaxial and longitudinal filament colors.
use serde_json::Value;
use slint::{Color, Image, Rgba8Pixel, SharedPixelBuffer};

#[derive(Clone, Debug, Default)]
pub struct Appearance {
    colors: Vec<Color>,
    longitudinal: bool,
}

fn parse_color(value: &str) -> Option<Color> {
    let value = value.trim().trim_start_matches('#');
    if !matches!(value.len(), 6 | 8) || !value.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let rgb = u32::from_str_radix(&value[..6], 16).ok()?;
    let alpha = if value.len() == 8 {
        u8::from_str_radix(&value[6..], 16).ok()?
    } else {
        255
    };
    Some(Color::from_argb_u8(
        alpha,
        (rgb >> 16) as u8,
        (rgb >> 8) as u8,
        rgb as u8,
    ))
}

impl Appearance {
    pub fn from_filament(filament: &Value) -> Self {
        let mut colors: Vec<Color> = filament["multi_color_hexes"]
            .as_str()
            .unwrap_or_default()
            .split(',')
            .filter_map(parse_color)
            .collect();
        if colors.is_empty() {
            colors.extend(filament["color_hex"].as_str().and_then(parse_color));
        }
        Self {
            colors,
            longitudinal: filament["multi_color_direction"].as_str() == Some("longitudinal"),
        }
    }

    pub fn has_color(&self) -> bool {
        !self.colors.is_empty()
    }

    pub fn primary(&self) -> Color {
        self.colors
            .first()
            .copied()
            .unwrap_or_else(|| Color::from_rgb_u8(0x4a, 0x52, 0x5c))
    }

    // Rounded gradient clipping is unavailable in Slint's software renderer.
    // Bake the small circular swatch once per spool refresh, not per frame.
    fn pixels(&self) -> SharedPixelBuffer<Rgba8Pixel> {
        const SIZE: u32 = 44;
        let mut buffer = SharedPixelBuffer::<Rgba8Pixel>::new(SIZE, SIZE);
        let bytes = buffer.make_mut_bytes();
        let radius = SIZE as f32 / 2.0;
        for y in 0..SIZE {
            for x in 0..SIZE {
                let dx = x as f32 + 0.5 - radius;
                let dy = y as f32 + 0.5 - radius;
                let coverage = (radius + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0);
                if coverage == 0.0 {
                    continue;
                }
                let t =
                    (0.5 + (dx + dy) / (2.0 * radius * std::f32::consts::SQRT_2)).clamp(0.0, 1.0);
                let (a, b, f) = if self.colors.len() < 2 {
                    (self.primary(), self.primary(), 0.0)
                } else if self.longitudinal {
                    let p = t * (self.colors.len() - 1) as f32;
                    let i = (p.floor() as usize).min(self.colors.len() - 2);
                    (self.colors[i], self.colors[i + 1], p - i as f32)
                } else {
                    let i = ((t * self.colors.len() as f32) as usize).min(self.colors.len() - 1);
                    (self.colors[i], self.colors[i], 0.0)
                };
                let aa = a.alpha() as f32 / 255.0;
                let ba = b.alpha() as f32 / 255.0;
                let alpha = aa * (1.0 - f) + ba * f;
                let channel = |x: u8, y: u8| {
                    if alpha > 0.0 {
                        ((x as f32 * aa * (1.0 - f) + y as f32 * ba * f) / alpha).round() as u8
                    } else {
                        0
                    }
                };
                let index = ((y * SIZE + x) * 4) as usize;
                bytes[index..index + 4].copy_from_slice(&[
                    channel(a.red(), b.red()),
                    channel(a.green(), b.green()),
                    channel(a.blue(), b.blue()),
                    (alpha * coverage * 255.0).round() as u8,
                ]);
            }
        }
        buffer
    }

    pub fn swatch(&self) -> Image {
        Image::from_rgba8(self.pixels())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::collections::HashSet;

    #[test]
    fn spoolman_multicolor_takes_priority_and_preserves_every_color_in_a_circle() {
        let a = Appearance::from_filament(
            &json!({"color_hex":"000000", "multi_color_hexes":" FFCC00, #0077FF,EE4499 ","multi_color_direction":"coaxial"}),
        );
        assert_eq!(a.colors.len(), 3);
        assert_eq!(a.primary(), Color::from_rgb_u8(255, 204, 0));
        let pixels = a.pixels();
        let data = pixels.as_bytes();
        for i in [0, 43, 44 * 43, 44 * 44 - 1] {
            assert_eq!(data[i * 4 + 3], 0, "corners stay transparent");
        }
        let opaque: HashSet<_> = data
            .chunks_exact(4)
            .filter(|p| p[3] == 255)
            .map(|p| (p[0], p[1], p[2]))
            .collect();
        assert_eq!(
            opaque,
            HashSet::from([(255, 204, 0), (0, 119, 255), (238, 68, 153)])
        );
    }

    #[test]
    fn longitudinal_is_smooth_and_a_single_spool_clears_the_previous_colors() {
        let a = Appearance::from_filament(
            &json!({"multi_color_hexes":"FF0000,00FF00,0000FF", "multi_color_direction":"longitudinal"}),
        );
        let pixels = a.pixels();
        let opaque: HashSet<_> = pixels
            .as_bytes()
            .chunks_exact(4)
            .filter(|p| p[3] == 255)
            .map(|p| (p[0], p[1], p[2]))
            .collect();
        assert!(opaque.len() > 20, "longitudinal colors blend smoothly");
        let single =
            Appearance::from_filament(&json!({"color_hex":"12345680", "multi_color_hexes":null}));
        let pixels = single.pixels();
        let center = (22 * 44 + 22) * 4;
        assert_eq!(
            &pixels.as_bytes()[center..center + 4],
            &[0x12, 0x34, 0x56, 128]
        );
    }

    #[test]
    fn missing_or_broken_metadata_falls_back_without_inventing_colors() {
        let a = Appearance::from_filament(
            &json!({"multi_color_hexes":"bad,ZZZZZZ,1234567", "color_hex":"#336699"}),
        );
        assert!(a.has_color());
        assert_eq!(a.primary(), Color::from_rgb_u8(0x33, 0x66, 0x99));
        let empty = Appearance::from_filament(&json!({"color_hex":null}));
        assert!(!empty.has_color());
        assert_eq!(empty.primary(), Color::from_rgb_u8(0x4a, 0x52, 0x5c));
    }
}
