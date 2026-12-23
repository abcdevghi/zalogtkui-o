//! GTK4 / Libadwaita type scale on the desktop's native sans-serif UI font (`Cantarell` /
//! `Adwaita Sans`, falling back to `Noto Sans` / `DejaVu Sans`).
//!
//! Every helper returns a GPUI `Div` that holds the text, so callers keep styling it:
//! `ty::body_large(name).text_color(p.on_surface).truncate()`.

use std::cell::RefCell;
use std::sync::OnceLock;

use gpui_kit::{div, px, Div, Font, FontFallbacks, FontWeight, ParentElement, SharedString, Styled};

/// System UI font family used across GTK4 / Libadwaita desktops.
pub const UI_FONT: &str = "Cantarell";

pub const REGULAR: FontWeight = FontWeight::NORMAL;
pub const MEDIUM: FontWeight = FontWeight::MEDIUM;
pub const SEMIBOLD: FontWeight = FontWeight::SEMIBOLD;
pub const BOLD: FontWeight = FontWeight::BOLD;

/// Cached system font fallback chain computed once at startup.
///
/// Prefers GNOME/Adwaita sans-serif faces and attaches outline emoji fallbacks on Linux distros
/// that ship COLRv1-only `Noto-COLRv1.ttf` (such as Fedora 42+), where GPUI's `swash` rasterizer
/// cannot draw COLRv1 tables.
static FONT_FALLBACKS: OnceLock<Option<FontFallbacks>> = OnceLock::new();

pub fn font_fallbacks() -> Option<FontFallbacks> {
    FONT_FALLBACKS.get_or_init(detect_font_fallbacks).clone()
}

thread_local! {
    static SYSTEM_FONT_FAMILY: RefCell<Option<SharedString>> = const { RefCell::new(None) };
    static SYSTEM_FONT_SIZE_PX: std::cell::Cell<Option<f32>> = const { std::cell::Cell::new(None) };
    static CHAT_FONT_SCALE: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0) };
}

/// Applies the user's chat message font scale multiplier (`0.75..=1.60`).
pub fn set_chat_font_scale(scale: f32) {
    CHAT_FONT_SCALE.with(|cell| {
        cell.set(scale.clamp(0.75, 1.60));
    });
}

/// Active chat message font scale multiplier (defaults to `1.0`).
pub fn chat_font_scale() -> f32 {
    CHAT_FONT_SCALE.with(|cell| cell.get())
}

/// Applies the user's system GTK font family and base pixel size (at 96 DPI).
pub fn set_system_font(family: Option<&str>, size_px: Option<f32>) {
    SYSTEM_FONT_FAMILY.with(|cell| {
        *cell.borrow_mut() = family
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| SharedString::from(s.to_string()));
    });
    SYSTEM_FONT_SIZE_PX.with(|cell| {
        cell.set(size_px.map(|s| s.clamp(10.0, 22.0)));
    });
}

/// Active UI font family: system GTK font when detected, else `Cantarell`.
pub fn ui_font() -> SharedString {
    SYSTEM_FONT_FAMILY
        .with(|cell| cell.borrow().clone())
        .unwrap_or_else(|| UI_FONT.into())
}

/// Active base UI font size in logical pixels (defaults to `14.0`).
pub fn base_font_size() -> f32 {
    SYSTEM_FONT_SIZE_PX.with(|cell| cell.get()).unwrap_or(14.0)
}

/// Root `Font` descriptor using the active system GTK UI font chain.
pub fn root_font() -> Font {
    styled_font(REGULAR)
}

/// `Font` descriptor for the active system GTK UI font at `weight`.
pub fn styled_font(weight: FontWeight) -> Font {
    Font {
        family: ui_font(),
        weight,
        fallbacks: font_fallbacks(),
        ..Font::default()
    }
}

fn detect_font_fallbacks() -> Option<FontFallbacks> {
    let mut chain = vec![
        "Adwaita Sans".to_string(),
        "Noto Sans".to_string(),
        "Liberation Sans".to_string(),
        "DejaVu Sans".to_string(),
    ];
    #[cfg(target_os = "linux")]
    {
        if linux_noto_color_emoji_needs_outline_fallback() {
            chain.push("Symbola".to_string());
            chain.push("FreeSans".to_string());
        }
    }
    Some(FontFallbacks::from_fonts(chain))
}

