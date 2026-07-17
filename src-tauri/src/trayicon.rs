//! Tray icon rendering: default app icon, procedurally generated colored
//! dot, or a user-supplied PNG. On any failure the current icon is kept.

use tauri::image::Image;
use tauri::AppHandle;

use crate::appearance::TrayIconCfg;
use crate::tray::TRAY_ID;

const DEFAULT_DOT_RGB: (u8, u8, u8) = (0x7a, 0xa2, 0xff);

/// Render + set the configured tray icon. Failures keep the current icon
/// (eprintln only — never crash over cosmetics).
pub fn apply(app: &AppHandle, cfg: &TrayIconCfg) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        eprintln!("mi-settings: tray icon not found; cannot update its image");
        return;
    };
    let Some(icon) = render(app, cfg) else {
        return;
    };
    if let Err(e) = tray.set_icon(Some(icon)) {
        eprintln!("mi-settings: tray icon update failed: {e}");
    }
}

/// Build the icon image for a config. `None` = keep whatever is shown now.
pub fn render(app: &AppHandle, cfg: &TrayIconCfg) -> Option<Image<'static>> {
    match cfg {
        TrayIconCfg::Default => default_icon(app),
        TrayIconCfg::Dot { color } => {
            Some(dot_icon(parse_hex_rgb(color).unwrap_or(DEFAULT_DOT_RGB)))
        }
        TrayIconCfg::Custom { path } => match Image::from_path(path) {
            Ok(image) => Some(image),
            Err(e) => {
                eprintln!("mi-settings: cannot load custom tray icon '{path}': {e}");
                None
            }
        },
    }
}

fn default_icon(app: &AppHandle) -> Option<Image<'static>> {
    let icon = app.default_window_icon()?;
    Some(Image::new_owned(
        icon.rgba().to_vec(),
        icon.width(),
        icon.height(),
    ))
}

/// 32x32 RGBA circle with a 1 px anti-aliased edge on a transparent bg.
fn dot_icon(rgb: (u8, u8, u8)) -> Image<'static> {
    const SIZE: u32 = 32;
    const RADIUS: f32 = 10.0;
    let center = (SIZE as f32 - 1.0) / 2.0;
    let mut rgba = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let dx = x as f32 - center;
            let dy = y as f32 - center;
            let distance = (dx * dx + dy * dy).sqrt();
            let coverage = (RADIUS + 0.5 - distance).clamp(0.0, 1.0);
            let alpha = (coverage * 255.0).round() as u8;
            rgba.extend_from_slice(&[rgb.0, rgb.1, rgb.2, alpha]);
        }
    }
    Image::new_owned(rgba, SIZE, SIZE)
}

fn parse_hex_rgb(text: &str) -> Option<(u8, u8, u8)> {
    let hex = text.trim().trim_start_matches('#');
    if hex.len() != 6 || !hex.is_ascii() {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some((r, g, b))
}
