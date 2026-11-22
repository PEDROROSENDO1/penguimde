use iced::Color;

/// Linear interpolation between `a` and `b` by `t` (clamped to `0.0..=1.0`).
#[inline]
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    a + (b - a) * t
}

/// Scales the alpha channel of a [`Color`] by `factor` (clamped to `0.0..=1.0`).
#[inline]
pub fn scale_alpha(color: Color, factor: f32) -> Color {
    Color {
        a: (color.a * factor.clamp(0.0, 1.0)).clamp(0.0, 1.0),
        ..color
    }
}

/// Smooth cubic deceleration (`1 - (1 - t)^3`).
#[inline]
pub fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// Smooth cubic acceleration (`t^3`).
#[inline]
pub fn ease_in_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t.powi(3)
}

/// Silky quartic deceleration (`1 - (1 - t)^4`), ideal for macOS-like overlays.
#[inline]
pub fn ease_out_quart(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(4)
}

/// Symmetric cubic ease-in-out S-curve.
#[inline]
pub fn ease_in_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

/// Gentle overshoot easing for playful micro-interactions.
#[inline]
pub fn ease_out_back(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    const C1: f32 = 1.35;
    const C3: f32 = C1 + 1.0;
    1.0 + C3 * (t - 1.0).powi(3) + C1 * (t - 1.0).powi(2)
}

/// Hermite smoothstep interpolation (`3t^2 - 2t^3`) over `[edge0, edge1]`.
#[inline]
pub fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    if (edge1 - edge0).abs() < 1e-6 {
        return if x >= edge1 { 1.0 } else { 0.0 };
    }
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Computes a staggered local progress (`0.0..=1.0`) for an item with normalized `phase` (`0.0..=1.0`)
/// within an overall transition `progress`, guaranteeing all items complete cleanly at `1.0`.
#[inline]
pub fn stagger_progress(progress: f32, phase: f32, max_delay: f32) -> f32 {
    let spread = max_delay.clamp(0.0, 0.75);
    let delay = phase.clamp(0.0, 1.0) * spread;
    let span = (1.0 - spread).max(0.05);
    ((progress - delay) / span).clamp(0.0, 1.0)
}

/// Damped spring integrator for fluid, non-linear UI motion.
#[derive(Debug, Clone, Copy)]
pub struct SpringValue {
    pub value: f32,
    pub target: f32,
    pub velocity: f32,
    pub stiffness: f32,
    pub damping: f32,
}

impl SpringValue {
    pub const fn new(initial: f32, stiffness: f32, damping: f32) -> Self {
        Self {
            value: initial,
            target: initial,
            velocity: 0.0,
            stiffness,
            damping,
        }
    }

    /// Snappy, responsive spring with minimal overshoot (dock reveal, hover lift).
    pub const fn snappy(initial: f32) -> Self {
        Self::new(initial, 360.0, 32.0)
    }

    /// Smooth, gentle spring (workspace carousel, telemetry gauges, page pills).
    pub const fn gentle(initial: f32) -> Self {
        Self::new(initial, 220.0, 26.0)
    }

    #[inline]
    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    #[inline]
    pub fn snap_to(&mut self, value: f32) {
        self.value = value;
        self.target = value;
        self.velocity = 0.0;
    }

    #[inline]
    pub fn is_active(&self) -> bool {
        (self.value - self.target).abs() > 0.001 || self.velocity.abs() > 0.005
    }

    /// Advances the spring simulation by `dt` seconds using fixed sub-steps for stability.
    /// Returns `true` if the spring is still moving.
    pub fn step(&mut self, dt: f32) -> bool {
        if !self.is_active() {
            self.value = self.target;
            self.velocity = 0.0;
            return false;
        }
        let mut remaining = dt.clamp(0.0, 0.05);
        while remaining > 0.0 {
            let h = remaining.min(0.008);
            let force = -self.stiffness * (self.value - self.target);
            let accel = force - self.damping * self.velocity;
            self.velocity += accel * h;
            self.value += self.velocity * h;
            remaining -= h;
        }
        if !self.is_active() {
            self.value = self.target;
            self.velocity = 0.0;
            false
        } else {
            true
        }
    }
}