/// Must be called on the main thread before GPUI initializes `CosmicTextSystem`.
///
/// On Linux distributions whose system `Noto Color Emoji` is COLRv1-only (e.g. Fedora 42+),
/// if a swash-compatible bitmap CBDT `NotoColorEmoji.ttf` is present in `<root_dir>/fonts` or
/// `~/.local/share/fonts`, this writes an app-local `fontconfig-emoji.conf` that puts that
/// directory ahead of `/etc/fonts/fonts.conf` and points `FONTCONFIG_FILE` at it for this
/// process only.
pub fn prepare_linux_emoji_fontconfig(root_dir: &std::path::Path) {
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("FONTCONFIG_FILE").is_some() {
            return;
        }
        let Some(cbdt_dir) = find_user_cbdt_emoji_dir(root_dir) else {
            return;
        };
        let conf_path = root_dir.join("fontconfig-emoji.conf");
        let escaped_dir = cbdt_dir
            .to_string_lossy()
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        let xml = format!(
            "<?xml version=\"1.0\"?>\n\
             <!DOCTYPE fontconfig SYSTEM \"urn:fontconfig:fonts.dtd\">\n\
             <fontconfig>\n\
               <dir>{escaped_dir}</dir>\n\
               <include ignore_missing=\"yes\">/etc/fonts/fonts.conf</include>\n\
             </fontconfig>\n"
        );
        if std::fs::create_dir_all(root_dir).is_ok() && std::fs::write(&conf_path, xml).is_ok() {
            std::env::set_var("FONTCONFIG_FILE", &conf_path);
            tracing::info!(
                "Prioritized bitmap CBDT NotoColorEmoji from {} via {}",
                cbdt_dir.display(),
                conf_path.display()
            );
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = root_dir;
    }
}

#[cfg(target_os = "linux")]
fn find_user_cbdt_emoji_dir(root_dir: &std::path::Path) -> Option<std::path::PathBuf> {
    let mut candidates = vec![root_dir.join("fonts")];
    if let Some(home) = dirs::home_dir() {
        candidates.push(home.join(".local/share/fonts"));
        candidates.push(home.join(".fonts"));
    }
    for dir in candidates {
        if dir_contains_cbdt_noto_emoji(&dir) {
            return Some(dir);
        }
    }
    None
}

#[cfg(target_os = "linux")]
fn dir_contains_cbdt_noto_emoji(root: &std::path::Path) -> bool {
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let lower = name.to_ascii_lowercase();
            let is_noto_color = (lower.contains("noto") && lower.contains("emoji") && lower.contains("color"))
                || lower == "notocoloremoji.ttf";
            if is_noto_color && lower.ends_with(".ttf") {
                if let Ok(bytes) = std::fs::read(&path) {
                    if sfnt_has_cbdt(&bytes) {
                        return true;
                    }
                }
            }
        }
    }
    false
}

/// Returns `true` on Linux when the installed `Noto Color Emoji` font uses COLRv1 without a
/// `CBDT` bitmap table.
#[cfg(target_os = "linux")]
fn linux_noto_color_emoji_needs_outline_fallback() -> bool {
    let mut dirs = vec![
        crate::backend::settings_store::resolve_app_root_dir().join("fonts"),
        std::path::PathBuf::from("/usr/share/fonts"),
        std::path::PathBuf::from("/usr/local/share/fonts"),
    ];
    if let Some(home) = dirs::home_dir() {
        dirs.push(home.join(".local/share/fonts"));
        dirs.push(home.join(".fonts"));
    }

    let mut found_cbdt = false;
    let mut found_colrv1_only = false;
    let mut stack = dirs;
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let lower = name.to_ascii_lowercase();
            let is_noto_color = (lower.contains("noto") && lower.contains("emoji") && lower.contains("color"))
                || lower.contains("noto-colrv1")
                || lower == "notocoloremoji.ttf";
            if !is_noto_color || !lower.ends_with(".ttf") {
                continue;
            }
            if let Ok(bytes) = std::fs::read(&path) {
                if sfnt_has_cbdt(&bytes) {
                    found_cbdt = true;
                } else if sfnt_colr_version(&bytes).is_some_and(|v| v >= 1) {
                    found_colrv1_only = true;
                }
            }
        }
    }

    !found_cbdt && found_colrv1_only
}

