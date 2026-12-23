//! Reusable GTK4 / Libadwaita widgets on GPUI.
//!
//! Conventions:
//! - Colors come from [`GtkPalette`] (`theme.rs`); pass the palette by reference.
//! - Interactive surfaces use crisp GTK hover/active highlight layers (no Material ripples or
//!   bouncy corner morphing).
//! - Overlays (dialogs, sheets, menus, toasts) take a presence `progress` (0 -> 1 entering,
//!   1 -> 0 exiting) from [`crate::ui::motion::presence`].

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::{
    canvas, div, img, px, AnimationExt as _, AnyElement, App, Bounds, ClickEvent, Context,
    Div, ElementId, Entity, ImageSource, InteractiveElement as _, IntoElement, MouseButton,
    MouseDownEvent, MouseUpEvent, ObjectFit, ParentElement, Pixels, RenderOnce,
    SharedString, SpringAnimation, Stateful, StatefulInteractiveElement as _, Styled, StyleRefinement,
    StyledImage as _, Window, Focusable as _,
};

use crate::ui::icons::{svg_icon, svg_icon_rotated, ICON_PEOPLE, ICON_PERSON, ICON_SPINNER_ARC};
use crate::ui::motion::Motion;
use crate::ui::pictures::Picture;
use crate::ui::theme::{
    adwaita_group_radius, avatar_colors_for_theme, elevation_shadow, inverse_on_surface,
    inverse_surface, with_alpha, Color, GtkPalette, Radius, SCRIM,
};
use crate::ui::typography as ty;
use crate::ui::{Message, ZaloApp};
use crate::utils::initial;

/// A click handler as GPUI takes it.
pub type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Wraps a message as a click handler.
pub fn click(message: Message, cx: &Context<ZaloApp>) -> ClickHandler {
    Rc::new(ZaloApp::on_click(message, cx))
}

// ============================================================================
// Layout helpers
// ============================================================================

/// Horizontal flex row with children centered vertically.
pub fn row() -> Div {
    div().flex().flex_row().items_center()
}

/// Vertical flex column.
pub fn col() -> Div {
    div().flex().flex_col()
}

/// Flexible empty space.
pub fn spacer() -> Div {
    div().flex_1()
}

/// Applies per-corner radii.
pub fn with_radius<E: Styled>(el: E, r: Radius) -> E {
    el.rounded_tl(px(r.top_left))
        .rounded_tr(px(r.top_right))
        .rounded_br(px(r.bottom_right))
        .rounded_bl(px(r.bottom_left))
}

/// A vertically scrolling area. Needs a unique id.
pub fn scroll_area(id: impl Into<ElementId>) -> Stateful<Div> {
    div().id(id).overflow_y_scroll().flex().flex_col()
}

/// A horizontally scrolling row (chips, sticker strips). Needs a unique id.
pub fn hscroll_area(id: impl Into<ElementId>) -> Stateful<Div> {
    div().id(id).overflow_x_scroll().flex().flex_row().items_center()
}

/// A flat surface with rounded corners.
pub fn card(bg: Color, radius: f32) -> Div {
    div().bg(bg).rounded(px(radius))
}

/// Libadwaita dialog / popover surface: card background, hairline border, subtle shadow.
pub fn elevated_card(p: &GtkPalette, radius: f32) -> Div {
    div()
        .bg(p.surface_container_low)
        .text_color(p.on_surface)
        .rounded(px(radius))
        .border_1()
        .border_color(p.outline_variant)
        .shadow(elevation_shadow(p, 3))
}

/// 1px separator hairline in `outline_variant`.
pub fn divider(p: &GtkPalette) -> Div {
    div().h(px(1.0)).w_full().flex_none().bg(p.outline_variant)
}

// ============================================================================
// Pressable: GTK hover / active highlight surface
// ============================================================================

#[derive(Default)]
struct PressState {
    hovered: bool,
    pressed: bool,
}

/// A clickable GTK surface. Build it like a `div` (it is `Styled` and a `ParentElement`).
#[derive(IntoElement)]
pub struct Pressable {
    id: ElementId,
    base: Div,
    /// Color of the subtle hover/active overlay (the content color, e.g. `on_surface`).
    on: Color,
    bg: Option<Color>,
    radius: Radius,
    disabled: bool,
    selected: bool,
    on_click: Option<ClickHandler>,
    motion: Motion,
}

/// A clickable surface keyed by `id`, whose hover/active tint uses `on`.
pub fn pressable(id: impl Into<ElementId>, on: Color) -> Pressable {
    Pressable {
        id: id.into(),
        base: div(),
        on,
        bg: None,
        radius: Radius::all(6.0),
        disabled: false,
        selected: false,
        on_click: None,
        motion: Motion::default(),
    }
}

impl Pressable {
    /// Container color (drawn under the hover/active layer).
    pub fn surface(mut self, bg: Color) -> Self {
        self.bg = Some(bg);
        self
    }
    /// Corner radius.
    pub fn radius(mut self, r: impl Into<Radius>) -> Self {
        self.radius = r.into();
        self
    }
    /// No-op on GTK (controls retain crisp consistent corner geometry while pressed).
    pub fn pressed_radius(self, _r: f32) -> Self {
        self
    }
    /// No-op on GTK (no Material touch ripples).
    pub fn ripple(self, _ripple: bool) -> Self {
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    /// Keeps a persistent selected highlight (e.g. the open chat in the sidebar).
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }
    pub fn motion(mut self, motion: Motion) -> Self {
        self.motion = motion;
        self
    }
    pub fn on_click(mut self, handler: ClickHandler) -> Self {
        self.on_click = Some(handler);
        self
    }
    /// Dispatches `message` on click.
    pub fn on_click_msg(self, message: Message, cx: &Context<ZaloApp>) -> Self {
        self.on_click(click(message, cx))
    }
}

