//! Client-side window decorations modeled after Libadwaita's `AdwHeaderBar` for Linux
//! compositors that delegate decorations to the client (GNOME/Mutter on Wayland and some X11 WMs).
//!
//! When GPUI reports [`Decorations::Client`], [`wrap`] draws an Adwaita header bar above the app
//! (drag to move, double-click to maximize, right-click for the compositor's window menu, plus
//! flat circular minimize / maximize / close controls) and invisible resize handles on free edges.
//! Under server-side decorations it returns the content unchanged.

use gpui_kit::{
    div, px, AnyElement, ClickEvent, Context, CursorStyle, Decorations,
    InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent, ParentElement as _,
    ResizeEdge, StatefulInteractiveElement as _, Styled as _, Window,
};

use super::icons::svg_icon;
use super::theme::GtkPalette;
use super::typography as ty;
use super::{Message, ZaloApp};

/// Libadwaita header bar height.
pub const TITLEBAR_HEIGHT: f32 = 42.0;
/// Width of the invisible resize grips along free window edges.
const GRIP: f32 = 6.0;
/// Thinner top grip so the header bar drag zone and control buttons stay unobstructed.
const TOP_GRIP: f32 = 4.0;

const ICON_MINIMIZE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path fill="currentColor" d="M3 10h10v1.5H3z"/></svg>"##;
const ICON_MAXIMIZE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path fill="currentColor" d="M3.5 3.5v9h9v-9h-9zm1.5 1.5h6v6H5V5z"/></svg>"##;
const ICON_RESTORE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path fill="currentColor" d="M5.5 2.5v2h-2v9h9v-2h2v-9h-9zm1.5 1.5h6v6h-.5v-5.5H7V4zm-2 2h6v6H5V6z"/></svg>"##;
const ICON_CLOSE: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><path fill="currentColor" d="M4.22 3.16 8 6.94l3.78-3.78 1.06 1.06L9.06 8l3.78 3.78-1.06 1.06L8 9.06l-3.78 3.78-1.06-1.06L6.94 8 3.16 4.22z"/></svg>"##;

use crate::backend::gtk_settings::{parse_decoration_layout, HeaderButton};