#[cfg(any(target_os = "linux", test))]
fn sfnt_has_cbdt(bytes: &[u8]) -> bool {
    sfnt_find_table(bytes, b"CBDT").is_some()
}

#[cfg(any(target_os = "linux", test))]
fn sfnt_colr_version(bytes: &[u8]) -> Option<u16> {
    let (off, len) = sfnt_find_table(bytes, b"COLR")?;
    if len < 2 || off + 2 > bytes.len() {
        return None;
    }
    Some(u16::from_be_bytes([bytes[off], bytes[off + 1]]))
}

#[cfg(any(target_os = "linux", test))]
fn sfnt_find_table(bytes: &[u8], tag: &[u8; 4]) -> Option<(usize, usize)> {
    if bytes.len() < 12 {
        return None;
    }
    let num_tables = u16::from_be_bytes([bytes[4], bytes[5]]) as usize;
    let dir_end = 12usize.checked_add(num_tables.checked_mul(16)?)?;
    if dir_end > bytes.len() {
        return None;
    }
    for i in 0..num_tables {
        let rec = 12 + i * 16;
        if &bytes[rec..rec + 4] == tag {
            let offset = u32::from_be_bytes([
                bytes[rec + 8],
                bytes[rec + 9],
                bytes[rec + 10],
                bytes[rec + 11],
            ]) as usize;
            let length = u32::from_be_bytes([
                bytes[rec + 12],
                bytes[rec + 13],
                bytes[rec + 14],
                bytes[rec + 15],
            ]) as usize;
            return Some((offset, length));
        }
    }
    None
}

/// Initializes native desktop typography (no bundled font blobs required).
pub fn register_fonts(_cx: &mut gpui_kit::App) {
    // GTK4 / Libadwaita skin resolves Cantarell / Adwaita Sans / Noto Sans from fontconfig.
}

#[cfg(target_os = "linux")]
thread_local! {
    pub(super) static DISPLAY_SCALE: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0) };
}

fn snap_size(size: f32, scale: f32) -> f32 {
    if scale > 0.0 && scale.fract() != 0.0 {
        (size * scale).round() / scale
    } else {
        size
    }
}

pub fn text_px(size: f32) -> gpui_kit::Pixels {
    let font_scale = (base_font_size() / 14.0).clamp(0.8, 1.45);
    let scaled = size * font_scale;
    #[cfg(target_os = "linux")]
    let scale = DISPLAY_SCALE.get();
    #[cfg(not(target_os = "linux"))]
    let scale = 1.0;
    px(snap_size(scaled, scale))
}

/// Font size scaled by both the system GTK base size and the user's chat font scale.
pub fn chat_text_px(size: f32) -> gpui_kit::Pixels {
    text_px(size * chat_font_scale())
}

/// A text container using the Libadwaita type scale with logical pixel size and line height.
pub fn styled(s: impl Into<SharedString>, size: f32, weight: FontWeight, line_height: f32) -> Div {
    div()
        .font(styled_font(weight))
        .text_size(text_px(size))
        .line_height(text_px(line_height))
        .child(s.into())
}

/// A chat message text container scaled by the user's chat font scale setting.
pub fn chat_styled(
    s: impl Into<SharedString>,
    size: f32,
    weight: FontWeight,
    line_height: f32,
) -> Div {
    div()
        .font(styled_font(weight))
        .text_size(chat_text_px(size))
        .line_height(chat_text_px(line_height))
        .child(s.into())
}

/// Chat body text (14 / 20 base, scaled by `chat_font_scale`).
pub fn chat_body_large(s: impl Into<SharedString>) -> Div {
    chat_styled(s, 14.0, REGULAR, 20.0)
}

