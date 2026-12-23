//! Reads live system GTK settings on Linux (X11 and Wayland) with zero C dependencies.
//!
//! Sources (later overrides earlier):
//! 1. `gsettings` / XDG Desktop Portal (`color-scheme`, `accent-color`, `gtk-theme`, `font-name`,
//!    `enable-animations`).
//! 2. `$XDG_CONFIG_HOME/gtk-3.0/settings.ini` then `gtk-4.0/settings.ini`.
//! 3. `$GTK_THEME` environment override (including `:dark` / `:light` variants).
//! 4. Installed GTK theme CSS (`gtk-4.0/gtk.css` or `gtk-3.0/gtk.css`, plus `gtk-dark.css` when
//!    dark) following relative `@import url("...")` statements.
//! 5. User CSS overrides (`$XDG_CONFIG_HOME/gtk-3.0/gtk.css`, then `gtk-4.0/gtk.css`) — where
//!    Libadwaita, Gradience, nwg-look, Matugen, and Pywal write `@define-color` palettes.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Window control buttons parsed from GTK's `gtk-decoration-layout`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeaderButton {
    Minimize,
    Maximize,
    Close,
}

/// System GTK appearance settings extracted from the Linux desktop environment.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SystemGtkSettings {
    pub theme_name: Option<String>,
    pub icon_theme: Option<String>,
    pub decoration_layout: Option<String>,
    pub prefer_dark: Option<bool>,
    pub enable_animations: Option<bool>,
    pub font_family: Option<String>,
    pub font_size_px: Option<f32>,
    pub font_label: Option<String>,
    pub accent_color: Option<String>,
    pub accent_fg_color: Option<String>,
    pub window_bg_color: Option<String>,
    pub window_fg_color: Option<String>,
    pub view_bg_color: Option<String>,
    pub view_fg_color: Option<String>,
    pub headerbar_bg_color: Option<String>,
    pub card_bg_color: Option<String>,
    pub popover_bg_color: Option<String>,
    pub border_color: Option<String>,
    pub error_bg_color: Option<String>,
    pub source: Option<String>,
}

impl SystemGtkSettings {
    /// Short summary string for display in Settings → Appearance.
    pub fn summary_label(&self) -> Option<String> {
        let mut parts = Vec::new();
        if let Some(theme) = &self.theme_name {
            if !theme.is_empty() {
                parts.push(theme.clone());
            }
        }
        if let Some(font) = &self.font_label {
            if !font.is_empty() {
                parts.push(font.clone());
            }
        }
        if parts.is_empty() {
            self.source.clone()
        } else {
            Some(parts.join(" · "))
        }
    }

    /// True if any GTK surface override colors were detected.
    pub fn has_surface_colors(&self) -> bool {
        self.window_bg_color.is_some()
            || self.view_bg_color.is_some()
            || self.headerbar_bg_color.is_some()
            || self.card_bg_color.is_some()
            || self.window_fg_color.is_some()
    }
}

/// Loads the user's system GTK settings from disk, environment variables, and desktop APIs.
pub fn load_system_gtk_settings() -> SystemGtkSettings {
    #[cfg(target_os = "linux")]
    {
        load_linux_gtk_settings()
    }
    #[cfg(not(target_os = "linux"))]
    {
        SystemGtkSettings::default()
    }
}