impl Styled for Pressable {
    fn style(&mut self) -> &mut StyleRefinement {
        self.base.style()
    }
}

impl ParentElement for Pressable {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.base.extend(elements)
    }
}

impl RenderOnce for Pressable {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Pressable {
            id,
            base,
            on,
            bg,
            radius,
            disabled,
            selected,
            on_click,
            motion,
        } = self;

        let state = window.use_keyed_state(id.clone(), cx, |_, _| PressState::default());
        let (hovered, pressed) = {
            let s = state.read(cx);
            (s.hovered, s.pressed)
        };

        let target_alpha = if disabled {
            0.0
        } else {
            let mut a = 0.0_f32;
            if selected {
                a += 0.09;
            }
            if hovered {
                a += 0.06;
            }
            if pressed {
                a += 0.08;
            }
            a
        };

        let state_for_down = state.clone();
        let state_for_up = state.clone();
        let state_for_up_out = state.clone();
        let state_for_hover = state.clone();

        let overlay = with_radius(div().absolute().inset_0(), radius).with_spring(
            SharedString::from(format!("{id}-hover")),
            SpringAnimation::new(motion.fast_effects()).to(target_alpha),
            move |el, a: f32| el.bg(on.alpha(a.clamp(0.0, 0.25))),
        );

        let mut el = with_radius(base.id(id.clone()).relative().overflow_hidden(), radius)
            .when_some(bg, |el, bg| el.bg(bg))
            .child(overlay);

        if !disabled {
            el = el
                .cursor_pointer()
                .on_hover(move |hovered: &bool, _, cx| {
                    state_for_hover.update(cx, |s, cx| {
                        s.hovered = *hovered;
                        cx.notify();
                    });
                })
                .on_mouse_down(MouseButton::Left, move |_: &MouseDownEvent, _, cx| {
                    state_for_down.update(cx, |s, cx| {
                        s.pressed = true;
                        cx.notify();
                    });
                })
                .on_mouse_up(MouseButton::Left, move |_: &MouseUpEvent, _, cx| {
                    release(&state_for_up, cx);
                })
                .on_mouse_up_out(MouseButton::Left, move |_: &MouseUpEvent, _, cx| {
                    release(&state_for_up_out, cx);
                });
            if let Some(handler) = on_click {
                let state_for_click = state.clone();
                el = el.on_click(move |ev, window, cx| {
                    release(&state_for_click, cx);
                    handler(ev, window, cx);
                });
            }
        } else {
            el = el.opacity(0.45);
        }

        el
    }
}

fn release(state: &Entity<PressState>, cx: &mut App) {
    state.update(cx, |s, cx| {
        if s.pressed {
            s.pressed = false;
            cx.notify();
        }
    });
}

use gpui_kit::prelude::FluentBuilder as _;

// ============================================================================
// Buttons
// ============================================================================

/// Which GTK button style.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    Filled,
    Tonal,
    Outlined,
    Text,
    Danger,
}

/// A GTK4 / Libadwaita button (`34px` tall, `6px` corners).
pub fn button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    kind: ButtonKind,
    p: &GtkPalette,
    message: Message,
    cx: &Context<ZaloApp>,
) -> Pressable {
    button_with_icon(id, None, label, kind, p, message, cx)
}

/// [`button`] with a leading 16px symbolic icon.
pub fn button_with_icon(
    id: impl Into<ElementId>,
    icon: Option<&'static str>,
    label: impl Into<SharedString>,
    kind: ButtonKind,
    p: &GtkPalette,
    message: Message,
    cx: &Context<ZaloApp>,
) -> Pressable {
    let (bg, fg, border) = match kind {
        ButtonKind::Filled => (Some(p.primary), p.on_primary, None),
        ButtonKind::Tonal => (Some(p.surface_container_highest), p.on_surface, None),
        ButtonKind::Outlined => (Some(p.surface_container_low), p.on_surface, Some(p.outline_variant)),
        ButtonKind::Text => (None, p.primary, None),
        ButtonKind::Danger => (Some(p.error), p.on_error, None),
    };
    let mut b = pressable(id, fg)
        .radius(6.0)
        .h(px(34.0))
        .px(px(if kind == ButtonKind::Text { 10.0 } else { 16.0 }))
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .flex_none()
        .text_color(fg)
        .on_click_msg(message, cx);
    if let Some(bg) = bg {
        b = b.surface(bg);
    }
    if let Some(border) = border {
        b = b.border_1().border_color(border);
    }
    if let Some(icon) = icon {
        b = b.child(svg_icon(icon, 16.0, fg));
    }
    b.child(ty::label_large(label).whitespace_nowrap())
}