/// Dual-phase physical spring transition (`0.0 <-> 1.0`) for Apple-grade overlay motion.
///
/// Uses independent entrance and exit `(stiffness, damping)` constants while preserving
/// exact position and velocity across mid-flight reversals (C1 continuity — zero snaps).
#[derive(Debug, Clone, Copy)]
pub struct SpringTransition {
    pub value: f32,
    pub target: f32,
    pub velocity: f32,
    pub stiffness_in: f32,
    pub damping_in: f32,
    pub stiffness_out: f32,
    pub damping_out: f32,
}

impl SpringTransition {
    pub const fn new(
        stiffness_in: f32,
        damping_in: f32,
        stiffness_out: f32,
        damping_out: f32,
    ) -> Self {
        Self {
            value: 0.0,
            target: 0.0,
            velocity: 0.0,
            stiffness_in,
            damping_in,
            stiffness_out,
            damping_out,
        }
    }

    /// Apple Launchpad preset: fluid, tactile ~310ms entrance (`ζ ≈ 0.97`) and brisk
    /// critically-damped ~180ms exit (`ζ = 1.00`, zero overshoot).
    pub const fn launchpad() -> Self {
        Self::new(310.0, 34.0, 480.0, 43.8)
    }

    #[inline]
    pub fn open(&mut self) {
        self.target = 1.0;
    }

    #[inline]
    pub fn close(&mut self) {
        self.target = 0.0;
    }

    /// Updates the exit spring profile (e.g., snappier dive-out when launching an app).
    #[inline]
    pub fn set_exit_profile(&mut self, stiffness: f32, damping: f32) {
        self.stiffness_out = stiffness;
        self.damping_out = damping;
    }

    #[inline]
    pub fn reset(&mut self, val: f32) {
        let v = val.clamp(0.0, 1.0);
        self.value = v;
        self.target = v;
        self.velocity = 0.0;
    }

    #[inline]
    pub fn clamped(&self) -> f32 {
        self.value.clamp(0.0, 1.0)
    }

    #[inline]
    pub fn is_active(&self) -> bool {
        let pos_eps = if self.target >= 0.5 { 0.0005 } else { 0.001 };
        let vel_eps = if self.target >= 0.5 { 0.002 } else { 0.004 };
        (self.value - self.target).abs() > pos_eps || self.velocity.abs() > vel_eps
    }

    /// Advances the spring simulation by `dt` seconds with fixed `<= 4ms` sub-steps
    /// for frame-rate-independent stability across 60Hz, 120Hz, 144Hz, and 240Hz displays.
    pub fn step(&mut self, dt: f32) -> bool {
        if !self.is_active() {
            self.value = self.target;
            self.velocity = 0.0;
            return false;
        }
        let (stiffness, damping) = if self.target >= 0.5 {
            (self.stiffness_in, self.damping_in)
        } else {
            (self.stiffness_out, self.damping_out)
        };
        let mut remaining = dt.clamp(0.0, 0.05);
        while remaining > 0.0 {
            let h = remaining.min(0.004);
            let force = -stiffness * (self.value - self.target);
            let accel = force - damping * self.velocity;
            self.velocity += accel * h;
            self.value += self.velocity * h;
            remaining -= h;
        }
        if !self.is_active() {
            self.value = self.target;
            self.velocity = 0.0;
            false
        } else {
            true
        }
    }
}

/// Reversible progress tween (`0.0..=1.0`) for overlay open/close transitions.
#[derive(Debug, Clone, Copy)]
pub struct Tween {
    pub progress: f32,
    pub target: f32,
    pub duration_in: f32,
    pub duration_out: f32,
}