#[cfg(target_os = "linux")]
fn load_linux_gtk_settings() -> SystemGtkSettings {
    let mut out = SystemGtkSettings::default();
    let mut sources: Vec<&'static str> = Vec::new();

    let xdg_config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| dirs::home_dir().map(|h| h.join(".config")));

    let mut portal_accent: Option<String> = None;
    let mut portal_dark: Option<bool> = None;

    // 1. XDG Desktop Portal (color-scheme & accent-color)
    if let Some(o) = run_cmd(
        "gdbus",
        &[
            "call", "--session", "--timeout", "2",
            "--dest", "org.freedesktop.portal.Desktop",
            "--object-path", "/org/freedesktop/portal/desktop",
            "--method", "org.freedesktop.portal.Settings.ReadOne",
            "org.freedesktop.appearance", "color-scheme",
        ],
    ) {
        portal_dark = parse_portal_color_scheme(&o);
    }
    if let Some(o) = run_cmd(
        "gdbus",
        &[
            "call", "--session", "--timeout", "2",
            "--dest", "org.freedesktop.portal.Desktop",
            "--object-path", "/org/freedesktop/portal/desktop",
            "--method", "org.freedesktop.portal.Settings.ReadOne",
            "org.freedesktop.appearance", "accent-color",
        ],
    ) {
        portal_accent = super::core_manager::parse_portal_accent(&o);
    }

    // 1b. ~/.gtkrc-2.0 fallback (written by lxappearance, Openbox, i3, older XFCE setups).
    if let Some(home) = dirs::home_dir() {
        let gtkrc = home.join(".gtkrc-2.0");
        if let Ok(contents) = std::fs::read_to_string(&gtkrc) {
            let kv = parse_gtkrc2(&contents);
            if !kv.is_empty() {
                sources.push(".gtkrc-2.0");
                if let Some(theme) = kv.get("gtk-theme-name") {
                    out.theme_name = Some(theme.clone());
                }
                if let Some(icon_theme) = kv.get("gtk-icon-theme-name") {
                    out.icon_theme = Some(icon_theme.clone());
                }
                if let Some(font_val) = kv.get("gtk-font-name") {
                    apply_font_string(&mut out, font_val);
                }
            }
        }
    }

    // 2. gsettings (org.gnome.desktop.interface / wm.preferences) — works on GNOME, Cinnamon,
    //    XFCE-with-gsettings, and X11 setups using xdg-desktop-portal-gtk.
    if let Some(o) = run_cmd("gsettings", &["get", "org.gnome.desktop.interface", "gtk-theme"]) {
        if let Some(v) = unquote_gsettings(&o) {
            out.theme_name = Some(v);
        }
    }
    if let Some(o) = run_cmd("gsettings", &["get", "org.gnome.desktop.interface", "icon-theme"]) {
        if let Some(v) = unquote_gsettings(&o) {
            out.icon_theme = Some(v);
        }
    }
    if let Some(o) = run_cmd("gsettings", &["get", "org.gnome.desktop.interface", "font-name"]) {
        if let Some(v) = unquote_gsettings(&o) {
            apply_font_string(&mut out, &v);
        }
    }
    if let Some(o) = run_cmd("gsettings", &["get", "org.gnome.desktop.wm.preferences", "button-layout"]) {
        if let Some(v) = unquote_gsettings(&o) {
            out.decoration_layout = Some(v);
        }
    }
    if let Some(o) = run_cmd(
        "gsettings",
        &["get", "org.gnome.desktop.interface", "enable-animations"],
    ) {
        match o.trim() {
            "true" => out.enable_animations = Some(true),
            "false" => out.enable_animations = Some(false),
            _ => {}
        }
    }
    if portal_dark.is_none() {
        if let Some(o) = run_cmd(
            "gsettings",
            &["get", "org.gnome.desktop.interface", "color-scheme"],
        ) {
            if let Some(v) = unquote_gsettings(&o) {
                match v.as_str() {
                    "prefer-dark" => portal_dark = Some(true),
                    "prefer-light" => portal_dark = Some(false),
                    _ => {}
                }
            }
        }
    }
    if portal_accent.is_none() {
        if let Some(o) = run_cmd(
            "gsettings",
            &["get", "org.gnome.desktop.interface", "accent-color"],
        ) {
            portal_accent = super::core_manager::gnome_named_accent_hex(&o);
        }
    }

    let mut ini_prefer_dark: Option<bool> = None;

    // 3. GTK settings.ini (GTK3 then GTK4 so GTK4 wins on conflict)
    if let Some(cfg_dir) = &xdg_config {
        for (rel, label) in [
            ("gtk-3.0/settings.ini", "GTK3 settings.ini"),
            ("gtk-4.0/settings.ini", "GTK4 settings.ini"),
        ] {
            let path = cfg_dir.join(rel);
            if let Ok(contents) = std::fs::read_to_string(&path) {
                let kv = parse_ini_settings(&contents);
                if kv.is_empty() {
                    continue;
                }
                if !sources.contains(&label) {
                    sources.push(label);
                }
                if let Some(theme) = kv.get("gtk-theme-name") {
                    if !theme.is_empty() {
                        out.theme_name = Some(theme.clone());
                    }
                }
                if let Some(icon_theme) = kv.get("gtk-icon-theme-name") {
                    if !icon_theme.is_empty() {
                        out.icon_theme = Some(icon_theme.clone());
                    }
                }
                if let Some(layout) = kv.get("gtk-decoration-layout") {
                    out.decoration_layout = Some(layout.clone());
                }
                if let Some(dark_val) = kv.get("gtk-application-prefer-dark-theme") {
                    if let Some(b) = parse_ini_bool(dark_val) {
                        ini_prefer_dark = Some(b);
                    }
                }
                if let Some(anim_val) = kv.get("gtk-enable-animations") {
                    if let Some(b) = parse_ini_bool(anim_val) {
                        out.enable_animations = Some(b);
                    }
                }
                if let Some(font_val) = kv.get("gtk-font-name") {
                    apply_font_string(&mut out, font_val);
                }
            }
        }
    }

    // 4. $GTK_THEME environment override (e.g. `Arc-Dark` or `Adwaita:dark`)
    let mut env_variant_dark: Option<bool> = None;
    if let Ok(gtk_theme_env) = std::env::var("GTK_THEME") {
        let trimmed = gtk_theme_env.trim();
        if !trimmed.is_empty() {
            if let Some((name, variant)) = trimmed.split_once(':') {
                if !name.trim().is_empty() {
                    out.theme_name = Some(name.trim().to_string());
                }
                let v = variant.trim().to_ascii_lowercase();
                if v == "dark" {
                    env_variant_dark = Some(true);
                } else if v == "light" {
                    env_variant_dark = Some(false);
                }
            } else {
                out.theme_name = Some(trimmed.to_string());
            }
            sources.push("$GTK_THEME");
        }
    }

    // Determine initial dark preference before selecting `gtk-dark.css` vs `gtk.css`.
    let name_implies_dark = out
        .theme_name
        .as_deref()
        .is_some_and(theme_name_looks_dark);
    out.prefer_dark = env_variant_dark
        .or(ini_prefer_dark)
        .or(portal_dark)
        .or(name_implies_dark.then_some(true));

    // 5. Parse @define-color palette from installed theme CSS, then user gtk.css overrides.
    let mut raw_colors: HashMap<String, String> = HashMap::new();
    let want_dark = out.prefer_dark.unwrap_or(false);

    if let Some(theme_name) = out.theme_name.clone() {
        if let Some(theme_css) = find_installed_theme_css(&theme_name, want_dark) {
            let mut visited = Vec::new();
            collect_define_colors(&theme_css, &mut raw_colors, &mut visited, 0);
        }
    }
    if let Some(cfg_dir) = &xdg_config {
        for (rel, label) in [
            ("gtk-3.0/gtk.css", "gtk-3.0/gtk.css"),
            ("gtk-4.0/gtk.css", "gtk-4.0/gtk.css"),
        ] {
            let css_path = cfg_dir.join(rel);
            if css_path.is_file() {
                let mut visited = Vec::new();
                let before = raw_colors.len();
                collect_define_colors(&css_path, &mut raw_colors, &mut visited, 0);
                if raw_colors.len() > before || !sources.contains(&label) {
                    if !sources.contains(&label) {
                        sources.push(label);
                    }
                }
            }
        }
    }

    let pick = |keys: &[&str]| -> Option<String> {
        for key in keys {
            if let Some(hex) = resolve_named_color(key, &raw_colors, 0) {
                return Some(hex);
            }
        }
        None
    };

    out.accent_color =
        pick(&["accent_bg_color", "accent_color", "theme_selected_bg_color"]).or(portal_accent);
    out.accent_fg_color = pick(&["accent_fg_color", "theme_selected_fg_color"]);
    out.window_bg_color = pick(&["window_bg_color", "theme_bg_color"]);
    out.window_fg_color = pick(&["window_fg_color", "theme_fg_color"]);
    out.view_bg_color = pick(&["view_bg_color", "theme_base_color"]);
    out.view_fg_color = pick(&["view_fg_color", "theme_text_color"]);
    out.headerbar_bg_color = pick(&["headerbar_bg_color", "sidebar_bg_color", "theme_bg_color"]);
    out.card_bg_color = pick(&["card_bg_color", "view_bg_color", "theme_base_color"]);
    out.popover_bg_color = pick(&["popover_bg_color", "card_bg_color", "window_bg_color"]);
    out.border_color = pick(&["borders", "headerbar_border_color", "unfocused_borders"]);
    out.error_bg_color = pick(&["error_bg_color", "destructive_bg_color", "error_color"]);

    // If dark preference was still unknown, infer from parsed window_bg_color luminance.
    if out.prefer_dark.is_none() {
        if let Some(bg_hex) = &out.window_bg_color {
            if let Some(lum) = hex_luminance(bg_hex) {
                out.prefer_dark = Some(lum < 0.45);
            }
        }
    }

    if !sources.is_empty() {
        out.source = Some(sources.join(" · "));
    }
    out
}