/// Standard GTK header-bar / toolbar flat icon button (`34x34`, `6px` corners).
pub fn icon_button(
    id: impl Into<ElementId>,
    icon: &'static str,
    tint: Color,
    p: &GtkPalette,
    message: Message,
    cx: &Context<ZaloApp>,
) -> Pressable {
    let _ = p;
    pressable(id, tint)
        .radius(6.0)
        .size(px(34.0))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .on_click_msg(message, cx)
        .child(svg_icon(icon, 20.0, tint))
}

/// A filled circular icon button (send / mic / call actions).
pub fn filled_icon_button(
    id: impl Into<ElementId>,
    icon: &'static str,
    size: f32,
    bg: Color,
    fg: Color,
    message: Message,
    cx: &Context<ZaloApp>,
) -> Pressable {
    pressable(id, fg)
        .surface(bg)
        .radius(size / 2.0)
        .size(px(size))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .on_click_msg(message, cx)
        .child(svg_icon(icon, (size * 0.48).round(), fg))
}

/// Circular Libadwaita floating action button.
pub fn fab(
    id: impl Into<ElementId>,
    icon: &'static str,
    p: &GtkPalette,
    message: Message,
    cx: &Context<ZaloApp>,
) -> Pressable {
    let mut b = pressable(id, p.on_primary)
        .surface(p.primary)
        .radius(28.0)
        .size(px(48.0))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .shadow(elevation_shadow(p, 2))
        .on_click_msg(message, cx)
        .child(svg_icon(icon, 20.0, p.on_primary));
    if !p.dark {
        b = b.border_1().border_color(with_alpha(p.primary, 0.25));
    }
    b
}

// ============================================================================
// Rows, chips, boxed-list groups
// ============================================================================

/// One row of a popover / sheet menu: 18px icon, 12px gap, 40px tall, 6px corners.
pub fn sheet_action_row(
    id: impl Into<ElementId>,
    icon: &'static str,
    label: impl Into<SharedString>,
    destructive: bool,
    p: &GtkPalette,
    message: Message,
    cx: &Context<ZaloApp>,
) -> AnyElement {
    let tint = if destructive { p.error } else { p.on_surface };
    div()
        .px(px(6.0))
        .py(px(1.0))
        .child(
            pressable(id, tint)
                .radius(6.0)
                .h(px(40.0))
                .px(px(10.0))
                .flex()
                .flex_row()
                .items_center()
                .gap(px(12.0))
                .text_color(tint)
                .on_click_msg(message, cx)
                .child(svg_icon(icon, 18.0, tint))
                .child(ty::body_large(label).font_weight(ty::MEDIUM)),
        )
        .into_any_element()
}

/// Adwaita `AdwPreferencesGroup` section heading.
pub fn section_header(title: impl Into<SharedString>, p: &GtkPalette) -> Div {
    div()
        .pt(px(16.0))
        .px(px(4.0))
        .pb(px(6.0))
        .child(
            ty::title_small(title)
                .font_weight(ty::SEMIBOLD)
                .text_color(p.on_surface),
        )
}

