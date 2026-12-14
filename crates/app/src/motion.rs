//! Springs: the only animation primitive the panel uses for anything a user
//! touches.
//!
//! A spring has no fixed duration. It is described by its *response* (roughly
//! the seconds it takes to reach the target) and its *damping ratio* (1.0 is
//! critically damped: no overshoot). Because each step starts from the current
//! value and velocity, a new target mid-flight simply redirects the motion:
//! every animation is interruptible, with no jump and no velocity seam.

use std::f32::consts::TAU;

/// Largest integration step; smaller steps keep stiff springs stable.
const MAX_STEP: f32 = 1.0 / 240.0;
/// Close enough to the target to stop and snap.
const EPSILON: f32 = 0.001;

/// One animated value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spring {
    /// Current (on-screen) value.
    pub value: f32,
    /// Current velocity, units per second.
    pub velocity: f32,
}

impl Spring {
    /// A spring at rest at `value`.
    pub fn at(value: f32) -> Self {
        Self {
            value,
            velocity: 0.0,
        }
    }

    /// Advances by `dt` seconds towards `target`. Returns true while moving.
    pub fn step(&mut self, target: f32, dt: f32, response: f32, damping: f32) -> bool {
        let stiffness = (TAU / response.max(0.01)).powi(2);
        let friction = 4.0 * std::f32::consts::PI * damping / response.max(0.01);
        let scale = (target - self.value).abs().max(1.0);
        let mut remaining = dt.clamp(0.0, 0.1);
        while remaining > 0.0 {
            let h = remaining.min(MAX_STEP);
            let force = stiffness * (target - self.value) - friction * self.velocity;
            self.velocity += force * h;
            self.value += self.velocity * h;
            remaining -= h;
        }
        let settled = (target - self.value).abs() < EPSILON * scale
            && self.velocity.abs() < EPSILON * scale * 10.0;
        if settled {
            *self = Self::at(target);
        }
        !settled
    }
}

/// Animates the value stored under `id` towards `target` and returns the value
/// to draw this frame. With motion turned off it jumps straight to the target.
pub fn animate(
    ctx: &egui::Context,
    id: egui::Id,
    target: f32,
    response: f32,
    enabled: bool,
) -> f32 {
    let dt = ctx.input(|i| i.stable_dt);
    let (value, moving) = ctx.data_mut(|data| {
        let spring = data.get_temp_mut_or_insert_with(id, || Spring::at(target));
        if !enabled {
            *spring = Spring::at(target);
            return (target, false);
        }
        let moving = spring.step(target, dt, response, 1.0);
        (spring.value, moving)
    });
    if moving {
        ctx.request_repaint();
    }
    value
}

/// Places the spring under `id` at `value`, e.g. so the next `animate` call
/// animates in from it.
pub fn reset(ctx: &egui::Context, id: egui::Id, value: f32) {
    ctx.data_mut(|data| data.insert_temp(id, Spring::at(value)));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(spring: &mut Spring, target: f32, response: f32, damping: f32, secs: f32) -> f32 {
        let mut peak = spring.value;
        let mut t = 0.0;
        while t < secs {
            spring.step(target, 1.0 / 60.0, response, damping);
            peak = peak.max(spring.value);
            t += 1.0 / 60.0;
        }
        peak
    }

    #[test]
    fn critically_damped_spring_settles_without_overshoot() {
        let mut spring = Spring::at(0.0);
        let peak = run(&mut spring, 100.0, 0.3, 1.0, 1.5);
        assert!(peak <= 100.0 + 1e-3, "overshot to {peak}");
        assert_eq!(spring, Spring::at(100.0));
    }

    #[test]
    fn response_sets_the_pace() {
        let mut fast = Spring::at(0.0);
        let mut slow = Spring::at(0.0);
        run(&mut fast, 1.0, 0.2, 1.0, 0.15);
        run(&mut slow, 1.0, 0.6, 1.0, 0.15);
        assert!(fast.value > slow.value);
        assert!(
            fast.value > 0.5,
            "a 0.2s spring is mostly there after 0.15s"
        );
    }

    #[test]
    fn retargeting_mid_flight_keeps_position_and_velocity() {
        let mut spring = Spring::at(0.0);
        run(&mut spring, 100.0, 0.3, 1.0, 0.1);
        let (value, velocity) = (spring.value, spring.velocity);
        assert!(velocity > 0.0);
        // Interrupt: head back to 0. The next frame continues from where it was.
        spring.step(0.0, 1.0 / 240.0, 0.3, 1.0);
        assert!((spring.value - value).abs() < velocity / 100.0);
        assert!(spring.velocity < velocity, "decelerating, not jumping");
    }

    #[test]
    fn underdamped_spring_overshoots() {
        let mut spring = Spring::at(0.0);
        let peak = run(&mut spring, 1.0, 0.3, 0.6, 1.0);
        assert!(peak > 1.01);
    }
}