#[cfg(target_os = "linux")]
fn run_cmd(cmd: &str, args: &[&str]) -> Option<String> {
    let out = std::process::Command::new(cmd)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(target_os = "linux")]
fn unquote_gsettings(s: &str) -> Option<String> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return None;
    }
    let inner = trimmed
        .strip_prefix('\'')
        .and_then(|x| x.strip_suffix('\''))
        .unwrap_or(trimmed)
        .trim();
    (!inner.is_empty()).then(|| inner.to_string())
}

#[cfg(target_os = "linux")]
fn apply_font_string(out: &mut SystemGtkSettings, raw: &str) {
    if let Some((family, size_px)) = parse_pango_font(raw) {
        out.font_family = Some(family);
        out.font_size_px = size_px;
        out.font_label = Some(raw.trim().to_string());
    }
}

#[cfg(target_os = "linux")]
fn find_installed_theme_css(theme_name: &str, want_dark: bool) -> Option<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Some(home) = dirs::home_dir() {
        roots.push(home.join(".local/share/themes"));
        roots.push(home.join(".themes"));
    }
    if let Ok(data_dirs) = std::env::var("XDG_DATA_DIRS") {
        for dir in data_dirs.split(':').filter(|d| !d.is_empty()) {
            roots.push(PathBuf::from(dir).join("themes"));
        }
    }
    roots.push(PathBuf::from("/usr/local/share/themes"));
    roots.push(PathBuf::from("/usr/share/themes"));

    let subdirs = if want_dark {
        [
            "gtk-4.0/gtk-dark.css",
            "gtk-4.0/gtk.css",
            "gtk-3.0/gtk-dark.css",
            "gtk-3.0/gtk.css",
        ]
    } else {
        [
            "gtk-4.0/gtk.css",
            "gtk-3.0/gtk.css",
            "gtk-4.0/gtk-dark.css",
            "gtk-3.0/gtk-dark.css",
        ]
    };

    for root in roots {
        let base = root.join(theme_name);
        if !base.is_dir() {
            continue;
        }
        for rel in subdirs {
            let candidate = base.join(rel);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

/// Parses `gdbus` output of `org.freedesktop.appearance color-scheme` (0=none, 1=dark, 2=light).
pub fn parse_portal_color_scheme(output: &str) -> Option<bool> {
    for tok in output.split(|c: char| !c.is_ascii_digit()) {
        if let Ok(v) = tok.parse::<u32>() {
            return match v {
                1 => Some(true),
                2 => Some(false),
                _ => None,
            };
        }
    }
    None
}

/// Parses GTK `gtk-decoration-layout` (e.g. `":minimize,maximize,close"`, `"close:maximize"`,
/// `"close,minimize,maximize:"`) into `(left_buttons, right_buttons)`.
pub fn parse_decoration_layout(layout: Option<&str>) -> (Vec<HeaderButton>, Vec<HeaderButton>) {
    let raw = layout.unwrap_or(":minimize,maximize,close").trim();
    let (left_str, right_str) = match raw.split_once(':') {
        Some((l, r)) => (l, r),
        None => ("", raw),
    };
    let parse_side = |s: &str| -> Vec<HeaderButton> {
        s.split(',')
            .filter_map(|tok| match tok.trim().to_ascii_lowercase().as_str() {
                "minimize" => Some(HeaderButton::Minimize),
                "maximize" => Some(HeaderButton::Maximize),
                "close" => Some(HeaderButton::Close),
                _ => None,
            })
            .collect()
    };
    (parse_side(left_str), parse_side(right_str))
}

/// Parses `~/.gtkrc-2.0` key/value assignments (e.g. `gtk-theme-name="Arc-Dark"`).
pub fn parse_gtkrc2(contents: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for raw_line in contents.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim().trim_matches(|c| c == '"' || c == '\'').to_string();
            if !key.is_empty() && !val.is_empty() && (key.starts_with("gtk-")) {
                map.insert(key, val);
            }
        }
    }
    map
}