/// Compact pill count badge (`CountBadge`).
pub fn count_badge(label: impl Into<SharedString>, bg: Color, fg: Color) -> Div {
    div()
        .h(px(20.0))
        .min_w(px(20.0))
        .px(px(6.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(bg)
        .text_color(fg)
        .child(ty::label_small(label).font_weight(ty::BOLD))
}

/// Libadwaita `.boxed-list` (`AdwPreferencesGroup`): 12px outer rounded card with a 1px hairline
/// border and 1px separators between rows.
pub fn settings_group(items: Vec<AnyElement>, p: &GtkPalette) -> Div {
    let count = items.len();
    let mut c = col()
        .w_full()
        .rounded(px(12.0))
        .overflow_hidden()
        .bg(p.surface_container_low)
        .border_1()
        .border_color(p.outline_variant);
    for (idx, item) in items.into_iter().enumerate() {
        if idx > 0 {
            c = c.child(divider(p));
        }
        c = c.child(
            with_radius(div(), adwaita_group_radius(idx, count))
                .w_full()
                .child(item),
        );
    }
    c
}

/// A clickable Adwaita action row inside a [`settings_group`].
pub fn group_row(
    id: impl Into<ElementId>,
    index: usize,
    count: usize,
    p: &GtkPalette,
    message: Message,
    cx: &Context<ZaloApp>,
) -> Pressable {
    let r = adwaita_group_radius(index, count);
    pressable(id, p.on_surface)
        .radius(r)
        .w_full()
        .min_h(px(50.0))
        .px(px(14.0))
        .py(px(10.0))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(12.0))
        .on_click_msg(message, cx)
}

/// GTK4 `.linked` segmented control (`All | Unread | Groups`): 34px tall, 6px outer corners,
/// 1px hairline border and internal vertical separators.
pub fn connected_button_group(
    id: &str,
    items: Vec<(SharedString, bool, Message)>,
    p: &GtkPalette,
    motion: Motion,
    cx: &Context<ZaloApp>,
) -> Div {
    let count = items.len();
    let mut r = row()
        .w_full()
        .rounded(px(6.0))
        .overflow_hidden()
        .border_1()
        .border_color(p.outline_variant);
    for (idx, (label, selected, message)) in items.into_iter().enumerate() {
        if idx > 0 {
            r = r.child(div().w(px(1.0)).h(px(32.0)).bg(p.outline_variant));
        }
        let (bg, fg) = if selected {
            (p.primary_container, p.on_primary_container)
        } else {
            (p.surface_container_low, p.on_surface_variant)
        };
        let radius = Radius {
            top_left: if idx == 0 { 5.0 } else { 0.0 },
            bottom_left: if idx == 0 { 5.0 } else { 0.0 },
            top_right: if idx + 1 == count { 5.0 } else { 0.0 },
            bottom_right: if idx + 1 == count { 5.0 } else { 0.0 },
        };
        r = r.child(
            pressable(SharedString::from(format!("{id}-{idx}")), fg)
                .surface(bg)
                .radius(radius)
                .motion(motion)
                .flex_1()
                .h(px(32.0))
                .px(px(10.0))
                .flex()
                .items_center()
                .justify_center()
                .text_color(fg)
                .on_click_msg(message, cx)
                .child(
                    ty::label_large(label)
                        .font_weight(if selected { ty::BOLD } else { ty::MEDIUM })
                        .whitespace_nowrap(),
                ),
        );
    }
    r
}

/// Compact GTK toggle chip (`30px`, `6px` corners).
pub fn filter_chip(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    selected: bool,
    p: &GtkPalette,
    message: Message,
    cx: &Context<ZaloApp>,
) -> Pressable {
    let (bg, fg, border) = if selected {
        (p.primary_container, p.on_primary_container, p.primary.alpha(0.4))
    } else {
        (p.surface_container_low, p.on_surface_variant, p.outline_variant)
    };
    let mut chip = pressable(id, fg)
        .surface(bg)
        .radius(6.0)
        .h(px(30.0))
        .px(px(10.0))
        .border_1()
        .border_color(border)
        .flex()
        .flex_row()
        .items_center()
        .gap(px(5.0))
        .flex_none()
        .text_color(fg)
        .on_click_msg(message, cx);
    if selected {
        chip = chip.child(svg_icon(crate::ui::icons::ICON_CHECK, 15.0, fg));
    }
    chip.child(ty::label_medium(label).whitespace_nowrap())
}

/// Compact Adwaita pill tag (`26px`).
pub fn pill_chip(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    p: &GtkPalette,
    message: Message,
    cx: &Context<ZaloApp>,
) -> Pressable {
    let (bg, fg) = if active {
        (p.primary_container, p.on_primary_container)
    } else {
        (p.surface_container_high, p.on_surface_variant)
    };
    let mut chip = pressable(id, fg)
        .surface(bg)
        .radius(13.0)
        .h(px(26.0))
        .px(px(10.0))
        .flex()
        .items_center()
        .flex_none()
        .text_color(fg)
        .on_click_msg(message, cx)
        .child(ty::label_medium(label).whitespace_nowrap());
    if active {
        chip = chip.border_1().border_color(p.primary.alpha(0.5));
    }
    chip
}

// ============================================================================
// Switch (GtkSwitch), slider (GtkScale), select (GtkDropDown)
// ============================================================================

/// Libadwaita pill switch (`44x24px`): neutral flat track when off, solid accent when on,
/// crisp white circular knob sliding cleanly between ends.
#[derive(IntoElement)]
pub struct GtkSwitch {
    id: ElementId,
    on: bool,
    p: GtkPalette,
    motion: Motion,
    on_click: Option<ClickHandler>,
    disabled: bool,
}

pub fn gtk_switch(
    id: impl Into<ElementId>,
    on: bool,
    p: &GtkPalette,
    motion: Motion,
    message: Message,
    cx: &Context<ZaloApp>,
) -> GtkSwitch {
    GtkSwitch {
        id: id.into(),
        on,
        p: *p,
        motion,
        on_click: Some(click(message, cx)),
        disabled: false,
    }
}

impl GtkSwitch {
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for GtkSwitch {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let GtkSwitch {
            id,
            on,
            p,
            motion,
            on_click,
            disabled,
        } = self;
        let target = if on { 1.0_f32 } else { 0.0 };

        let mut el = div()
            .id(id.clone())
            .w(px(44.0))
            .h(px(24.0))
            .flex_none()
            .relative()
            .rounded_full();
        if disabled {
            el = el.opacity(0.45);
        } else {
            el = el.cursor_pointer();
            if let Some(handler) = on_click {
                el = el.on_click(move |ev, window, cx| handler(ev, window, cx));
            }
        }

        let off_track = if p.dark { p.surface_container_highest } else { p.outline_variant };
        el.with_spring(
            SharedString::from(format!("{id}-thumb")),
            SpringAnimation::new(motion.fast_spatial()).to(target),
            move |el, t: f32| {
                let tc = t.clamp(0.0, 1.0);
                let track = crate::ui::theme::lerp_color(off_track, p.primary, tc);
                let left = 3.0 + 20.0 * tc;
                el.bg(track).child(
                    div()
                        .absolute()
                        .left(px(left))
                        .top(px(3.0))
                        .size(px(18.0))
                        .rounded_full()
                        .bg(Color::WHITE)
                        .shadow(elevation_shadow(&p, 1)),
                )
            },
        )
    }
}

/// GTK4 `GtkScale` slider over `range`: slim 4px track with a 18px bordered circular knob.
#[derive(IntoElement)]
pub struct GtkSlider {
    id: ElementId,
    value: f32,
    range: std::ops::RangeInclusive<f32>,
    p: GtkPalette,
    on_change: Rc<dyn Fn(f32) -> Message>,
    app: gpui_kit::WeakEntity<ZaloApp>,
}

pub fn gtk_slider(
    id: impl Into<ElementId>,
    value: f32,
    range: std::ops::RangeInclusive<f32>,
    p: &GtkPalette,
    on_change: impl Fn(f32) -> Message + 'static,
    cx: &Context<ZaloApp>,
) -> GtkSlider {
    GtkSlider {
        id: id.into(),
        value,
        range,
        p: *p,
        on_change: Rc::new(on_change),
        app: cx.weak_entity(),
    }
}

impl RenderOnce for GtkSlider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let GtkSlider {
            id,
            value,
            range,
            p,
            on_change,
            app,
        } = self;
        let bounds = window.use_keyed_state(
            SharedString::from(format!("{id}-bounds")),
            cx,
            |_, _| Rc::new(Cell::new(Bounds::<Pixels>::default())),
        );
        let dragging = window.use_keyed_state(
            SharedString::from(format!("{id}-drag")),
            cx,
            |_, _| false,
        );
        let cell = bounds.read(cx).clone();
        let (lo, hi) = (*range.start(), *range.end());
        let frac = ((value - lo) / (hi - lo)).clamp(0.0, 1.0);

        let set_from = {
            let cell = cell.clone();
            let on_change = on_change.clone();
            let app = app.clone();
            Rc::new(move |x: Pixels, cx: &mut App| {
                let b = cell.get();
                let w = f32::from(b.size.width).max(1.0);
                let f = (f32::from(x - b.origin.x) / w).clamp(0.0, 1.0);
                let v = lo + (hi - lo) * f;
                let msg = on_change(v);
                let _ = app.update(cx, |app, cx| app.dispatch(msg, cx));
            })
        };
        let set_down = set_from.clone();
        let set_move = set_from;
        let drag_down = dragging.clone();
        let drag_move = dragging.clone();
        let drag_up = dragging;
        let cell_canvas = cell;

        let track_h = 4.0;
        let knob = 18.0;
        div()
            .id(id)
            .h(px(32.0))
            .w_full()
            .relative()
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, move |ev: &MouseDownEvent, _, cx| {
                drag_down.update(cx, |d, _| *d = true);
                set_down(ev.position.x, cx);
            })
            .on_mouse_move(move |ev: &gpui_kit::MouseMoveEvent, _, cx| {
                if *drag_move.read(cx) && ev.pressed_button == Some(MouseButton::Left) {
                    set_move(ev.position.x, cx);
                }
            })
            .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                drag_up.update(cx, |d, _| *d = false);
            })
            .child(
                canvas(move |b, _, _| cell_canvas.set(b), |_, _, _, _| {})
                    .absolute()
                    .inset_0(),
            )
            .child(
                row()
                    .absolute()
                    .left_0()
                    .right_0()
                    .top(px((32.0 - track_h) / 2.0))
                    .h(px(track_h))
                    .rounded_full()
                    .bg(p.outline_variant)
                    .child(
                        div()
                            .h_full()
                            .flex_basis(gpui_kit::relative(frac))
                            .rounded_full()
                            .bg(p.primary),
                    )
                    .child(
                        div()
                            .ml(px(-knob / 2.0))
                            .size(px(knob))
                            .flex_none()
                            .rounded_full()
                            .bg(Color::WHITE)
                            .border_1()
                            .border_color(p.outline)
                            .shadow(elevation_shadow(&p, 1)),
                    )
                    .child(div().flex_1()),
            )
    }
}