impl Tween {
    pub const fn new(duration_in: f32, duration_out: f32) -> Self {
        Self {
            progress: 0.0,
            target: 0.0,
            duration_in,
            duration_out,
        }
    }

    #[inline]
    pub fn open(&mut self) {
        self.target = 1.0;
    }

    #[inline]
    pub fn close(&mut self) {
        self.target = 0.0;
    }

    #[inline]
    pub fn reset(&mut self, val: f32) {
        let v = val.clamp(0.0, 1.0);
        self.progress = v;
        self.target = v;
    }

    #[inline]
    pub fn is_active(&self) -> bool {
        (self.progress - self.target).abs() > 0.0005
    }

    /// Advances the tween by `dt` seconds. Returns `true` if still animating.
    pub fn step(&mut self, dt: f32) -> bool {
        let dt = dt.clamp(0.0, 0.05);
        if self.target > self.progress {
            let dur = self.duration_in.max(0.01);
            self.progress = (self.progress + dt / dur).min(self.target);
        } else if self.target < self.progress {
            let dur = self.duration_out.max(0.01);
            self.progress = (self.progress - dt / dur).max(self.target);
        }
        self.is_active()
    }

    /// Returns the eased progress in `0.0..=1.0` appropriate for the current direction.
    #[inline]
    pub fn eased(&self) -> f32 {
        if self.target >= 0.5 {
            ease_out_quart(self.progress)
        } else {
            // Symmetric S-curve avoids the abrupt 3x initial drop caused by reversing ease_in_cubic.
            ease_in_out_cubic(self.progress)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_converges_to_target() {
        let mut s = SpringValue::snappy(0.0);
        s.set_target(1.0);
        for _ in 0..120 {
            s.step(1.0 / 60.0);
        }
        assert!(!s.is_active());
        assert!((s.value - 1.0).abs() < 0.001);
    }

    #[test]
    fn spring_transition_opens_closes_and_reverses_continuously() {
        let mut st = SpringTransition::launchpad();
        st.open();
        for _ in 0..8 {
            st.step(1.0 / 60.0);
        }
        let mid_val = st.value;
        let mid_vel = st.velocity;
        assert!(mid_val > 0.3 && mid_val < 0.95);
        assert!(mid_vel > 0.0);

        // Reversal preserves value and velocity (C1 continuity) without snapping.
        st.close();
        assert_eq!(st.value, mid_val);
        assert_eq!(st.velocity, mid_vel);
        assert!(st.step(1.0 / 60.0));

        for _ in 0..90 {
            st.step(1.0 / 60.0);
        }
        assert!(!st.is_active());
        assert_eq!(st.value, 0.0);
    }

    #[test]
    fn tween_opens_and_reverses_smoothly() {
        let mut t = Tween::new(0.2, 0.1);
        t.open();
        assert!(t.step(0.05));
        assert!(t.step(0.05));
        let mid = t.progress;
        assert!(mid > 0.45 && mid < 0.55);

        t.close();
        assert!(t.step(0.025));
        assert!(t.progress < mid);

        for _ in 0..10 {
            t.step(0.02);
        }
        assert!(!t.is_active());
        assert_eq!(t.progress, 0.0);
    }

    #[test]
    fn easing_endpoints_match() {
        assert_eq!(ease_out_cubic(0.0), 0.0);
        assert_eq!(ease_out_cubic(1.0), 1.0);
        assert_eq!(ease_out_quart(0.0), 0.0);
        assert_eq!(ease_out_quart(1.0), 1.0);
        assert_eq!(ease_in_cubic(0.0), 0.0);
        assert_eq!(ease_in_cubic(1.0), 1.0);
        assert_eq!(smoothstep(0.0, 1.0, 0.0), 0.0);
        assert_eq!(smoothstep(0.0, 1.0, 1.0), 1.0);
        assert_eq!(stagger_progress(0.0, 0.5, 0.2), 0.0);
        assert_eq!(stagger_progress(1.0, 1.0, 0.2), 1.0);
    }
}