/// Parses the `[Settings]` section of a GTK `settings.ini` file into lowercase key/value pairs.
pub fn parse_ini_settings(contents: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let mut in_settings = false;
    for raw_line in contents.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_settings = line[1..line.len() - 1].trim().eq_ignore_ascii_case("Settings");
            continue;
        }
        if !in_settings {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim().trim_matches('"').to_string();
            if !key.is_empty() && !val.is_empty() {
                map.insert(key, val);
            }
        }
    }
    map
}

/// Parses common GTK `settings.ini` boolean encodings (`1`/`0`, `true`/`false`, `yes`/`no`).
pub fn parse_ini_bool(val: &str) -> Option<bool> {
    match val.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Some(true),
        "0" | "false" | "no" | "off" => Some(false),
        _ => None,
    }
}

/// Heuristic to detect dark GTK theme names (e.g. `Arc-Dark`, `Adwaita-dark`, `Breeze:dark`).
pub fn theme_name_looks_dark(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    lower.ends_with("-dark")
        || lower.ends_with("_dark")
        || lower.ends_with(":dark")
        || lower.ends_with(" dark")
        || lower.contains("-dark-")
        || lower == "dark"
}

/// Parses a Pango `gtk-font-name` (e.g. `"Inter Semi-Bold 10"`, `"Noto Sans 10.5"`) into
/// `(family_name, size_px_at_96dpi)`.
pub fn parse_pango_font(raw: &str) -> Option<(String, Option<f32>)> {
    let tokens: Vec<&str> = raw.split_whitespace().collect();
    if tokens.is_empty() {
        return None;
    }

    let mut end = tokens.len();
    let mut size_px: Option<f32> = None;

    // Optional trailing point size (e.g. "10", "10.5", "11pt", "14px")
    if let Some(last) = tokens.last() {
        let lower = last.to_ascii_lowercase();
        if let Some(num) = lower.strip_suffix("px").and_then(|n| n.parse::<f32>().ok()) {
            size_px = Some(num.clamp(10.0, 22.0));
            end -= 1;
        } else {
            let stripped = lower.strip_suffix("pt").unwrap_or(&lower);
            if let Ok(pt) = stripped.parse::<f32>() {
                // Convert Pango points (72 dpi) to CSS/GPUI logical pixels (96 dpi).
                size_px = Some((pt * 96.0 / 72.0).clamp(10.0, 22.0));
                end -= 1;
            }
        }
    }

    // Strip trailing Pango style/weight/stretch keywords.
    const STYLE_WORDS: &[&str] = &[
        "thin", "ultra-light", "ultralight", "extra-light", "extralight", "light",
        "semi-light", "semilight", "book", "regular", "normal", "roman", "medium",
        "semi-bold", "semibold", "demi-bold", "demibold", "bold", "extra-bold", "extrabold",
        "ultra-bold", "ultrabold", "heavy", "black", "ultra-black", "ultrablack",
        "italic", "oblique", "condensed", "expanded", "narrow", "semi-condensed",
    ];
    while end > 1 {
        let w = tokens[end - 1].to_ascii_lowercase();
        if STYLE_WORDS.contains(&w.as_str()) {
            end -= 1;
        } else {
            break;
        }
    }

    let family = tokens[..end].join(" ").trim().to_string();
    (!family.is_empty()).then_some((family, size_px))
}