/// GTK4 `GtkDropDown`: compact 38px bordered button with chevron and crisp 12px popover list.
#[derive(IntoElement)]
pub struct GtkSelect {
    id: ElementId,
    placeholder: SharedString,
    selected: Option<SharedString>,
    options: Vec<(SharedString, Message)>,
    p: GtkPalette,
    app: gpui_kit::WeakEntity<ZaloApp>,
}

pub fn gtk_select(
    id: impl Into<ElementId>,
    placeholder: impl Into<SharedString>,
    selected: Option<SharedString>,
    options: Vec<(SharedString, Message)>,
    p: &GtkPalette,
    cx: &Context<ZaloApp>,
) -> GtkSelect {
    GtkSelect {
        id: id.into(),
        placeholder: placeholder.into(),
        selected,
        options,
        p: *p,
        app: cx.weak_entity(),
    }
}

impl RenderOnce for GtkSelect {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let GtkSelect {
            id,
            placeholder,
            selected,
            options,
            p,
            app,
        } = self;
        let open = window.use_keyed_state(SharedString::from(format!("{id}-open")), cx, |_, _| false);
        let is_open = *open.read(cx);
        let menu = crate::ui::motion::presence(
            SharedString::from(format!("{id}-menu")),
            is_open,
            Duration::from_millis(160),
            window,
            cx,
        );
        let toggle = open.clone();
        let label = selected.clone().unwrap_or(placeholder);
        let label_color = if selected.is_some() { p.on_surface } else { p.on_surface_variant };