/// Chat supporting text such as quoted replies and translations (13 / 18 base, scaled).
pub fn chat_body_medium(s: impl Into<SharedString>) -> Div {
    chat_styled(s, 13.0, REGULAR, 18.0)
}

/// Plain body text at an arbitrary size (line height 1.38x).
pub fn text(s: impl Into<SharedString>, size: f32) -> Div {
    styled(s, size, REGULAR, (size * 1.38).round())
}

/// Adwaita `title-1`: 24, Bold.
pub fn headline_medium(s: impl Into<SharedString>) -> Div {
    styled(s, 24.0, BOLD, 30.0)
}

/// Adwaita `title-2`: 20, Bold.
pub fn headline_small(s: impl Into<SharedString>) -> Div {
    styled(s, 20.0, BOLD, 26.0)
}

/// Adwaita `title-2` / dialog heading: 18, Bold.
pub fn title_large(s: impl Into<SharedString>) -> Div {
    styled(s, 18.0, BOLD, 24.0)
}

/// Adwaita `title-3` (chat names, header bar titles): 15, SemiBold.
pub fn title_medium(s: impl Into<SharedString>) -> Div {
    styled(s, 15.0, SEMIBOLD, 20.0)
}

/// Adwaita `heading` (section headers, sidebar groups): 13.5, SemiBold.
pub fn title_small(s: impl Into<SharedString>) -> Div {
    styled(s, 13.5, SEMIBOLD, 18.0)
}

/// Adwaita `body` (messages, preference row titles): 14, Regular.
pub fn body_large(s: impl Into<SharedString>) -> Div {
    styled(s, 14.0, REGULAR, 20.0)
}

/// Supporting body text: 13, Regular.
pub fn body_medium(s: impl Into<SharedString>) -> Div {
    styled(s, 13.0, REGULAR, 18.0)
}

/// Adwaita `caption` (subtitles, hints): 12, Regular.
pub fn body_small(s: impl Into<SharedString>) -> Div {
    styled(s, 12.0, REGULAR, 16.0)
}

/// Button / control label: 13.5, SemiBold.
pub fn label_large(s: impl Into<SharedString>) -> Div {
    styled(s, 13.5, SEMIBOLD, 18.0)
}

/// List timestamps, badges, day headers: 12, Medium.
pub fn label_medium(s: impl Into<SharedString>) -> Div {
    styled(s, 12.0, MEDIUM, 16.0)
}

/// Bubble timestamps, compact metadata: 11, Medium.
pub fn label_small(s: impl Into<SharedString>) -> Div {
    styled(s, 11.0, MEDIUM, 14.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fractional_text_sizes_align_to_device_pixels() {
        for scale in [1.25, 4.0 / 3.0, 1.5] {
            for size in [11.0, 13.0, 14.0, 15.0, 20.0] {
                let physical = snap_size(size, scale) * scale;
                assert!((physical - physical.round()).abs() < 0.0001);
            }
        }
        assert_eq!(snap_size(14.0, 1.0), 14.0);
        assert_eq!(snap_size(14.0, 2.0), 14.0);
    }

    #[test]
    fn sfnt_table_probe_detects_colrv1_and_cbdt() {
        let mut colrv1 = vec![0u8; 32];
        colrv1[4..6].copy_from_slice(&1u16.to_be_bytes());
        colrv1[12..16].copy_from_slice(b"COLR");
        colrv1[20..24].copy_from_slice(&28u32.to_be_bytes());
        colrv1[24..28].copy_from_slice(&4u32.to_be_bytes());
        colrv1[28..30].copy_from_slice(&1u16.to_be_bytes());
        assert!(!sfnt_has_cbdt(&colrv1));
        assert_eq!(sfnt_colr_version(&colrv1), Some(1));

        let mut cbdt = vec![0u8; 32];
        cbdt[4..6].copy_from_slice(&1u16.to_be_bytes());
        cbdt[12..16].copy_from_slice(b"CBDT");
        cbdt[20..24].copy_from_slice(&28u32.to_be_bytes());
        cbdt[24..28].copy_from_slice(&4u32.to_be_bytes());
        assert!(sfnt_has_cbdt(&cbdt));
        assert_eq!(sfnt_colr_version(&cbdt), None);
    }
}