/// Recursively extracts `@define-color name value;` entries from a GTK CSS file, following
/// relative `@import url("...");` imports up to depth 4.
pub fn collect_define_colors(
    path: &Path,
    out: &mut HashMap<String, String>,
    visited: &mut Vec<PathBuf>,
    depth: usize,
) {
    if depth > 4 {
        return;
    }
    let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    if visited.contains(&canonical) {
        return;
    }
    visited.push(canonical);

    let Ok(contents) = std::fs::read_to_string(path) else {
        return;
    };
    let parent = path.parent();
    let cleaned = strip_css_comments(&contents);

    // Follow @import statements first so local declarations in this file win.
    if let Some(dir) = parent {
        for import_rel in parse_css_imports(&cleaned) {
            if import_rel.starts_with("resource://") || import_rel.starts_with("http") {
                continue;
            }
            let target = PathBuf::from(&import_rel);
            let resolved = if target.is_absolute() {
                target
            } else {
                dir.join(target)
            };
            if resolved.is_file() {
                collect_define_colors(&resolved, out, visited, depth + 1);
            }
        }
    }

    for (name, value) in parse_define_colors(&cleaned) {
        out.insert(name, value);
    }
}

fn strip_css_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        if let Some(end) = rest[start + 2..].find("*/") {
            rest = &rest[start + 2 + end + 2..];
        } else {
            return out;
        }
    }
    out.push_str(rest);
    out
}