/// Wraps `content` with a Libadwaita-style client-side header bar when the compositor asks the
/// app to draw its own decorations; otherwise returns `content` unchanged.
pub fn wrap(
    content: AnyElement,
    title: &str,
    decoration_layout: Option<&str>,
    p: &GtkPalette,
    window: &Window,
    cx: &mut Context<ZaloApp>,
) -> AnyElement {
    let Decorations::Client { tiling } = window.window_decorations() else {
        return content;
    };
    let maximized = window.is_maximized();
    let controls = window.window_controls();
    let (left_layout, right_layout) = parse_decoration_layout(decoration_layout);

    let build_button = |kind: HeaderButton, side: &'static str, cx: &mut Context<ZaloApp>| -> Option<AnyElement> {
        match kind {
            HeaderButton::Minimize if controls.minimize => Some(
                control_button(
                    if side == "l" { "csd-min-l" } else { "csd-min-r" },
                    ICON_MINIMIZE,
                    false,
                    p,
                    |_, window, _| window.minimize_window(),
                )
                .into_any_element(),
            ),
            HeaderButton::Maximize if controls.maximize => {
                let icon = if maximized { ICON_RESTORE } else { ICON_MAXIMIZE };
                Some(
                    control_button(
                        if side == "l" { "csd-max-l" } else { "csd-max-r" },
                        icon,
                        false,
                        p,
                        |_, window, _| window.zoom_window(),
                    )
                    .into_any_element(),
                )
            }
            HeaderButton::Close => {
                let close_target = cx.weak_entity();
                Some(
                    control_button(
                        if side == "l" { "csd-close-l" } else { "csd-close-r" },
                        ICON_CLOSE,
                        true,
                        p,
                        move |_, _, cx| {
                            let _ = close_target.update(cx, |app, cx| {
                                app.dispatch(Message::WindowCloseRequested, cx)
                            });
                        },
                    )
                    .into_any_element(),
                )
            }
            _ => None,
        }
    };

    let mut left_buttons = div().flex().items_center().gap(px(6.0));
    for kind in left_layout {
        if let Some(btn) = build_button(kind, "l", cx) {
            left_buttons = left_buttons.child(btn);
        }
    }
    let mut right_buttons = div().flex().items_center().justify_end().gap(px(6.0));
    for kind in right_layout {
        if let Some(btn) = build_button(kind, "r", cx) {
            right_buttons = right_buttons.child(btn);
        }
    }

    let bar = div()
        .id("csd-drag")
        .flex_none()
        .h(px(TITLEBAR_HEIGHT))
        .w_full()
        .px(px(10.0))
        .flex()
        .items_center()
        .bg(p.surface_container)
        .border_b_1()
        .border_color(p.outline_variant)
        .on_mouse_down(MouseButton::Left, |ev: &MouseDownEvent, window, _| {
            if ev.click_count >= 2 {
                window.zoom_window();
            } else {
                window.start_window_move();
            }
        })
        .on_mouse_down(MouseButton::Right, |ev: &MouseDownEvent, window, _| {
            window.show_window_menu(ev.position);
        })
        .child(div().flex_1().min_w_0().flex().items_center().child(left_buttons))
        .child(
            ty::title_small(title.to_string())
                .flex_none()
                .text_color(p.on_surface)
                .whitespace_nowrap(),
        )
        .child(div().flex_1().min_w_0().flex().items_center().justify_end().child(right_buttons));

    let mut root = div()
        .size_full()
        .relative()
        .flex()
        .flex_col()
        .child(bar)
        .child(div().flex_1().min_h_0().relative().child(content));

    if !maximized {
        let (top, bottom, left, right) = (!tiling.top, !tiling.bottom, !tiling.left, !tiling.right);
        let grip = |id: &'static str, edge: ResizeEdge, cursor: CursorStyle| {
            div()
                .id(id)
                .occlude()
                .absolute()
                .cursor(cursor)
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    cx.stop_propagation();
                    window.start_window_resize(edge);
                })
        };
        let g = px(GRIP);
        let tg = px(TOP_GRIP);
        if top {
            root = root.child(
                grip("csd-n", ResizeEdge::Top, CursorStyle::ResizeUpDown)
                    .top_0()
                    .left(g)
                    .right(g)
                    .h(tg),
            );
        }
        if bottom {
            root = root.child(grip("csd-s", ResizeEdge::Bottom, CursorStyle::ResizeUpDown).bottom_0().left(g).right(g).h(g));
        }
        if left {
            root = root.child(grip("csd-w", ResizeEdge::Left, CursorStyle::ResizeLeftRight).left_0().top(tg).bottom(g).w(g));
        }
        if right {
            root = root.child(grip("csd-e", ResizeEdge::Right, CursorStyle::ResizeLeftRight).right_0().top(tg).bottom(g).w(g));
        }
        if top && left {
            root = root.child(grip("csd-nw", ResizeEdge::TopLeft, CursorStyle::ResizeUpLeftDownRight).top_0().left_0().w(g).h(tg));
        }
        if top && right {
            root = root.child(grip("csd-ne", ResizeEdge::TopRight, CursorStyle::ResizeUpRightDownLeft).top_0().right_0().w(g).h(tg));
        }
        if bottom && left {
            root = root.child(grip("csd-sw", ResizeEdge::BottomLeft, CursorStyle::ResizeUpRightDownLeft).bottom_0().left_0().size(g));
        }
        if bottom && right {
            root = root.child(grip("csd-se", ResizeEdge::BottomRight, CursorStyle::ResizeUpLeftDownRight).bottom_0().right_0().size(g));
        }
    }
    root.into_any_element()
}

/// A 24px circular Libadwaita header-bar window button with subtle hover fill.
fn control_button(
    id: &'static str,
    icon: &'static str,
    is_close: bool,
    p: &GtkPalette,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
) -> impl IntoElement {
    let base_bg = p.on_surface.alpha(0.08);
    let hover_bg = if is_close {
        p.on_surface.alpha(0.16)
    } else {
        p.on_surface.alpha(0.14)
    };
    div()
        .id(id)
        .size(px(24.0))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(base_bg)
        .hover(move |s| s.bg(hover_bg))
        .cursor(CursorStyle::PointingHand)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(on_click)
        .child(svg_icon(icon, 14.0, p.on_surface))
}
