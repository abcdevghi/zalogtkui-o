# Zalỏ (GTK / Libadwaita for Linux)

**Zalỏ** is a **100% pure-Rust** native desktop client for a **personal Zalo account** skinned exclusively with a **GTK4 / Libadwaita** visual design system (replacing Material 3 Expressive entirely).

Fork of [`ReptalicaReborn/zalom3uiwindows`](https://github.com/ReptalicaReborn/zalom3uiwindows) — the GTK4 / Libadwaita Linux port of the Zalỏ desktop client.

It embeds the Rust core (`zalo-proto`, `zalo-media`, `zalo-server`) from [`ReptalicaReborn/zalom3ui`](https://github.com/ReptalicaReborn/zalom3ui) inside a single native [GPUI](https://gpui.rs) executable rendering through Vulkan on Wayland or X11 in a **2-process Eco Tray architecture** (headless background tray daemon + on-demand GPUI window).

> [!WARNING]
> This is **unofficial**. It is not affiliated with or endorsed by Zalo/VNG, and using it is against Zalo's Terms of Service. Use a secondary account if you can, and expect it to break if Zalo changes its web protocol.

## GTK4 / Libadwaita Skin (Sole Skin)

All Material 3 Expressive themes, tokens, widgets, shapes, ripples, bouncy overshoot springs, AMOLED/Gold modes, 4× Easter egg, and bundled Roboto fonts have been removed. The app uses a single **GTK4 / Libadwaita** skin:

- **Palette & Surfaces**: Adwaita Light (`#FAFAFA` window, `#FFFFFF` view/card, `#EBEBED` headerbar/sidebar, `#DCDCE0` hairline borders) and Adwaita Dark (`#222226` window, `#1D1D20` view, `#2E2E32` headerbar/sidebar, `#36363A` popover, `#3C3C42` borders).
- **Accents**: All 7 official Libadwaita accents (**Blue**, **Amber**, **Red**, **Green**, **Purple**, **Teal**, **Slate**) plus **System Accent** via XDG Desktop Portal (`org.freedesktop.appearance accent-color`, falling back to GNOME's `accent-color`).
- **Typography**: System `Cantarell` UI font with fallbacks (`Adwaita Sans`, `Noto Sans`, `Liberation Sans`, `DejaVu Sans`) and automatic Linux emoji font detection (no embedded Roboto TTFs).
- **Layout & Controls**: `AdwHeaderBar` (`42px`, centered title, hairline border, flat circular `24px` window controls), `.boxed-list` grouped settings (`12px` radius, `1px` borders), GTK `.linked` connected button groups, `GtkSwitch` (`44×24px`), `GtkSlider`, `GtkSelect` popover, `GtkProgressBar`, rotating symbolic spinner, `AdwToast` snackbars, `AdwStatusPage` empty states, and crisp `6px` rounded buttons/inputs without Material ripples.
- **Motion**: Critically damped GTK / Libadwaita easing and springs (respects *Reduced motion*).

## Architecture

- `--daemon`: Headless resident tray daemon (`EmbeddedCore`, `ksni` StatusNotifierItem tray over D-Bus, freedesktop notifications, scheduler, optional Android relay server, authenticated loopback IPC). Uses `malloc_trim` on Linux for minimal idle memory.
- `--ui`: On-demand GPUI window rendered over Vulkan (Wayland/X11) with 32 MiB GPU picture store, inline voice player (`symphonia` + `cpal`), and 1:1 Opus/OpenH264 voice & video calls.
- Single-binary CLI flags: `--minimized`, `--daemon`, `--quit-daemon`, `--single-process`, `--ui`.

## Linux Platform Integration

| Feature | Linux implementation |
| :--- | :--- |
| System tray + unread badge | `ksni` StatusNotifierItem over D-Bus (KDE/XFCE/Cinnamon work out of the box; GNOME needs the AppIndicator extension). |
| Start at login | `~/.config/autostart/zalom3ui.desktop` |
| System accent color | XDG Desktop Portal `org.freedesktop.appearance accent-color`, falling back to GNOME `accent-color` |
| Notifications | freedesktop notifications (`notify-rust`) |
| File dialogs | XDG Desktop Portal (`rfd`) |
| App lock | PIN lock |
| Data folder | `~/.local/share/Zalom3UI` (or `data/` beside the binary with `portable.flag`) |
| Daemon memory trim | `malloc_trim` |
| Updater | Checks GitHub Releases for `zalom3ui-linux-*.tar.gz`, verifies SHA-256, and replaces the installed binary in place |

## Building on Linux

### Prerequisites

Rust **≥ 1.98** is required, along with system development headers:

```bash
# Fedora
sudo dnf install gcc gcc-c++ pkgconf alsa-lib-devel libxkbcommon-devel libxkbcommon-x11-devel \
    wayland-devel fontconfig-devel freetype-devel libX11-devel libxcb-devel dbus-devel vulkan-loader-devel

# Debian / Ubuntu
sudo apt install build-essential pkg-config libasound2-dev libxkbcommon-dev libxkbcommon-x11-dev \
    libwayland-dev libfontconfig-dev libx11-xcb-dev libdbus-1-dev libvulkan1
```

### Build, Test & Install (per user, no root)

```bash
# Run unit tests
cargo test --lib

# Build stripped Linux release binary
cargo build --profile release-linux --bin zalom3ui-windows

# Install binary (~/.local/bin/zalom3ui), desktop entry, and icons
packaging/linux/install.sh

# Uninstall (keeps data in ~/.local/share/Zalom3UI)
packaging/linux/install.sh --uninstall
```

> **Note**: The Cargo package/binary name remains `zalom3ui-windows` for compatibility with `packaging/linux/install.sh` and upstream CI scripts; `install.sh` installs the executable as `~/.local/bin/zalom3ui`.

### Demo Mode (UI development)

```bash
ZALO_DEMO=1 cargo run
ZALO_DEMO=1 ZALO_DEMO_DARK=1 ZALO_DEMO_VIEW=settings:appearance cargo run
ZALO_DEMO=1 ZALO_DEMO_VIEW=chat ZALO_DEMO_SIZE=420x760 cargo run
```