        let field = pressable(SharedString::from(format!("{id}-field")), p.on_surface)
            .surface(p.surface_container_low)
            .radius(6.0)
            .h(px(38.0))
            .w_full()
            .px(px(12.0))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.0))
            .border_1()
            .border_color(if is_open { p.primary } else { p.outline_variant })
            .on_click(Rc::new(move |_, _, cx| {
                cx.stop_propagation();
                toggle.update(cx, |o, cx| {
                    *o = !*o;
                    cx.notify();
                })
            }))
            .child(ty::body_large(label).text_color(label_color).flex_1().truncate())
            .child(crate::ui::icons::svg_icon_rotated(
                crate::ui::icons::ICON_EXPAND_MORE,
                18.0,
                p.on_surface_variant,
                if is_open { 0.5 } else { 0.0 },
            ));

        let mut root = div().relative().w_full().child(field);
        if menu.should_render() {
            let t = menu.progress;
            let mut list = col()
                .id(SharedString::from(format!("{id}-popup")))
                .occlude()
                .p(px(6.0))
                .w_full()
                .bg(p.surface_container_high)
                .border_1()
                .border_color(p.outline_variant)
                .rounded(px(12.0))
                .shadow(elevation_shadow(&p, 2))
                .opacity(t)
                .max_h(px(280.0 * t.max(0.05)))
                .overflow_hidden();
            for (idx, (option, message)) in options.into_iter().enumerate() {
                let close = open.clone();
                let app = app.clone();
                let is_sel = selected.as_ref() == Some(&option);
                list = list.child(
                    pressable(SharedString::from(format!("{id}-opt-{idx}")), p.on_surface)
                        .radius(6.0)
                        .h(px(36.0))
                        .px(px(10.0))
                        .flex()
                        .items_center()
                        .when(is_sel, |el| el.bg(p.primary_container))
                        .on_click(Rc::new(move |_, _, cx| {
                            cx.stop_propagation();
                            close.update(cx, |o, cx| {
                                *o = false;
                                cx.notify();
                            });
                            let msg = message.clone();
                            let _ = app.update(cx, |app, cx| app.dispatch(msg, cx));
                        }))
                        .child(ty::body_medium(option).truncate()),
                );
            }
            root = root.child(
                gpui_kit::deferred(
                    gpui_kit::anchored()
                        .snap_to_window_with_margin(px(8.0))
                        .child(div().w(px(300.0)).pt(px(4.0)).top(px((1.0 - t) * -6.0)).child(list)),
                )
                .with_priority(1),
            );
        }
        root
    }
}

// ============================================================================
// Text fields
// ============================================================================

/// GTK4 `GtkSearchEntry`: 36px tall, 6px corners, subtle border, leading icon.
pub fn search_field(input: &Entity<InputState>, icon: &'static str, p: &GtkPalette) -> Div {
    row()
        .h(px(36.0))
        .w_full()
        .px(px(10.0))
        .gap(px(8.0))
        .rounded(px(6.0))
        .bg(p.surface_container_lowest)
        .border_1()
        .border_color(p.outline_variant)
        .child(svg_icon(icon, 16.0, p.on_surface_variant))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .text_size(ty::text_px(14.0))
                .child(Input::new(input).appearance(false).bordered(false)),
        )
}

/// GTK4 `GtkEntry`: bordered text input (`6px` corners, accent focus ring), optional caption label.
#[derive(IntoElement)]
pub struct TextField {
    input: Entity<InputState>,
    label: Option<SharedString>,
    p: GtkPalette,
    trailing: Option<AnyElement>,
}

pub fn text_field(input: &Entity<InputState>, label: Option<&str>, p: &GtkPalette) -> TextField {
    TextField {
        input: input.clone(),
        label: label.map(|l| SharedString::from(l.to_string())),
        p: *p,
        trailing: None,
    }
}

impl TextField {
    pub fn trailing(mut self, el: impl IntoElement) -> Self {
        self.trailing = Some(el.into_any_element());
        self
    }
}

impl RenderOnce for TextField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let TextField {
            input,
            label,
            p,
            trailing,
        } = self;
        let focused = input.read(cx).focus_handle(cx).is_focused(window);
        let border = if focused { p.primary } else { p.outline_variant };
        let mut inner = col().flex_1().min_w(px(0.0)).gap(px(2.0));
        if let Some(label) = label {
            inner = inner.child(
                ty::body_small(label).text_color(if focused { p.primary } else { p.on_surface_variant }),
            );
        }
        inner = inner.child(
            div()
                .text_size(ty::text_px(14.0))
                .child(Input::new(&input).appearance(false).bordered(false)),
        );
        row()
            .w_full()
            .min_h(px(40.0))
            .px(px(12.0))
            .py(px(6.0))
            .gap(px(8.0))
            .rounded(px(6.0))
            .bg(p.surface_container_lowest)
            .border_1()
            .border_color(border)
            .child(inner)
            .children(trailing)
    }
}

/// A borderless multi-line field (the composer, notes) inside the caller's container.
pub fn bare_text_area(input: &Entity<TextareaState>) -> Div {
    div()
        .flex_1()
        .min_w(px(0.0))
        .text_size(ty::text_px(15.5))
        .child(Textarea::new(input).appearance(false).bordered(false))
}

/// A borderless single-line field inside the caller's container.
pub fn bare_input(input: &Entity<InputState>) -> Div {
    div()
        .flex_1()
        .min_w(px(0.0))
        .text_size(ty::text_px(15.5))
        .child(Input::new(input).appearance(false).bordered(false))
}

