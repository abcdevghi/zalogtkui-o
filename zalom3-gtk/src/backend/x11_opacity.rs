//! X11 visual depth probe and EWMH `_NET_WM_WINDOW_OPACITY` controller.
//!
//! On X11, per-pixel background transparency requires a 32-bit ARGB window visual (`depth == 32`),
//! an active X11 compositor (`_NET_WM_CM_S<screen>`), and a GPU swapchain that supports a
//! non-opaque `CompositeAlphaMode`. When a 24-bit visual is used, no compositor is running, or the
//! user selects whole-window opacity for Vulkan drivers that only expose `Opaque` swapchains, this
//! module probes the window geometry / compositor state and applies `_NET_WM_WINDOW_OPACITY` so
//! the background never gets muddied into gray.

/// Probed X11 capabilities for the active window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct X11OpacityInfo {
    pub is_x11: bool,
    pub window_id: u32,
    pub depth: u8,
    pub argb_visual: bool,
    pub compositor_active: bool,
}

/// Converts a clamped UI opacity (`0.40..=1.0`) to an EWMH `_NET_WM_WINDOW_OPACITY` cardinal,
/// returning `None` when effectively opaque (`>= 0.999`).
pub fn opacity_to_cardinal(opacity: f32) -> Option<u32> {
    if opacity >= 0.999 {
        None
    } else {
        let clamped = opacity.clamp(0.40, 1.0) as f64;
        Some((clamped * (u32::MAX as f64)).round() as u32)
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use x11rb::connection::Connection as _;
    use x11rb::protocol::xproto::{Atom, AtomEnum, ConnectionExt as _, PropMode};
    use x11rb::rust_connection::RustConnection;
    use x11rb::wrapper::ConnectionExt as _;

    use super::X11OpacityInfo;

    pub struct X11OpacityController {
        conn: RustConnection,
        screen_num: usize,
        opacity_atom: Atom,
        blur_atom: Atom,
        cm_atom: Atom,
        cm_owner_atom: Atom,
        wm_check_atom: Atom,
    }

    impl X11OpacityController {
        pub fn connect() -> Option<Self> {
            let (conn, screen_num) = x11rb::connect(None).ok()?;
            let opacity_atom = conn
                .intern_atom(false, b"_NET_WM_WINDOW_OPACITY")
                .ok()?
                .reply()
                .ok()?
                .atom;
            let blur_atom = conn
                .intern_atom(false, b"_KDE_NET_WM_BLUR_BEHIND_REGION")
                .ok()?
                .reply()
                .ok()?
                .atom;
            let cm_name = format!("_NET_WM_CM_S{screen_num}");
            let cm_atom = conn
                .intern_atom(false, cm_name.as_bytes())
                .ok()?
                .reply()
                .ok()?
                .atom;
            let cm_owner_atom = conn
                .intern_atom(false, b"_NET_WM_CM_OWNER")
                .ok()
                .and_then(|c| c.reply().ok())
                .map(|r| r.atom)
                .unwrap_or(x11rb::NONE);
            let wm_check_atom = conn
                .intern_atom(false, b"_NET_SUPPORTING_WM_CHECK")
                .ok()
                .and_then(|c| c.reply().ok())
                .map(|r| r.atom)
                .unwrap_or(x11rb::NONE);
            Some(Self {
                conn,
                screen_num,
                opacity_atom,
                blur_atom,
                cm_atom,
                cm_owner_atom,
                wm_check_atom,
            })
        }

        pub fn probe(&self, window_id: u32) -> X11OpacityInfo {
            let depth = self
                .conn
                .get_geometry(window_id)
                .ok()
                .and_then(|c| c.reply().ok())
                .map(|g| g.depth)
                .unwrap_or(0);

            let root = self
                .conn
                .setup()
                .roots
                .get(self.screen_num)
                .map(|s| s.root)
                .unwrap_or(0);

            // Method 1: Check _NET_WM_CM_S{screen_num} and _NET_WM_CM_S{root} selection owner
            let method1 = self
                .conn
                .get_selection_owner(self.cm_atom)
                .ok()
                .and_then(|c| c.reply().ok())
                .is_some_and(|r| r.owner != x11rb::NONE)
                || (root != 0 && {
                    let root_cm_name = format!("_NET_WM_CM_S{root}");
                    self.conn
                        .intern_atom(false, root_cm_name.as_bytes())
                        .ok()
                        .and_then(|c| c.reply().ok())
                        .and_then(|r| self.conn.get_selection_owner(r.atom).ok())
                        .and_then(|c| c.reply().ok())
                        .is_some_and(|r| r.owner != x11rb::NONE)
                });

            // Method 2: Check _NET_WM_CM_OWNER property on root window
            let method2 = root != 0
                && self.cm_owner_atom != x11rb::NONE
                && self
                    .conn
                    .get_property(false, root, self.cm_owner_atom, AtomEnum::WINDOW, 0, 1)
                    .ok()
                    .and_then(|c| c.reply().ok())
                    .is_some_and(|r| r.value_len > 0);

            // Method 3: Check _NET_SUPPORTING_WM_CHECK property on root window
            let method3 = root != 0
                && self.wm_check_atom != x11rb::NONE
                && self
                    .conn
                    .get_property(false, root, self.wm_check_atom, AtomEnum::WINDOW, 0, 1)
                    .ok()
                    .and_then(|c| c.reply().ok())
                    .is_some_and(|r| r.value_len > 0);

            let compositor_active = method1 || method2 || method3;
            X11OpacityInfo {
                is_x11: true,
                window_id,
                depth,
                argb_visual: depth == 32,
                compositor_active,
            }
        }

        pub fn set_opacity(&self, window_id: u32, cardinal: Option<u32>) -> bool {
            let res = match cardinal {
                Some(val) => self.conn.change_property32(
                    PropMode::REPLACE,
                    window_id,
                    self.opacity_atom,
                    AtomEnum::CARDINAL,
                    &[val],
                ),
                None => self.conn.delete_property(window_id, self.opacity_atom),
            };
            if res.is_err() {
                return false;
            }
            self.conn.flush().is_ok()
        }

        /// Requests X11 compositor blur behind the whole window (`_KDE_NET_WM_BLUR_BEHIND_REGION = [0]`),
        /// supported by KWin and Picom-style compositors.
        pub fn set_blur_behind(&self, window_id: u32, enabled: bool) -> bool {
            let res = if enabled {
                self.conn.change_property32(
                    PropMode::REPLACE,
                    window_id,
                    self.blur_atom,
                    AtomEnum::CARDINAL,
                    &[0],
                )
            } else {
                self.conn.delete_property(window_id, self.blur_atom)
            };
            if res.is_err() {
                return false;
            }
            self.conn.flush().is_ok()
        }
    }
}

#[cfg(not(target_os = "linux"))]
mod imp {
    use super::X11OpacityInfo;

    pub struct X11OpacityController;

    impl X11OpacityController {
        pub fn connect() -> Option<Self> {
            None
        }

        pub fn probe(&self, _window_id: u32) -> X11OpacityInfo {
            X11OpacityInfo::default()
        }

        pub fn set_opacity(&self, _window_id: u32, _cardinal: Option<u32>) -> bool {
            false
        }

        pub fn set_blur_behind(&self, _window_id: u32, _enabled: bool) -> bool {
            false
        }
    }
}

pub use imp::X11OpacityController;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cardinal_conversion_handles_bounds() {
        assert_eq!(opacity_to_cardinal(1.0), None);
        assert_eq!(opacity_to_cardinal(0.9995), None);
        let half = opacity_to_cardinal(0.5).unwrap();
        assert!((half as f64 / u32::MAX as f64 - 0.5).abs() < 0.001);
        let min = opacity_to_cardinal(0.1).unwrap();
        assert!((min as f64 / u32::MAX as f64 - 0.4).abs() < 0.001);
    }
}