fn parse_css_imports(css: &str) -> Vec<String> {
    let mut imports = Vec::new();
    let mut rest = css;
    while let Some(idx) = rest.find("@import") {
        let after = &rest[idx + "@import".len()..];
        let Some(semi) = after.find(';') else {
            break;
        };
        let stmt = after[..semi].trim();
        let inner = stmt
            .strip_prefix("url(")
            .and_then(|s| s.strip_suffix(')'))
            .unwrap_or(stmt)
            .trim()
            .trim_matches(|c| c == '"' || c == '\'');
        if !inner.is_empty() {
            imports.push(inner.to_string());
        }
        rest = &after[semi + 1..];
    }
    imports
}

/// Extracts `@define-color <name> <value>;` declarations from comment-stripped CSS.
pub fn parse_define_colors(css: &str) -> Vec<(String, String)> {
    let mut entries = Vec::new();
    let mut rest = css;
    while let Some(idx) = rest.find("@define-color") {
        let after = &rest[idx + "@define-color".len()..];
        let Some(semi) = after.find(';') else {
            break;
        };
        let stmt = after[..semi].trim();
        let mut parts = stmt.splitn(2, char::is_whitespace);
        if let (Some(name), Some(val)) = (parts.next(), parts.next()) {
            let name = name.trim();
            let val = val.trim();
            if !name.is_empty() && !val.is_empty() {
                entries.push((name.to_string(), val.to_string()));
            }
        }
        rest = &after[semi + 1..];
    }
    entries
}

/// Resolves a GTK `@define-color` name through alias chains into an opaque `#RRGGBB` string.
pub fn resolve_named_color(name: &str, map: &HashMap<String, String>, depth: usize) -> Option<String> {
    if depth > 8 {
        return None;
    }
    let raw = map.get(name)?.trim();
    if let Some(alias) = raw.strip_prefix('@') {
        return resolve_named_color(alias.trim(), map, depth + 1);
    }
    parse_css_color_to_hex(raw)
}

/// Parses `#RGB`, `#RRGGBB`, `#RRGGBBAA`, `rgb(...)`, or `rgba(...)` into `#RRGGBB`.
pub fn parse_css_color_to_hex(raw: &str) -> Option<String> {
    let s = raw.trim();
    if let Some(h) = s.strip_prefix('#') {
        match h.len() {
            3 => {
                let mut chars = h.chars();
                let r = chars.next()?;
                let g = chars.next()?;
                let b = chars.next()?;
                let hex = format!("{r}{r}{g}{g}{b}{b}");
                return u32::from_str_radix(&hex, 16)
                    .ok()
                    .map(|_| format!("#{}", hex.to_ascii_uppercase()));
            }
            6 | 8 => {
                let rgb = &h[..6];
                return u32::from_str_radix(rgb, 16)
                    .ok()
                    .map(|_| format!("#{}", rgb.to_ascii_uppercase()));
            }
            _ => return None,
        }
    }

    let lower = s.to_ascii_lowercase();
    let inner = lower
        .strip_prefix("rgba(")
        .or_else(|| lower.strip_prefix("rgb("))
        .and_then(|x| x.strip_suffix(')'))?;
    let parts: Vec<&str> = inner
        .split(|c: char| c == ',' || c == '/')
        .flat_map(|seg| seg.split_whitespace())
        .filter(|seg| !seg.is_empty())
        .collect();
    if parts.len() < 3 {
        return None;
    }
    let parse_chan = |tok: &str| -> Option<u8> {
        if let Some(pct) = tok.strip_suffix('%') {
            let v: f32 = pct.parse().ok()?;
            Some((v.clamp(0.0, 100.0) * 2.55).round() as u8)
        } else {
            let v: f32 = tok.parse().ok()?;
            Some(v.clamp(0.0, 255.0).round() as u8)
        }
    };
    let r = parse_chan(parts[0])?;
    let g = parse_chan(parts[1])?;
    let b = parse_chan(parts[2])?;
    Some(format!("#{r:02X}{g:02X}{b:02X}"))
}