// ============================================================================
// Avatars and images
// ============================================================================

/// Person or group avatar: photo when downloaded, else the deterministic 12-color initial badge.
/// Circle for people, 30% rounded squircle for groups. Respects the `hide_avatars` privacy mode.
pub fn avatar(
    name: &str,
    image: Option<Picture>,
    key: &str,
    is_group: bool,
    size: f32,
    hide_avatars: bool,
    p: &GtkPalette,
) -> AnyElement {
    let radius = if is_group { size * 0.30 } else { size / 2.0 };
    let frame = || div().size(px(size)).flex_none().rounded(px(radius)).overflow_hidden();
    if hide_avatars {
        let icon = if is_group { ICON_PEOPLE } else { ICON_PERSON };
        return frame()
            .bg(p.surface_container_high)
            .flex()
            .items_center()
            .justify_center()
            .child(svg_icon(icon, size * 0.5, p.on_surface_variant))
            .into_any_element();
    }
    if let Some(image) = image {
        return img(ImageSource::Render(image))
            .size(px(size))
            .flex_none()
            .rounded(px(radius))
            .object_fit(ObjectFit::Cover)
            .into_any_element();
    }
    let colors = avatar_colors_for_theme(key, p.dark);
    let inner: AnyElement = if is_group && name.trim().is_empty() {
        svg_icon(ICON_PEOPLE, size * 0.5, colors.content).into_any_element()
    } else {
        ty::styled(initial(name), (size * 0.40).max(11.0), ty::SEMIBOLD, (size * 0.5).max(14.0))
            .text_color(colors.content)
            .into_any_element()
    };
    frame()
        .bg(colors.container)
        .flex()
        .items_center()
        .justify_center()
        .child(inner)
        .into_any_element()
}

/// A picture cropped to fill `width x height` with rounded corners (avatars, album tiles).
pub fn rounded_image(image: Picture, width: f32, height: f32, radius: Radius) -> AnyElement {
    with_radius(img(ImageSource::Render(image)), radius)
        .w(px(width))
        .h(px(height))
        .flex_none()
        .object_fit(ObjectFit::Cover)
        .into_any_element()
}

/// A picture fitted inside `width x height` without cropping, clipped only to `radius`.
pub fn rounded_image_contain(image: Picture, width: f32, height: f32, radius: Radius) -> AnyElement {
    with_radius(img(ImageSource::Render(image)), radius)
        .w(px(width))
        .h(px(height))
        .flex_none()
        .object_fit(ObjectFit::Contain)
        .into_any_element()
}

// ============================================================================
// Progress & loading (GtkSpinner, GtkProgressBar)
// ============================================================================

/// GTK4 `GtkSpinner`: clean rotating partial-ring arc.
pub fn loading_indicator(id: impl Into<ElementId>, size: f32, p: &GtkPalette) -> AnyElement {
    let color = p.on_surface_variant;
    let stroke = (size * 0.11).clamp(1.5, 3.0);
    div()
        .relative()
        .size(px(size))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded_full()
                .border(px(stroke))
                .border_color(with_alpha(color, 0.22)),
        )
        .with_animation(
            id,
            gpui_kit::Animation::new(Duration::from_millis(900)).repeat(),
            move |el, t| el.child(svg_icon_rotated(ICON_SPINNER_ARC, size, color, t)),
        )
        .into_any_element()
}

/// GTK4 `GtkProgressBar`: flat 6px rounded linear track with accent fill.
pub fn progress_bar(id: impl Into<ElementId>, progress: f32, p: &GtkPalette) -> AnyElement {
    let _ = id;
    let progress = progress.clamp(0.0, 1.0);
    div()
        .w_full()
        .h(px(6.0))
        .rounded_full()
        .bg(p.outline_variant)
        .overflow_hidden()
        .child(
            div()
                .h_full()
                .w(gpui_kit::relative(progress))
                .rounded_full()
                .bg(p.primary),
        )
        .into_any_element()
}

// ============================================================================
// Overlays: AdwDialog, sheet, GtkPopoverMenu, AdwToast
// ============================================================================

/// Full-window scrim (fades with `progress`) that dismisses on click and blocks events below.
fn scrim(id: &str, progress: f32, message: Message, cx: &Context<ZaloApp>) -> Stateful<Div> {
    div()
        .id(SharedString::from(id.to_string()))
        .occlude()
        .absolute()
        .inset_0()
        .bg(SCRIM.alpha(SCRIM.a * progress))
        .on_click(ZaloApp::on_click(message, cx))
}

/// Libadwaita `AdwDialog`: scrim plus centered 12px bordered surface.
pub fn dialog(
    content: impl IntoElement,
    max_width: f32,
    p: &GtkPalette,
    progress: f32,
    on_dismiss: Message,
    cx: &Context<ZaloApp>,
) -> AnyElement {
    let t = progress.clamp(0.0, 1.0);
    div()
        .absolute()
        .inset_0()
        .child(scrim("dialog-scrim", t, on_dismiss, cx))
        .child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .p(px(24.0))
                .child(
                    div()
                        .id("dialog-surface")
                        .occlude()
                        .w_full()
                        .max_w(px(max_width))
                        .max_h_full()
                        .relative()
                        .top(px((1.0 - t) * 12.0))
                        .opacity(t)
                        .child(elevated_card(p, 12.0).w_full().overflow_hidden().child(content)),
                ),
        )
        .into_any_element()
}

