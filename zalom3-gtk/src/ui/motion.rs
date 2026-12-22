//! GTK4 / Libadwaita motion profile on GPUI.
//!
//! Uses restrained, critically damped transitions modeled after Libadwaita (`adw_ease_out_cubic`
//! and short 150–250ms durations) without bouncy overshoot. "Reduced motion" sets GPUI's
//! `reduce_motion`, snapping transitions immediately to their end state.

use std::time::Duration;

use gpui_kit::base::motion::{Presence, PresencePhase, PresenceSample, Transition};
use gpui_kit::{
    px, AnimationExt as _, App, ElementId, IntoElement, SpringAnimation, SpringConfig, Styled, Window,
};

/// A critically damped spring configured from `(damping_ratio, stiffness)`.
pub fn gtk_spring(damping_ratio: f32, stiffness: f32) -> SpringConfig {
    let dr = damping_ratio.max(0.95);
    SpringConfig::new(stiffness, 2.0 * dr * stiffness.sqrt(), 1.0)
}

/// The active GTK4 / Libadwaita motion scheme.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Motion {
    /// Reduced motion: GPUI finishes every animation immediately.
    pub reduced: bool,
}

impl Motion {
    pub fn fast_spatial(&self) -> SpringConfig {
        gtk_spring(1.0, 1800.0)
    }

    pub fn spatial(&self) -> SpringConfig {
        gtk_spring(1.0, 1000.0)
    }

    pub fn slow_spatial(&self) -> SpringConfig {
        gtk_spring(1.0, 520.0)
    }

    pub fn fast_effects(&self) -> SpringConfig {
        gtk_spring(1.0, 3200.0)
    }

    pub fn effects(&self) -> SpringConfig {
        gtk_spring(1.0, 1800.0)
    }

    pub fn slow_effects(&self) -> SpringConfig {
        gtk_spring(1.0, 900.0)
    }
}

// ============================================================================
// Easing curves (GTK4 / Libadwaita durations & cubic-bezier easing)
// ============================================================================

/// Cubic bezier easing `(x1, y1, x2, y2)`, like CSS `cubic-bezier()`.
pub fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32) -> impl Fn(f32) -> f32 + Clone {
    move |t: f32| {
        let t = t.clamp(0.0, 1.0);
        let bez = |a: f32, b: f32, s: f32| {
            let inv = 1.0 - s;
            3.0 * inv * inv * s * a + 3.0 * inv * s * s * b + s * s * s
        };
        let dbez = |a: f32, b: f32, s: f32| {
            let inv = 1.0 - s;
            3.0 * inv * inv * a + 6.0 * inv * s * (b - a) + 3.0 * s * s * (1.0 - b)
        };
        let mut s = t;
        for _ in 0..6 {
            let x = bez(x1, x2, s) - t;
            let d = dbez(x1, x2, s);
            if d.abs() < 1e-5 {
                break;
            }
            s = (s - x / d).clamp(0.0, 1.0);
        }
        bez(y1, y2, s)
    }
}

/// Adwaita ease-out cubic curve used for dialogs, popovers, and view transitions.
pub fn emphasized() -> impl Fn(f32) -> f32 + Clone {
    cubic_bezier(0.25, 0.46, 0.45, 0.94)
}

/// Adwaita decelerate curve for entering surfaces.
pub fn emphasized_decelerate() -> impl Fn(f32) -> f32 + Clone {
    cubic_bezier(0.0, 0.0, 0.2, 1.0)
}

/// Standard GTK utility easing.
pub fn standard() -> impl Fn(f32) -> f32 + Clone {
    cubic_bezier(0.25, 0.1, 0.25, 1.0)
}

/// GTK4 / Libadwaita duration tokens.
pub mod duration {
    use std::time::Duration;
    pub const SHORT2: Duration = Duration::from_millis(80);
    pub const SHORT4: Duration = Duration::from_millis(150);
    pub const MEDIUM2: Duration = Duration::from_millis(200);
    pub const MEDIUM4: Duration = Duration::from_millis(250);
    pub const LONG2: Duration = Duration::from_millis(320);
}

// ============================================================================
// Mount animations
// ============================================================================

/// How newly mounted content enters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Enter {
    /// Fade in only.
    Fade,
    /// Subtle fade and rise `dy` px into place.
    Rise(f32),
    /// Subtle fade and horizontal slide from `dx` px (navigation push/pop).
    Slide(f32),
}

/// Plays `kind` once when `element` first mounts under `id`.
pub fn enter<E>(element: E, id: impl Into<ElementId>, kind: Enter, motion: Motion) -> impl IntoElement
where
    E: IntoElement + Styled + 'static,
{
    let spring = match kind {
        Enter::Fade => motion.effects(),
        _ => motion.spatial(),
    };
    element.with_spring(
        id,
        SpringAnimation::new(spring).to(1.0_f32).from(0.0_f32),
        move |el, t: f32| {
            let opacity = t.clamp(0.0, 1.0);
            match kind {
                Enter::Fade => el.opacity(opacity),
                Enter::Rise(dy) => el.opacity(opacity).relative().top(px((1.0 - t) * dy * 0.6)),
                Enter::Slide(dx) => el.opacity(opacity).relative().left(px((1.0 - t) * dx * 0.6)),
            }
        },
    )
}

/// Animates a numeric style value smoothly toward `target`.
pub fn spring_value<E>(
    element: E,
    id: impl Into<ElementId>,
    target: f32,
    spring: SpringConfig,
    apply: impl FnOnce(E, f32) -> E + 'static,
) -> impl IntoElement
where
    E: IntoElement + 'static,
{
    element.with_spring(id, SpringAnimation::new(spring).to(target), apply)
}

// ============================================================================
// Enter / exit presence
// ============================================================================

/// Progress of an overlay or disclosure entering (0->1) and exiting (1->0).
pub fn presence(
    id: impl Into<SharedId>,
    present: bool,
    duration: Duration,
    window: &mut Window,
    cx: &mut App,
) -> PresenceSample {
    Presence::new(id.into().0, present)
        .transition(Transition::new(duration).ease(emphasized()))
        .sample(window, cx)
}

/// Whether a presence sample is exiting.
pub fn is_exiting(sample: &PresenceSample) -> bool {
    matches!(sample.phase, PresencePhase::Exiting)
}

/// A presence id (any string).
pub struct SharedId(pub gpui_kit::SharedString);

impl From<&'static str> for SharedId {
    fn from(s: &'static str) -> Self {
        Self(s.into())
    }
}

impl From<String> for SharedId {
    fn from(s: String) -> Self {
        Self(s.into())
    }
}

impl From<gpui_kit::SharedString> for SharedId {
    fn from(s: gpui_kit::SharedString) -> Self {
        Self(s)
    }
}