fn hex_luminance(hex: &str) -> Option<f32> {
    let h = hex.strip_prefix('#')?;
    if h.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&h[0..2], 16).ok()? as f32 / 255.0;
    let g = u8::from_str_radix(&h[2..4], 16).ok()? as f32 / 255.0;
    let b = u8::from_str_radix(&h[4..6], 16).ok()? as f32 / 255.0;
    Some(0.2126 * r + 0.7152 * g + 0.0722 * b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_gtk_settings_ini() {
        let ini = "
# comment
[Settings]
gtk-theme-name=Catppuccin-Mocha
gtk-application-prefer-dark-theme=1
gtk-font-name=Inter Semi-Bold 10
gtk-enable-animations=false
[Other]
gtk-theme-name=ShouldIgnore
";
        let kv = parse_ini_settings(ini);
        assert_eq!(kv.get("gtk-theme-name").map(String::as_str), Some("Catppuccin-Mocha"));
        assert_eq!(parse_ini_bool(kv.get("gtk-application-prefer-dark-theme").unwrap()), Some(true));
        assert_eq!(parse_ini_bool(kv.get("gtk-enable-animations").unwrap()), Some(false));
    }

    #[test]
    fn parses_pango_font_strings() {
        assert_eq!(parse_pango_font("Cantarell 11"), Some(("Cantarell".into(), Some(11.0 * 96.0 / 72.0))));
        assert_eq!(parse_pango_font("Inter Semi-Bold 10"), Some(("Inter".into(), Some(10.0 * 96.0 / 72.0))));
        assert_eq!(parse_pango_font("Noto Sans Regular 13px"), Some(("Noto Sans".into(), Some(13.0))));
    }

    #[test]
    fn parses_define_colors_and_aliases() {
        let css = strip_css_comments(
            "/* ignore */\n@define-color base_bg #1e1e2e;\n@define-color window_bg_color @base_bg;\n@define-color accent_bg_color rgb(137, 180, 250);\n@define-color borders #45475a80;\n",
        );
        let mut map = HashMap::new();
        for (k, v) in parse_define_colors(&css) {
            map.insert(k, v);
        }
        assert_eq!(resolve_named_color("window_bg_color", &map, 0).as_deref(), Some("#1E1E2E"));
        assert_eq!(resolve_named_color("accent_bg_color", &map, 0).as_deref(), Some("#89B4FA"));
        assert_eq!(resolve_named_color("borders", &map, 0).as_deref(), Some("#45475A"));
    }

    #[test]
    fn detects_dark_theme_names_and_portal_scheme() {
        assert!(theme_name_looks_dark("Arc-Dark"));
        assert!(theme_name_looks_dark("Adwaita-dark"));
        assert!(!theme_name_looks_dark("Adwaita"));
        assert_eq!(parse_portal_color_scheme("(<<uint32 1>>,)"), Some(true));
        assert_eq!(parse_portal_color_scheme("(<<uint32 2>>,)"), Some(false));
    }

    #[test]
    fn parses_decoration_layout_and_gtkrc2() {
        let (l, r) = parse_decoration_layout(Some("close,minimize,maximize:"));
        assert_eq!(l, vec![HeaderButton::Close, HeaderButton::Minimize, HeaderButton::Maximize]);
        assert!(r.is_empty());

        let (l2, r2) = parse_decoration_layout(Some("menu:minimize,maximize,close"));
        assert!(l2.is_empty());
        assert_eq!(r2, vec![HeaderButton::Minimize, HeaderButton::Maximize, HeaderButton::Close]);

        let rc = "gtk-theme-name=\"Gruvbox-Dark\"\ngtk-font-name=\"JetBrains Mono 10\"\n";
        let kv = parse_gtkrc2(rc);
        assert_eq!(kv.get("gtk-theme-name").map(String::as_str), Some("Gruvbox-Dark"));
        assert_eq!(kv.get("gtk-font-name").map(String::as_str), Some("JetBrains Mono 10"));
    }
}