/// Bottom sheet anchored to the bottom edge with Adwaita 12px top corners.
pub fn bottom_sheet(
    content: impl IntoElement,
    p: &GtkPalette,
    progress: f32,
    on_dismiss: Message,
    cx: &Context<ZaloApp>,
) -> AnyElement {
    let t = progress.clamp(0.0, 1.0);
    let handle = div()
        .w(px(36.0))
        .h(px(4.0))
        .rounded_full()
        .bg(p.on_surface_variant.alpha(0.35));
    div()
        .absolute()
        .inset_0()
        .child(scrim("sheet-scrim", t, on_dismiss, cx))
        .child(
            div().absolute().inset_0().flex().flex_col().justify_end().items_center().child(
                div()
                    .id("sheet-surface")
                    .occlude()
                    .w_full()
                    .max_w(px(640.0))
                    .relative()
                    .top(px((1.0 - t) * 260.0))
                    .rounded_tl(px(12.0))
                    .rounded_tr(px(12.0))
                    .bg(p.surface_container_low)
                    .border_t_1()
                    .border_color(p.outline_variant)
                    .text_color(p.on_surface)
                    .shadow(elevation_shadow(p, 2))
                    .pb(px(16.0))
                    .child(row().w_full().justify_center().py(px(14.0)).child(handle))
                    .child(content),
            ),
        )
        .into_any_element()
}

/// GTK4 `GtkPopoverMenu` anchored to the top-end corner `top` px below the window top.
pub fn dropdown_menu(
    id: &str,
    items: Vec<(SharedString, bool, Message)>,
    top: f32,
    p: &GtkPalette,
    progress: f32,
    on_dismiss: Message,
    cx: &Context<ZaloApp>,
) -> AnyElement {
    let t = progress.clamp(0.0, 1.0);
    let mut menu = col().w(px(220.0)).max_w(px(280.0)).p(px(6.0));
    for (idx, (label, enabled, message)) in items.into_iter().enumerate() {
        let fg = if enabled { p.on_surface } else { p.on_surface.alpha(0.42) };
        menu = menu.child(
            pressable(SharedString::from(format!("{id}-item-{idx}")), fg)
                .radius(6.0)
                .w_full()
                .h(px(36.0))
                .px(px(10.0))
                .flex()
                .items_center()
                .disabled(!enabled)
                .on_click_msg(message, cx)
                .child(
                    ty::body_medium(label)
                        .font_weight(ty::REGULAR)
                        .text_color(fg)
                        .flex_1()
                        .min_w(px(0.0))
                        .truncate(),
                ),
        );
    }
    div()
        .absolute()
        .inset_0()
        .child(
            div()
                .id(SharedString::from(format!("{id}-away")))
                .occlude()
                .absolute()
                .inset_0()
                .on_click(ZaloApp::on_click(on_dismiss, cx)),
        )
        .child(
            div()
                .id(SharedString::from(format!("{id}-card")))
                .occlude()
                .absolute()
                .top(px(top - (1.0 - t) * 6.0))
                .right(px(8.0))
                .max_w(px(340.0))
                .overflow_hidden()
                .opacity(t)
                .bg(p.surface_container_high)
                .border_1()
                .border_color(p.outline_variant)
                .text_color(p.on_surface)
                .rounded(px(12.0))
                .shadow(elevation_shadow(p, 2))
                .child(menu),
        )
        .into_any_element()
}

/// Libadwaita `AdwToast` floating pill notification.
pub fn snackbar(text: SharedString, p: &GtkPalette, progress: f32) -> AnyElement {
    let t = progress.clamp(0.0, 1.0);
    div()
        .absolute()
        .left_0()
        .right_0()
        .bottom(px(80.0 - (1.0 - t) * 16.0))
        .flex()
        .justify_center()
        .px(px(16.0))
        .opacity(t)
        .child(
            div()
                .max_w(px(520.0))
                .px(px(18.0))
                .py(px(10.0))
                .rounded_full()
                .bg(inverse_surface(p))
                .text_color(inverse_on_surface(p))
                .shadow(elevation_shadow(p, 3))
                .child(ty::body_medium(text)),
        )
        .into_any_element()
}

// ============================================================================
// Misc
// ============================================================================

/// Libadwaita `AdwStatusPage` empty-state placeholder.
pub fn empty_state(
    icon: &'static str,
    title: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
    action: Option<(SharedString, Message)>,
    p: &GtkPalette,
    cx: &Context<ZaloApp>,
) -> Div {
    let icon_well = div()
        .size(px(64.0))
        .rounded_full()
        .bg(p.surface_container_high)
        .flex()
        .items_center()
        .justify_center()
        .child(svg_icon(icon, 30.0, p.on_surface_variant));
    let mut c = col()
        .w_full()
        .items_center()
        .gap(px(8.0))
        .pt(px(80.0))
        .child(icon_well)
        .child(div().h(px(4.0)))
        .child(ty::title_large(title).text_color(p.on_surface))
        .child(
            ty::body_medium(subtitle)
                .text_color(p.on_surface_variant)
                .text_center()
                .px(px(32.0)),
        );
    if let Some((label, message)) = action {
        c = c.child(button("empty-action", label, ButtonKind::Tonal, p, message, cx));
    }
    c
}
