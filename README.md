# Zalỏ for Linux

An unofficial native Rust client for personal Zalo accounts, built with
[GPUI](https://gpui.rs) and styled after GTK4 / Libadwaita.

Fork of [ReptalicaReborn/zalom3uiwindows](https://github.com/ReptalicaReborn/zalom3uiwindows),
using the Rust core from [ReptalicaReborn/zalom3ui](https://github.com/ReptalicaReborn/zalom3ui).

> [!WARNING]
> Not affiliated with or endorsed by Zalo/VNG. Use of this client violates
> Zalo's Terms of Service, so use a secondary account if possible. It may stop
> working if Zalo changes its web protocol.

## Prerequisites

Rust 1.98 or later, plus:

```bash
# Arch / CachyOS (omit "rust" if you use rustup)
sudo pacman -S --needed base-devel rust alsa-lib libxkbcommon libxkbcommon-x11 \
    wayland fontconfig freetype2 libx11 libxcb dbus vulkan-icd-loader

# Fedora
sudo dnf install gcc gcc-c++ pkgconf alsa-lib-devel libxkbcommon-devel libxkbcommon-x11-devel \
    wayland-devel fontconfig-devel freetype-devel libX11-devel libxcb-devel dbus-devel vulkan-loader-devel

# Debian / Ubuntu
sudo apt install build-essential pkg-config libasound2-dev libxkbcommon-dev libxkbcommon-x11-dev \
    libwayland-dev libfontconfig-dev libx11-xcb-dev libdbus-1-dev libvulkan1
```

## Build and install

```bash
cargo build --profile release-linux --bin zalom3ui-windows
packaging/linux/install.sh
```

This installs `~/.local/bin/zalom3ui`, a launcher entry and icons without root.

The tray icon needs a StatusNotifierItem host. KDE Plasma provides one, GNOME
needs the AppIndicator extension, and i3 or AwesomeWM need a bridge such as
`snixembed`.

To uninstall while keeping your data:

```bash
packaging/linux/install.sh --uninstall
```

## Development

```bash
cargo test --lib
ZALO_DEMO=1 cargo run
```