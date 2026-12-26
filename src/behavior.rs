use crate::config::{CharacterPreset, SpeedPreset};
use crate::doro_model::DoroPose;
use crate::math::{lerp, smoothstep, wrap_angle, Vec2};
use std::f32::consts::{PI, TAU};

const SLEEP_IDLE_SECONDS: f32 = 10.0;
const PUNCH_LEFT_DUR: f32 = 0.28;
const PUNCH_RIGHT_DUR: f32 = 0.50;
const SPIN_SPEED: f32 = 15.; // radians / second
const SPIN_ACCEL: f32 = 110.;
const SPIN_LAND: f32 = 0.16;
const DIZZY_DUR: f32 = 2.20;
const WAKE_POP_DUR: f32 = 0.24;
const TYPING_STRIKE_DUR: f32 = 0.12;

#[derive(Clone, Copy, Debug)]
pub enum ScenePose {
    Single(DoroPose),
}

/// Crisp 2-state discrete Bongo-Cat snap (`1.0` while slapping down, `0.0` raised ready)
/// so pixel-art quantization grids never shimmer across intermediate subpixel frames!
#[inline]
fn strike_wave(timer: f32) -> f32 {
    if timer > 0.015 {
        1.0
    } else {
        0.0
    }
}

/// Detects rapid left-right mouse shakes from Raw Input relative X deltas (`lLastX`)
/// without needing any global Windows hooks.
#[derive(Debug, Clone)]
pub struct ShakeDetector {
    last_sign: i8,
    accum_dx: i32,
    pending_dx: i32,
    pending_dy: i32,
    last_sample: f32,
    reversals: [f32; 4],
    last_trigger_time: f32,
}

impl ShakeDetector {
    pub fn new() -> Self {
        Self {
            last_sign: 0,
            accum_dx: 0,
            pending_dx: 0,
            pending_dy: 0,
            last_sample: -10.,
            reversals: [-10.; 4],
            last_trigger_time: -10.0,
        }
    }

    /// Feed a raw relative mouse delta `(dx, dy)` at timestamp `now_sec`.
    /// Returns `true` when rapid horizontal back-and-forth shaking is detected.
    pub fn push_delta(&mut self, dx: i32, dy: i32, now_sec: f32) -> bool {
        // Aggregate signed counts before applying jitter and slope thresholds.
        if now_sec - self.last_sample > 0.12 {
            self.pending_dx = 0;
            self.pending_dy = 0;
            self.accum_dx = 0;
        }
        self.last_sample = now_sec;
        self.pending_dx = self.pending_dx.saturating_add(dx);
        self.pending_dy = self.pending_dy.saturating_add(dy);
        if self.pending_dx.unsigned_abs() < 4 && self.pending_dy.unsigned_abs() < 16 {
            return false;
        }
        let dx = std::mem::take(&mut self.pending_dx) as i64;
        let dy = std::mem::take(&mut self.pending_dy) as i64;
        if dx.abs() < 4 || dy.abs() > dx.abs()*2+12 { return false; }
        let sign = dx.signum() as i8;
        if self.last_sign == sign {
            self.accum_dx = self.accum_dx.saturating_add(dx as i32);
            return false;
        }
        self.last_sign = sign;
        let stroke = std::mem::replace(&mut self.accum_dx, dx as i32);
        if stroke.unsigned_abs() < 38 { return false; }
        self.reversals.rotate_left(1);
        self.reversals[3] = now_sec;
        if now_sec-self.reversals[0] <= 0.5 && now_sec-self.last_trigger_time >= 1.25 {
            self.reversals.fill(-10.);
            self.last_trigger_time = now_sec;
            return true;
        }
        false
    }
}

fn smooth_limit(relative: f32, step: f32) -> f32 {
    if relative*step <= 0. { return 1.; }
    ((LIMIT-relative.abs()) / (9.*PI/180.)).clamp(0.,1.)
}

const STEP: f32 = 1. / 240.;
const LIMIT: f32 = 38. * PI / 180.;

// Normalized time from ground contact. Keep both ends at rest.
fn landing(t: f32, depth: f32, rebound: f32) -> f32 {
    let release = smoothstep(0.30,0.70,t);
    depth * (release-smoothstep(0.,0.30,t)) + rebound * (release-smoothstep(0.70,1.,t))
}

#[derive(Default)]
struct Spring {
    velocity: f32,
    turn: f32,
}

impl Spring {
    fn advance(&mut self, yaw: f32, target: f32, omega: f32, damping: f32, hint: f32) -> f32 {
        let mut error = wrap_angle(target-yaw);
        if error.abs() > 150f32.to_radians() {
            if self.turn == 0. {
                self.turn = if hint != 0. { hint } else { error.signum() };
            }
            if error.signum() != self.turn { error += self.turn*TAU; }
        } else {
            self.turn = 0.;
        }
        self.velocity += STEP * (omega*omega*error - 2.*damping*omega*self.velocity);
        // Settle at the first crossing. The underdamped head otherwise
        // overshoots a completed reversal and briefly turns backwards.
        let step = self.velocity*STEP;
        if error.abs() < 0.001 || (step*error > 0. && step.abs() >= error.abs()) {
            self.velocity = 0.;
            if error.abs() < 0.001 { yaw } else { target }
        } else {
            wrap_angle(yaw+step)
        }
    }
}

pub struct DoroController {
    /// Current screen position of Doro's ground anchor (center between feet).
    pub pos: Vec2,
    pub vel: Vec2,
    pub last_cursor: Vec2,
    pub last_move_dir: Vec2,
    pub body_yaw: f32,
    pub head_yaw: f32,
    body: Spring,
    head: Spring,
    heading: f32,
    gaze: f32,
    trail_dir: Vec2,
    remainder: f64,
    last_pose: DoroPose,
    settled: bool,
    pub walk_phase: f32,
    pub speed_norm: f32,
    pub idle_time: f32,
    pub stationary_time: f32,
    pub blink_timer: f32,
    pub next_blink_interval: f32,
    pub ribbon_sway: f32,
    pub pitch_lean: f32,
    initialized: bool,

    // Interactive reaction timers & states
    punch_left_timer: f32,
    punch_right_timer: f32,
    cheer_dir: f32,
    cheer_from: DoroPose,
    wheel_remainder: i32,
    spin_remaining: f32,
    spin_vel: f32,
    spin_hop_energy: f32,
    squash_impulse: f32,
    dizzy_timer: f32,
    dizzy_dir: f32,
    dizzy_phase: f32,
    sleep_factor: f32,
    sleep_z_phase: f32,
    forced_sleep: bool,
    forced_sleep_grace: f32,
    wake_pop_timer: f32,
    shake_detector: ShakeDetector,

    // Drag pendulum state (R4)
    left_pressed: bool,
    press_origin: Vec2,
    press_time: f32,
    is_dragging: bool,
    drag_blend: f32,
    drag_demo_timer: f32,
    drag_prev_cursor: Vec2,
    drag_vel: Vec2,
    pendulum_theta: f32,
    pendulum_vel: f32,
    dangle_phase: f32,

    // Bongo Typing reaction state (v4.1)
    typing_hold_timer: f32,
    typing_blend: f32,
    typing_next_right: bool,
    typing_pulse_count: u32,
    typing_left_timer: f32,
    typing_right_timer: f32,
    typing_energy: f32,
    typing_demo_timer: f32,
    typing_demo_interval: f32,
}

impl DoroController {
    pub fn new() -> Self {
        Self {
            pos: Vec2::new(300.0, 300.0),
            vel: Vec2::default(),
            last_cursor: Vec2::new(300.0, 300.0),
            last_move_dir: Vec2::new(0.0, 1.0),
            body_yaw: 0.,
            head_yaw: 0.,
            body: Spring::default(),
            head: Spring::default(),
            heading: 0.,
            gaze: 0.,
            trail_dir: Vec2::new(0.,1.),
            remainder: 0.,
            last_pose: DoroPose::default(),
            settled: false,
            walk_phase: 0.0,
            speed_norm: 0.0,
            idle_time: 0.0,
            stationary_time: 0.0,
            blink_timer: 0.0,
            next_blink_interval: 3.4,
            ribbon_sway: 0.0,
            pitch_lean: 0.0,
            initialized: false,
            punch_left_timer: 0.0,
            punch_right_timer: 0.0,
            cheer_dir: -1.,
            cheer_from: DoroPose::default(),
            wheel_remainder: 0,
            spin_remaining: 0.,
            spin_vel: 0.,
            spin_hop_energy: 0.,
            squash_impulse: 0.,
            dizzy_timer: 0.0,
            dizzy_dir: 1.0,
            dizzy_phase: 0.0,
            sleep_factor: 0.0,
            sleep_z_phase: 0.0,
            forced_sleep: false,
            forced_sleep_grace: 0.0,
            wake_pop_timer: 0.0,
            shake_detector: ShakeDetector::new(),
            left_pressed: false,
            press_origin: Vec2::default(),
            press_time: 0.0,
            is_dragging: false,
            drag_blend: 0.0,
            drag_demo_timer: 0.0,
            drag_prev_cursor: Vec2::new(300.0, 300.0),
            drag_vel: Vec2::default(),
            pendulum_theta: 0.0,
            pendulum_vel: 0.0,
            dangle_phase: 0.0,
            typing_hold_timer: 0.0,
            typing_blend: 0.0,
            typing_next_right: false,
            typing_pulse_count: 0,
            typing_left_timer: 0.0,
            typing_right_timer: 0.0,
            typing_energy: 0.0,
            typing_demo_timer: 0.0,
            typing_demo_interval: 0.0,
        }
    }

    pub fn snap_to_cursor(&mut self, cursor: Vec2, hide_cursor: bool, scale: f32) {
        let offset = self.compute_target_offset(CharacterPreset::Doro, hide_cursor, scale);
        self.pos = cursor.add(offset);
        self.last_cursor = cursor;
        self.drag_prev_cursor = cursor;
        self.vel = Vec2::default();
        self.initialized = true;
    }

    /// Wake up from sleep with a cute little pop bounce.
    fn wake_up_if_sleeping(&mut self) {
        if self.sleep_factor > 0.25 || self.forced_sleep {
            self.wake_pop_timer = WAKE_POP_DUR;
        }
        self.forced_sleep = false;
        self.forced_sleep_grace = 0.0;
        self.stationary_time = 0.0;
    }

    /// Left click: quick left-front paw tap + tiny body bounce!
    pub fn trigger_left_click(&mut self) {
        self.wake_up_if_sleeping();
        if self.dizzy_timer <= 0.0 {
            self.punch_left_timer = PUNCH_LEFT_DUR;
        }
    }

    /// Raw Input left button down: fires instant boop AND arms drag promotion latch.
    pub fn on_left_button_down(&mut self, cursor: Vec2) {
        self.trigger_left_click();
        self.left_pressed = true;
        self.press_origin = cursor;
        self.press_time = 0.0;
        self.drag_prev_cursor = cursor;
        self.drag_vel = Vec2::default();
    }

    /// Raw Input left button up (or GetAsyncKeyState stuck-button failsafe).
    pub fn on_left_button_up(&mut self) {
        self.left_pressed = false;
        if self.is_dragging {
            self.is_dragging = false;
            self.squash_impulse = SPIN_LAND;
            self.shake_detector = ShakeDetector::new();
        }
    }

    #[inline]
    pub fn is_left_latched(&self) -> bool {
        self.left_pressed || self.is_dragging
    }

    /// Tray motion test: playful dangling pendulum demo!
    pub fn trigger_drag_demo(&mut self) {
        self.wake_up_if_sleeping();
        self.cancel_typing();
        self.dizzy_timer = 0.0;
        self.cancel_spin();
        self.punch_left_timer = 0.0;
        self.punch_right_timer = 0.0;
        self.drag_demo_timer = 1.65;
        self.pendulum_vel = 3.2;
    }

    /// Keyless typing pulse from `GetLastInputInfo` set-difference or demo cadence.
    pub fn trigger_typing_pulse(&mut self) {
        if self.dizzy_timer > 0.0
            || self.is_dragging
            || self.drag_blend > 0.2
            || self.drag_demo_timer > 0.0
            || self.spinning()
        {
            return;
        }
        let was_typing = self.typing_hold_timer > 0.0;
        self.wake_up_if_sleeping();
        if !was_typing {
            // Snap cleanly into front-facing typing posture on first keystroke
            // so residual turn/boop/sleep springs NEVER cause pixel-grid shimmer!
            self.heading = 0.0;
            self.gaze = 0.0;
            self.body_yaw = 0.0;
            self.head_yaw = 0.0;
            self.body = Spring::default();
            self.head = Spring::default();
            self.speed_norm = 0.0;
            self.pitch_lean = 0.0;
            self.ribbon_sway = 0.0;
            self.sleep_factor = 0.0;
            self.wake_pop_timer = 0.0;
            self.punch_left_timer = 0.0;
            self.punch_right_timer = 0.0;
            self.squash_impulse = 0.0;
        }
        self.typing_hold_timer = self.typing_hold_timer.max(1.10);
        self.typing_pulse_count = self.typing_pulse_count.wrapping_add(1);
        if self.typing_next_right {
            self.typing_right_timer = TYPING_STRIKE_DUR;
            self.typing_left_timer = 0.0;
        } else {
            self.typing_left_timer = TYPING_STRIKE_DUR;
            self.typing_right_timer = 0.0;
        }
        self.typing_next_right = !self.typing_next_right;
        self.typing_energy = (self.typing_energy + 0.24).min(1.0);
    }

    /// Tray motion test: lively 1.85s burst of Bongo typing!
    pub fn trigger_typing_demo(&mut self) {
        self.wake_up_if_sleeping();
        self.dizzy_timer = 0.0;
        self.cancel_spin();
        self.drag_demo_timer = 0.0;
        self.punch_left_timer = 0.0;
        self.punch_right_timer = 0.0;
        self.typing_demo_timer = 1.85;
        self.typing_demo_interval = 0.0;
        self.typing_hold_timer = 1.85;
    }

    pub fn cancel_typing(&mut self) {
        self.typing_hold_timer = 0.0;
        self.typing_blend = 0.0;
        self.typing_left_timer = 0.0;
        self.typing_right_timer = 0.0;
        self.typing_energy = 0.0;
        self.typing_demo_timer = 0.0;
        self.typing_demo_interval = 0.0;
    }

    /// A repeated click eases down from the current cheer into the next crouch.
    pub fn trigger_right_click(&mut self) {
        self.wake_up_if_sleeping();
        if self.dizzy_timer <= 0.0 {
            self.cheer_from = if self.punch_right_timer > 0. && !self.spinning() {
                self.last_pose
            } else { DoroPose::default() };
            self.cheer_dir = -self.cheer_dir;
            self.punch_right_timer = PUNCH_RIGHT_DUR;
        }
    }

    /// Raw Input can deliver fractions of a notch or several in one packet.
    pub fn trigger_wheel(&mut self, wheel_delta: i16) {
        if self.dizzy_timer > 0. || wheel_delta == 0 { return; }
        self.wheel_remainder += i32::from(wheel_delta);
        let ticks = self.wheel_remainder / 120;
        self.wheel_remainder %= 120;
        if ticks == 0 { return; }
        self.wake_up_if_sleeping();
        // Only admit whole turns. Clamping a partial turn to 3*TAU would
        // change the displayed phase (-remaining modulo TAU) on overflow.
        let coast = self.spin_vel*self.spin_vel.abs() / (2.*SPIN_ACCEL);
        for _ in 0..ticks.abs().min(6) {
            let next = self.spin_remaining + ticks.signum() as f32 * TAU;
            // Reserve room for the current momentum when reversing at the cap.
            if next.abs().max((next-coast).abs()) > 3.*TAU { break; }
            self.spin_remaining = next;
        }
    }

    fn spinning(&self) -> bool {
        self.spin_remaining != 0. || self.spin_vel != 0.
    }

    fn cancel_spin(&mut self) {
        self.wheel_remainder = 0;
        self.spin_remaining = 0.;
        self.spin_vel = 0.;
        self.spin_hop_energy = 0.;
        self.squash_impulse = 0.;
    }

    fn advance_spin(&mut self) {
        let distance = self.spin_remaining.abs();
        let dv = SPIN_ACCEL * STEP;
        // Solve v*(v + dv)/(2*a) = distance for the discrete braking speed.
        let brake = (2.*SPIN_ACCEL*distance + 0.25*dv*dv).sqrt() - 0.5*dv;
        let target = self.spin_remaining.signum() * brake.min(SPIN_SPEED);
        self.spin_vel += (target-self.spin_vel).clamp(-dv,dv);
        let travel = self.spin_vel * STEP;
        // A cancelled turn can put the target inside our stopping distance.
        // Coast through it and return instead of landing at full speed.
        if self.spin_vel.abs() <= dv+1e-4 && travel.abs() >= distance-1e-6
            && travel*self.spin_remaining >= 0. {
            self.spin_remaining = 0.;
            self.spin_vel = 0.;
            self.spin_hop_energy = 0.;
            self.squash_impulse = SPIN_LAND;
        } else {
            self.spin_remaining = (self.spin_remaining-travel).clamp(-3.*TAU,3.*TAU);
            // Recharging mid-descent never moves the feet instantly to the apex.
            let energy = (brake.max(self.spin_vel.abs()) / SPIN_SPEED).min(1.);
            self.spin_hop_energy = (self.spin_hop_energy + STEP / 0.18).min(energy);
        }
    }

    /// Rapid mouse shake or tray motion test: dizzy `@ @` slump then spring back up!
    pub fn trigger_dizzy(&mut self) {
        self.wake_up_if_sleeping();
        self.cancel_typing();
        self.cancel_spin();
        self.drag_demo_timer = 0.0;
        self.punch_left_timer = 0.0;
        self.punch_right_timer = 0.0;
        self.dizzy_dir = if (self.idle_time * 3.1).sin() >= 0.0 {
            1.0
        } else {
            -1.0
        };
        self.dizzy_timer = DIZZY_DUR;
    }

    /// Tray motion test: immediately curl down and nap with floating `z` particles.
    pub fn trigger_sleep_demo(&mut self) {
        self.cancel_typing();
        self.dizzy_timer = 0.0;
        self.drag_demo_timer = 0.0;
        self.cancel_spin();
        self.punch_left_timer = 0.0;
        self.punch_right_timer = 0.0;
        self.forced_sleep = true;
        self.forced_sleep_grace = 0.85;
        self.stationary_time = SLEEP_IDLE_SECONDS + 1.0;
    }

    /// Feeds Raw Input relative mouse deltas to detect frantic horizontal shaking.
    pub fn on_raw_mouse_move(&mut self, dx: i32, dy: i32) {
        if self.left_pressed || self.is_dragging || self.drag_blend > 0.2 || self.drag_demo_timer > 0.0 {
            return;
        }
        if self.shake_detector.push_delta(dx, dy, self.idle_time) {
            self.trigger_dizzy();
        }
    }

    /// Returns true if an active reaction animation requires 60fps updates.
    pub fn has_active_reaction(&self) -> bool {
        self.punch_left_timer > 0.0
            || self.punch_right_timer > 0.0
            || self.spinning()
            || self.squash_impulse > 0.
            || self.dizzy_timer > 0.0
            || self.wake_pop_timer > 0.0
            || self.is_dragging
            || self.drag_demo_timer > 0.0
            || self.drag_blend > 0.01
            || self.typing_hold_timer > 0.0
            || self.typing_blend > 0.01
            || self.typing_demo_timer > 0.0
            || (self.sleep_factor > 0.01 && self.sleep_factor < 0.99)
    }

    fn compute_target_offset(&self, _character: CharacterPreset, hide_cursor: bool, scale: f32) -> Vec2 {
        if hide_cursor {
            Vec2::new(0.0, 10.0 * scale)
        } else {
            let factor = if scale < 1.0 {
                (0.42 + 0.58 * scale).max(0.55)
            } else {
                0.76 + 0.24 * scale
            };
            let trail = 31.0 * factor;
            Vec2::new(
                -self.last_move_dir.x * trail,
                -self.last_move_dir.y * trail,
            )
        }
    }

    /// Update physics & reaction animations and return current pose + whether Doro is settled/idle.
    pub fn update(
        &mut self,
        cursor: Vec2,
        dt: f32,
        speed_preset: SpeedPreset,
        hide_cursor: bool,
        scale: f32,
    ) -> (DoroPose, bool) {
        const QUANTUM: f64 = 1. / 240.;
        self.remainder += dt.clamp(0.,0.05) as f64;
        while self.remainder + 1e-10 >= QUANTUM {
            self.remainder -= QUANTUM;
            (self.last_pose, self.settled) =
                self.step(CharacterPreset::Doro, cursor, speed_preset, hide_cursor, scale);
        }
        (self.last_pose, self.settled)
    }

    /// Scene update returning the current pose and settled-idle flag.
    pub fn update_scene(
        &mut self,
        character: CharacterPreset,
        cursor: Vec2,
        dt: f32,
        speed_preset: SpeedPreset,
        hide_cursor: bool,
        scale: f32,
    ) -> (ScenePose, bool) {
        const QUANTUM: f64 = 1. / 240.;
        self.remainder += dt.clamp(0., 0.05) as f64;
        while self.remainder + 1e-10 >= QUANTUM {
            self.remainder -= QUANTUM;
            (self.last_pose, self.settled) =
                self.step(character, cursor, speed_preset, hide_cursor, scale);
        }
        (ScenePose::Single(self.last_pose), self.settled)
    }

    fn step(&mut self, character: CharacterPreset, cursor: Vec2, speed_preset: SpeedPreset,
            hide_cursor: bool, scale: f32) -> (DoroPose, bool) {
        let dt = STEP;
        if !self.initialized {
            self.snap_to_cursor(cursor, hide_cursor, scale);
        }

        if self.forced_sleep_grace > 0.0 {
            self.forced_sleep_grace = (self.forced_sleep_grace - dt).max(0.0);
        }

        // Drag promotion check: requires BOTH >=85ms hold AND >=8px movement (never triggers on motionless long-press!)
        if self.left_pressed && !self.is_dragging {
            self.press_time += dt;
            if self.press_time >= 0.085 && cursor.sub(self.press_origin).length() >= 8.0 * scale.max(0.75) {
                self.is_dragging = true;
                self.wake_up_if_sleeping();
                self.cancel_typing();
                self.dizzy_timer = 0.0;
                self.cancel_spin();
            }
        }
        if self.drag_demo_timer > 0.0 {
            self.drag_demo_timer = (self.drag_demo_timer - dt).max(0.0);
            if self.drag_demo_timer == 0.0 {
                self.squash_impulse = SPIN_LAND;
                self.shake_detector = ShakeDetector::new();
            }
        }
        let dragging = self.is_dragging || self.drag_demo_timer > 0.0;
        let drag_target = if dragging { 1.0 } else { 0.0 };
        self.drag_blend = lerp(self.drag_blend, drag_target, (dt * 16.0).clamp(0.0, 1.0));
        if self.drag_blend < 0.005 && !dragging {
            self.drag_blend = 0.0;
        }

        // Smoothed cursor acceleration -> damped pendulum dynamics while dangling!
        let raw_cursor_vel = cursor.sub(self.drag_prev_cursor).scale(1.0 / dt);
        self.drag_prev_cursor = cursor;
        let prev_drag_vel = self.drag_vel;
        self.drag_vel = self.drag_vel.add(raw_cursor_vel.sub(self.drag_vel).scale((dt * 24.0).clamp(0.0, 1.0)));
        if dragging || self.drag_blend > 0.01 {
            let mut accel_x = ((self.drag_vel.x - prev_drag_vel.x) / dt).clamp(-9000.0, 9000.0);
            if self.drag_demo_timer > 0.0 && !self.is_dragging {
                accel_x += (self.drag_demo_timer * 7.5).sin() * 1450.0;
            }
            let arm = 31.0 * scale.max(0.5);
            let theta_acc = -75.0 * self.pendulum_theta.sin()
                - (accel_x / arm) * self.pendulum_theta.cos()
                - 4.2 * self.pendulum_vel;
            self.pendulum_vel += theta_acc * dt;
            self.pendulum_theta = (self.pendulum_theta + self.pendulum_vel * dt).clamp(-0.38, 0.38);
            if self.pendulum_theta.abs() >= 0.379 {
                self.pendulum_vel *= 0.2;
            }
            self.dangle_phase = (self.dangle_phase + dt * TAU * 3.2).rem_euclid(TAU);
        } else {
            self.pendulum_theta = lerp(self.pendulum_theta, 0.0, (dt * 14.0).clamp(0.0, 1.0));
            self.pendulum_vel *= (1.0 - dt * 12.0).max(0.0);
        }

        let cursor_delta = cursor.sub(self.last_cursor);
        let cursor_move_len = cursor_delta.length();
        let wake_threshold = if self.forced_sleep && self.forced_sleep_grace > 0.0 {
            9999.0 // ignore tiny cursor jitter right after closing tray menu
        } else if self.forced_sleep {
            16.0
        } else {
            2.2
        };

        if dragging {
            self.last_cursor = cursor;
            self.stationary_time = 0.0;
            self.forced_sleep = false;
        } else if cursor_move_len > wake_threshold {
            self.trail_dir = cursor_delta.scale(1. / cursor_move_len);
            self.last_cursor = cursor;
            self.wake_up_if_sleeping();
        } else if !self.forced_sleep {
            self.stationary_time += dt;
        } else {
            // Keep cursor anchor synced during grace period so demo sleep doesn't snap-wake
            if self.forced_sleep_grace > 0.0 {
                self.last_cursor = cursor;
            }
            self.stationary_time += dt;
        }

        self.last_move_dir = self.last_move_dir.add(
            self.trail_dir.sub(self.last_move_dir).scale(dt*12.));

        // When dizzy or forced sleep demo, pause chasing temporarily so the reaction plays out clearly
        let hold_position = self.dizzy_timer > 0.25 || self.forced_sleep;
        let target = cursor.add(self.compute_target_offset(character, hide_cursor, scale));
        let to_target = target.sub(self.pos);
        let dist = to_target.length();

        let sp_mult = speed_preset.multiplier();
        let stop_radius = if hide_cursor { 1.8 } else { 4.5 };

        let moving = !dragging && !hold_position && dist > stop_radius;

        // Typing reaction state machine: immediately cancelled if cursor moves, drags, spins, or gets dizzy.
        if moving || dragging || self.dizzy_timer > 0.0 || self.spinning() {
            self.cancel_typing();
        } else {
            if self.typing_demo_timer > 0.0 {
                self.typing_demo_timer = (self.typing_demo_timer - dt).max(0.0);
                self.typing_demo_interval -= dt;
                if self.typing_demo_interval <= 0.0 {
                    self.trigger_typing_pulse();
                    self.typing_demo_interval = 0.14;
                }
            }
            self.typing_hold_timer = (self.typing_hold_timer - dt).max(0.0);
            self.typing_left_timer = (self.typing_left_timer - dt).max(0.0);
            self.typing_right_timer = (self.typing_right_timer - dt).max(0.0);
            self.typing_energy = (self.typing_energy - dt * 1.35).max(0.0);
            // Snap keyboard visibility cleanly without subpixel scale transitions
            self.typing_blend = if self.typing_hold_timer > 0.0 { 1.0 } else { 0.0 };
        }

        let prev = self.pos;
        if dragging {
            let arm = 31.0;
            let pin = Vec2::new(
                cursor.x + arm * scale * self.pendulum_theta.sin(),
                cursor.y + (6.0 + arm * self.pendulum_theta.cos() + 28.0) * scale,
            );
            let follow = (self.drag_blend.max(0.35) * 18.0 * dt).clamp(0.0, 1.0);
            self.pos = Vec2::new(lerp(self.pos.x, pin.x, follow), lerp(self.pos.y, pin.y, follow));
            self.vel = Vec2::default();
            self.heading = 0.0;
            self.gaze = 0.0;
        } else if moving {
            let dir = to_target.scale(1. / dist);
            let desired = dir.scale((dist*5.2).clamp(32.,920.)*sp_mult);
            self.vel = self.vel.add(desired.sub(self.vel).scale(dt*14.));
            let step = self.vel.scale(dt);
            self.pos = if step.length() >= dist { target } else { self.pos.add(step) };
            self.gaze = dir.x.atan2(dir.y);
            if self.vel.length() > 2. {
                self.heading = self.vel.x.atan2(self.vel.y);
            }
        } else {
            self.vel = Vec2::default();
            // Hold the previous target inside the deadzone. Ease home only
            // when the cursor actually rests, or a reaction takes over.
            if self.stationary_time > 0.28 || hold_position || self.typing_hold_timer > 0.0 || self.typing_blend > 0.05 {
                self.heading = 0.;
                self.gaze = 0.;
            }
        }

        let old_body = self.body_yaw;
        self.body_yaw = self.body.advance(old_body,self.heading,12.,1.,self.head.turn);
        let next = self.head.advance(self.head_yaw,self.gaze,20.,0.8,self.body.turn);
        let rel = wrap_angle(self.head_yaw-old_body);
        let delta = wrap_angle(next-self.body_yaw-rel);
        let resistance = smooth_limit(rel, delta);
        let limited = (rel + delta*resistance).clamp(-LIMIT,LIMIT);
        self.head_yaw = wrap_angle(self.body_yaw+limited);
        if resistance < 1. {
            self.head.velocity = self.body.velocity + (limited-rel)/dt;
        }

        let distance = if dragging { 0.0 } else { self.pos.sub(prev).length() };
        self.walk_phase = (self.walk_phase + TAU*distance/(78.*scale)).rem_euclid(TAU);
        let raw_speed_norm = if dragging { 0.0 } else { (self.vel.length()/(260.*sp_mult)).min(1.65) };
        self.speed_norm = lerp(self.speed_norm,raw_speed_norm,dt*14.);
        if self.speed_norm < 0.015 && !moving { self.speed_norm = 0.; }

        self.idle_time += dt;

        // Advance reaction timers
        let mut paw_punch_left = 0.0f32;
        let mut paw_punch_right = 0.0f32;
        let mut hop_y = 0.0f32;
        let mut roll_tilt = 0.0f32;
        let mut dizzy = 0.0f32;
        let mut happy_eyes = 0.;
        let mut squash = 0.;
        let mut peek = 0.;

        if self.punch_left_timer > 0.0 {
            self.punch_left_timer = (self.punch_left_timer - dt).max(0.0);
            let t = PUNCH_LEFT_DUR - self.punch_left_timer;
            let wave = (PI * (t/0.18).min(1.)).sin().max(0.);
            paw_punch_left = 1.22 * wave;
            hop_y = wave * 6.5;
            roll_tilt = -0.10 * wave;
            squash = landing((t-0.18)/0.10,0.09,0.02);
        }

        if self.punch_right_timer > 0.0 {
            self.punch_right_timer = (self.punch_right_timer - dt).max(0.0);
            let t = PUNCH_RIGHT_DUR - self.punch_right_timer;
            let launch = ((t-0.08)/0.30).clamp(0.,1.);
            let lift = 4.*launch*(1.-launch);
            let wave = self.cheer_dir * (TAU*launch+0.8).sin();
            let from = self.cheer_from;
            let carry = 1.-smoothstep(0.,0.08,t);
            hop_y = hop_y.max(17.5*lift + carry*from.hop_y);
            roll_tilt = 0.28*self.cheer_dir*lift + carry*from.roll_tilt;
            peek = 0.8 * roll_tilt;
            paw_punch_left = paw_punch_left.max(lift*(0.92+0.30*wave) + carry*from.paw_punch_left);
            paw_punch_right = lift*(0.92-0.30*wave) + carry*from.paw_punch_right;
            happy_eyes = (carry*from.happy_eyes + smoothstep(0.04,0.11,t))
                .min(1.) * (1.-smoothstep(0.38,0.46,t));
            squash = carry*from.squash - 0.14*smoothstep(0.,0.04,t)*smoothstep(0.08,0.04,t)
                + landing((t-0.38)/0.12,0.15,0.03);
        }

        self.squash_impulse = (self.squash_impulse - dt).max(0.);
        if self.spinning() {
            self.advance_spin();
        }
        let paddle = smoothstep(0.,1.,self.spin_hop_energy);
        let spin = self.spin_vel / SPIN_SPEED;
        if self.squash_impulse > 0. {
            squash += landing(1.-self.squash_impulse/SPIN_LAND,0.16,0.04);
        }
        if paddle > 0. {
            self.walk_phase = (self.walk_phase + dt*TAU*3.8*paddle).rem_euclid(TAU);
            hop_y = hop_y.max(16.5*paddle);
            roll_tilt = 0.16*spin;
            happy_eyes = happy_eyes.max(smoothstep(0.,0.55,paddle));
            squash *= 1.-paddle;
        }

        if self.dizzy_timer > 0.0 {
            self.dizzy_timer = (self.dizzy_timer - dt).max(0.0);
            self.dizzy_phase = (self.dizzy_phase + dt * 9.5).rem_euclid(TAU);
            let elapsed = DIZZY_DUR - self.dizzy_timer;
            if elapsed < 0.25 {
                let t = elapsed / 0.25;
                dizzy = t;
                roll_tilt += t * 0.64 * self.dizzy_dir;
            } else if self.dizzy_timer > 0.35 {
                dizzy = 1.0;
                let wobble = (elapsed * 7.0).sin() * 0.07;
                roll_tilt += (0.64 + wobble) * self.dizzy_dir;
            } else {
                // Springy pop back upright!
                let t = self.dizzy_timer / 0.35;
                dizzy = t;
                roll_tilt += t * 0.64 * self.dizzy_dir;
                hop_y += ((1.0 - t) * PI).sin() * 7.0;
            }
        }

        if self.wake_pop_timer > 0.0 {
            self.wake_pop_timer = (self.wake_pop_timer - dt).max(0.0);
            let p = 1.0 - self.wake_pop_timer / WAKE_POP_DUR;
            hop_y = hop_y.max((p * PI).sin() * 6.5);
        }

        // Sleep state transition (auto after 10s stationary, or forced demo)
        let want_sleep =
            (self.forced_sleep || (self.stationary_time >= SLEEP_IDLE_SECONDS && !moving))
                && self.dizzy_timer <= 0.0
                && !self.spinning()
                && !dragging
                && self.typing_hold_timer <= 0.0
                && self.typing_blend < 0.05;
        let sleep_target = if want_sleep { 1.0 } else { 0.0 };
        let sleep_rate = if want_sleep { 2.4 } else { 8.5 };
        self.sleep_factor = lerp(self.sleep_factor, sleep_target, (dt * sleep_rate).clamp(0.0, 1.0));
        if self.sleep_factor < 0.01 && !want_sleep {
            self.sleep_factor = 0.0;
        }
        if self.sleep_factor > 0.2 {
            self.sleep_z_phase = (self.sleep_z_phase + dt * 0.95).rem_euclid(1000.0);
        }

        // Forward pitch lean when sprinting
        let target_lean = (self.speed_norm * 0.14).min(0.22);
        self.pitch_lean = lerp(self.pitch_lean, target_lean, (dt * 10.0).clamp(0.0, 1.0));

        // Inertial sway for frill wings & ribbon
        let sway_target = if self.speed_norm > 0.05 {
            (self.walk_phase * 2.0).sin() * 0.65 * self.speed_norm.min(1.3)
        } else {
            0.0
        };
        self.ribbon_sway = lerp(self.ribbon_sway, sway_target, (dt * 9.0).clamp(0.0, 1.0));

        // Periodic natural blink every ~3.0 - 5.4 seconds
        self.blink_timer += dt;
        let blink_dur = 0.14;
        let blink = if self.blink_timer >= self.next_blink_interval {
            let elapsed = self.blink_timer - self.next_blink_interval;
            if elapsed >= blink_dur {
                self.blink_timer = 0.0;
                let frac = (self.idle_time * 13.37).sin() * 0.5 + 0.5;
                self.next_blink_interval = 3.0 + frac * 2.4;
                0.0
            } else {
                let p = elapsed / blink_dur;
                (p * PI).sin()
            }
        } else {
            0.0
        };

        let is_idle_settled = !moving
            && !self.has_active_reaction()
            && self.speed_norm < 0.02
            && self.body_yaw.abs() < 0.002
            && self.head_yaw.abs() < 0.002
            && self.stationary_time > 0.9;

        // Tracking stays live beneath the turn. Quadratic lead gives the
        // head enough room to slow down without reversing before touchdown.
        let body_yaw = wrap_angle(self.body_yaw-self.spin_remaining);
        let lead = 15f32.to_radians()*spin*spin.abs();
        let neck = lerp(wrap_angle(self.head_yaw-self.body_yaw)+peek,0.,paddle) + lead;
        let final_roll = roll_tilt - self.pendulum_theta * self.drag_blend;
        let active_walk_phase = if self.drag_blend > 0.25 { self.dangle_phase } else { self.walk_phase };
        let pose = DoroPose {
            head_yaw: wrap_angle(body_yaw+neck.clamp(-LIMIT,LIMIT)),
            body_yaw,
            walk_phase: active_walk_phase,
            speed_norm: self.speed_norm,
            walk_bounce: 1.0,
            blink,
            ribbon_sway: self.ribbon_sway + paddle*self.walk_phase.sin() + final_roll*2.,
            pitch_lean: self.pitch_lean,
            paw_punch_left,
            paw_punch_right,
            hop_y,
            roll_tilt: final_roll,
            paddle,
            happy_eyes,
            squash: squash.clamp(-0.16,0.04),
            dizzy,
            dizzy_phase: self.dizzy_phase,
            sleep: self.sleep_factor,
            sleep_z_phase: self.sleep_z_phase,
            drag: self.drag_blend,
            typing: self.typing_blend,
            typing_left: strike_wave(self.typing_left_timer),
            typing_right: strike_wave(self.typing_right_timer),
            typing_fast: self.typing_energy,
        };

        (pose, is_idle_settled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_shake_detector_triggers_on_rapid_reversals_and_ignores_slow_moves() {
        let mut det = ShakeDetector::new();
        // Slow drifts should not trigger
        assert!(!det.push_delta(60, 0, 0.0));
        assert!(!det.push_delta(-60, 0, 0.8));
        assert!(!det.push_delta(60, 0, 1.6));
        assert!(!det.push_delta(-60, 0, 2.4));

        // Rapid left-right horizontal shaking within 0.4s must trigger
        let mut triggered = false;
        let strokes = [(65, 3.00), (-70, 3.06), (72, 3.12), (-68, 3.18), (75, 3.24)];
        for &(dx, t) in &strokes {
            if det.push_delta(dx, 2, t) {
                triggered = true;
            }
        }
        assert!(triggered, "Rapid horizontal shake should trigger dizzy state");

        // Cooldown prevents instant re-trigger within 1.25s
        let mut retriggered = false;
        for &(dx, t) in &[(70, 3.40), (-70, 3.45), (70, 3.50), (-70, 3.55), (70, 3.60)] {
            if det.push_delta(dx, 0, t) {
                retriggered = true;
            }
        }
        assert!(!retriggered, "Cooldown should prevent immediate double trigger");
    }

    #[test]
    fn test_reactions_and_sleep_lifecycle() {
        let mut ctrl = DoroController::new();
        let c = Vec2::new(400.0, 400.0);
        ctrl.snap_to_cursor(c, false, 1.16);

        // Left click paw punch
        ctrl.trigger_left_click();
        let (p_click, _) = ctrl.update(c, 0.04, SpeedPreset::Normal, false, 1.16);
        assert!(p_click.paw_punch_left > 0.1);
        assert!(p_click.hop_y > 0.2);

        // Wheel pirouette
        ctrl.trigger_wheel(120);
        let (p_roll, _) = ctrl.update(c, 0.05, SpeedPreset::Normal, false, 1.16);
        assert!(p_roll.roll_tilt.abs() > 0.05);

        // Dizzy slump
        ctrl.trigger_dizzy();
        let (p_dizzy, _) = ctrl.update(c, 0.05, SpeedPreset::Normal, false, 1.16);
        assert!(p_dizzy.dizzy > 0.1);

        // Wait out dizzy then rest for >10s -> sleep activates
        for _ in 0..260 {
            ctrl.update(c, 0.05, SpeedPreset::Normal, false, 1.16);
        }
        let (p_sleep, _) = ctrl.update(c, 0.05, SpeedPreset::Normal, false, 1.16);
        assert!(p_sleep.sleep > 0.8, "Expected Doro to fall asleep after >10s idle, got {}", p_sleep.sleep);

        // Moving cursor immediately wakes Doro up
        let moved = Vec2::new(500.0, 420.0);
        let mut woke = false;
        for _ in 0..15 {
            let (p, _) = ctrl.update(moved, 0.04, SpeedPreset::Normal, false, 1.16);
            if p.sleep < 0.2 {
                woke = true;
            }
        }
        assert!(woke, "Moving cursor should wake Doro promptly");
    }

    #[test]
    fn chained_wheel_turns_are_continuous_and_land() {
        for direction in [-1.,1.] {
            let mut ctrl = DoroController::new();
            let mut prev = DoroPose::default();
            let mut total = [0.;2];
            let mut max_step = 0f32;
            let (mut low,mut high) = (0f32,0f32);
            let mut peak = 0f32;
            for frame in 0..125 {
                if [0,5,11].contains(&frame) {
                    ctrl.trigger_wheel((120.*direction) as i16);
                }
                let (p,_) = ctrl.update(Vec2::default(),1./60.,SpeedPreset::Normal,false,1.);
                let deltas = [p.body_yaw-prev.body_yaw,p.head_yaw-prev.head_yaw];
                for (i,delta) in deltas.into_iter().enumerate() {
                    let step = wrap_angle(delta)*direction;
                    assert!(step >= -1e-5,"reverse on axis {i}, frame {frame}: {step}");
                    total[i] += step;
                    max_step = max_step.max(step.to_degrees());
                }
                assert!(p.roll_tilt.abs() <= 0.161);
                if (12..72).contains(&frame) {
                    assert!(p.hop_y >= 14. && p.happy_eyes > 0.95);
                    let lead = wrap_angle(p.head_yaw-p.body_yaw)*direction;
                    assert!((12.0..=18.).contains(&lead.to_degrees()));
                    assert!(wrap_angle(p.walk_phase-prev.walk_phase) > 0.);
                }
                low = low.min(p.squash);
                high = high.max(p.squash);
                peak = peak.max(p.hop_y);
                prev = p;
            }
            eprintln!("Three wheel ticks {direction:+}: max step {max_step:.2}°, peak {peak:.2}, sy {:.3}..{:.3}",1.+low,1.+high);
            assert!(max_step < 20. && total.iter().all(|v| (v-3.*TAU).abs() < 0.001));
            assert!(low < -0.15 && high > 0.035 && peak <= 18.);
            assert!(!ctrl.has_active_reaction());
            assert!(prev.head_yaw.abs()+prev.body_yaw.abs()+prev.roll_tilt.abs()+prev.hop_y < 1e-5);
        }
    }

    #[test]
    fn wheel_saturation_and_reversal_preserve_phase() {
        let mut ctrl = DoroController::new();
        ctrl.trigger_wheel(60);
        assert_eq!(ctrl.spin_remaining,0.);
        ctrl.trigger_wheel(180);
        assert_eq!(ctrl.spin_remaining,2.*TAU);
        let mut prev = DoroPose::default();
        for frame in 0..210 {
            match frame {
                0..=35 => ctrl.trigger_wheel(120),
                36..=65 => ctrl.trigger_wheel(-120),
                _ => (),
            }
            let (p,_) = ctrl.update(Vec2::default(),1./60.,SpeedPreset::Normal,false,1.);
            assert!(ctrl.spin_remaining.abs() <= 3.*TAU);
            assert!(wrap_angle(p.body_yaw-prev.body_yaw).abs().to_degrees() < 20.);
            assert!(wrap_angle(p.head_yaw-prev.head_yaw).abs().to_degrees() < 20.);
            assert!((p.hop_y-prev.hop_y).abs() < 3.5);
            prev = p;
        }
        assert!(!ctrl.has_active_reaction() && prev.body_yaw.abs() < 1e-5);
    }

    #[test]
    fn cancelling_a_queued_turn_at_speed_brakes_before_touchdown() {
        let mut ctrl = DoroController::new();
        ctrl.trigger_wheel(240);
        let mut prev = DoroPose::default();
        for frame in 0..75 {
            // One turn almost complete, moving too fast to stop at its end.
            if frame == 29 { ctrl.trigger_wheel(-120); }
            let (p,_) = ctrl.update(Vec2::default(),1./60.,SpeedPreset::Normal,false,1.);
            assert!((p.hop_y-prev.hop_y).abs() < 3.5,"frame {frame}: {} -> {}",prev.hop_y,p.hop_y);
            assert!(wrap_angle(p.head_yaw-prev.head_yaw).abs().to_degrees() < 20.);
            prev = p;
        }
        assert!(!ctrl.has_active_reaction() && prev.body_yaw.abs() < 1e-5);
    }

    #[test]
    fn cheer_hop_alternates_and_bounces() {
        let mut ctrl = DoroController::new();
        for dir in [1.,-1.] {
            ctrl.trigger_right_click();
            let poses: [DoroPose;121] = std::array::from_fn(|_| {
                ctrl.update(Vec2::default(),STEP,SpeedPreset::Normal,false,1.).0
            });
            let [crouch,peak,contact,rebound,end] = [10,55,100,111,121].map(|frame| poses[frame-1]);
            assert!(crouch.squash < -0.13 && crouch.hop_y == 0.);
            assert!(peak.hop_y >= 17.4 && peak.roll_tilt*dir >= 0.27);
            assert!(peak.happy_eyes > 0.99 && peak.head_yaw*dir > 0.18);
            assert!(peak.paw_punch_left.min(peak.paw_punch_right) > 0.6);
            assert!(contact.squash < -0.14 && rebound.squash > 0.028);
            assert_eq!((end.squash,end.hop_y,end.roll_tilt),(0.,0.,0.));
        }
    }

    #[test]
    fn repeated_cheer_carries_the_airborne_pose_into_the_next_crouch() {
        let mut ctrl = DoroController::new();
        let mut pose = DoroPose::default();
        for dir in [1.,-1.,1.] {
            ctrl.trigger_right_click();
            let start = pose;
            for i in 0..55 {
                pose = ctrl.update(Vec2::default(),STEP,SpeedPreset::Normal,false,1.).0;
                if i == 0 {
                    assert!((pose.hop_y-start.hop_y).abs() < 0.2);
                    assert!((pose.roll_tilt-start.roll_tilt).abs() < 0.01);
                }
            }
            assert!(pose.hop_y >= 14. && pose.roll_tilt*dir >= 0.22);
        }
    }

    #[test]
    fn left_boop_lifts_one_paw_and_lands() {
        let mut ctrl = DoroController::new();
        ctrl.trigger_left_click();
        let poses: [DoroPose;68] = std::array::from_fn(|_| {
            ctrl.update(Vec2::default(),STEP,SpeedPreset::Normal,false,1.).0
        });
        let p = poses[21];
        assert!(p.hop_y > 6.4 && p.roll_tilt.abs() > 0.09);
        assert!(p.paw_punch_left > 1.2 && p.paw_punch_right == 0.);
        assert!(poses[49].squash < -0.08);
        assert!(!ctrl.has_active_reaction());
    }

    #[test]
    fn r4_high_polling_shake() {
        let mut d = ShakeDetector::new();
        let triggered = (0..250).any(|i| {
            let dx = if i/50%2 == 0 { 1 } else { -1 };
            d.push_delta(dx,0,i as f32*0.001)
        });
        assert!(triggered);
        let mut noise = ShakeDetector::new();
        for i in 0..500 {
            assert!(!noise.push_delta(1-2*(i%2),0,i as f32*0.001));
        }
    }

    #[test]
    fn r4_reversal_latches_both_axes() {
        let mut ctrl = DoroController::new();
        ctrl.snap_to_cursor(Vec2::default(),true,1.);
        let mut sign = 0.;
        for i in 0..110 {
            let cursor = Vec2::new(if i%2==0 { 0.7 } else { -0.7 },-1600.);
            let (b,h) = (ctrl.body_yaw,ctrl.head_yaw);
            let (p,_) = ctrl.update(cursor,STEP,SpeedPreset::Normal,true,1.);
            if i == 0 { sign = p.body_yaw.signum(); }
            assert!(wrap_angle(p.body_yaw-b)*sign >= -1e-5);
            assert!(wrap_angle(p.head_yaw-h)*sign >= -1e-5,"step {i}");
            assert!(wrap_angle(p.head_yaw-p.body_yaw).abs() <= LIMIT+1e-5);
        }
        assert!(ctrl.body_yaw.abs() > 2.9);
    }

    #[test]
    fn r4_head_leads_and_fixed_steps_agree() {
        let sample = |hz| {
            let mut ctrl = DoroController::new();
            ctrl.snap_to_cursor(Vec2::default(),true,1.);
            for _ in 0..hz/6 {
                ctrl.update(Vec2::new(1500.,0.),1./hz as f32,SpeedPreset::Normal,true,1.);
            }
            assert!(ctrl.head_yaw > ctrl.body_yaw && ctrl.body_yaw > 0.);
            (ctrl.head_yaw,ctrl.body_yaw,ctrl.walk_phase)
        };
        let (h,b,phase) = sample(30);
        for fps in [60,144] {
            let (hh,bb,other) = sample(fps);
            assert!((hh-h).abs().to_degrees() <= 1.);
            assert!((bb-b).abs().to_degrees() <= 1.);
            assert!((other-phase).abs() < 1e-4);
        }
    }

    #[test]
    fn r4_gait_is_distance_based_and_stops_at_rest() {
        let mut ctrl = DoroController::new();
        ctrl.snap_to_cursor(Vec2::default(),true,1.);
        let c = Vec2::new(100.,0.);
        for _ in 0..120 {
            let (pos,phase) = (ctrl.pos,ctrl.walk_phase);
            ctrl.update(c,1./60.,SpeedPreset::Normal,true,1.);
            let expected = phase + TAU*ctrl.pos.sub(pos).length()/78.;
            assert!(wrap_angle(ctrl.walk_phase-expected).abs() < 1e-4);
        }
        let pos = ctrl.pos;
        let (_,settled) = ctrl.update(c,1./60.,SpeedPreset::Normal,true,1.);
        assert!(settled && ctrl.pos==pos);
    }

    #[test]
    fn v4_quick_click_and_motionless_hold_never_promote_to_drag() {
        let mut ctrl = DoroController::new();
        let origin = Vec2::new(400.0, 400.0);
        ctrl.snap_to_cursor(origin, false, 1.0);

        // Quick click (press + immediate release): triggers boop, never drag
        ctrl.on_left_button_down(origin);
        let (p1, _) = ctrl.update(origin, 0.03, SpeedPreset::Normal, false, 1.0);
        ctrl.on_left_button_up();
        let (p2, _) = ctrl.update(origin, 0.03, SpeedPreset::Normal, false, 1.0);
        assert!(p1.paw_punch_left > 0.1, "Quick click should trigger instant boop");
        assert_eq!(p1.drag, 0.0);
        assert_eq!(p2.drag, 0.0);

        // Motionless long hold (0.5s at 0px delta): MUST NOT promote to drag
        ctrl.on_left_button_down(origin);
        for _ in 0..30 {
            let (p, _) = ctrl.update(origin, 1. / 60., SpeedPreset::Normal, false, 1.0);
            assert_eq!(p.drag, 0.0, "Motionless hold must not promote to drag");
        }
        ctrl.on_left_button_up();
    }

    #[test]
    fn v4_drag_promotes_suppresses_dizzy_swings_pendulum_and_lands() {
        let mut ctrl = DoroController::new();
        let mut cur = Vec2::new(400.0, 400.0);
        ctrl.snap_to_cursor(cur, false, 1.0);
        ctrl.on_left_button_down(cur);

        let mut max_drag = 0.0f32;
        let mut max_tilt = 0.0f32;
        for i in 0..24 {
            // Move horizontally >= 12px and accelerate back and forth while held
            cur.x += if i < 12 { 14.0 } else { -18.0 };
            ctrl.on_raw_mouse_move(if i % 2 == 0 { 80 } else { -80 }, 0);
            let (p, _) = ctrl.update(cur, 1. / 60., SpeedPreset::Normal, false, 1.0);
            max_drag = max_drag.max(p.drag);
            max_tilt = max_tilt.max(p.roll_tilt.abs());
            assert_eq!(p.dizzy, 0.0, "Drag must suppress ShakeDetector dizzy");
        }
        assert!(max_drag > 0.85, "Hold + move must promote to drag: {max_drag}");
        assert!(max_tilt > 0.05, "Horizontal drag acceleration must drive pendulum roll_tilt: {max_tilt}");

        // Release triggers landing squash
        ctrl.on_left_button_up();
        let mut saw_squash = false;
        for _ in 0..12 {
            let (p, _) = ctrl.update(cur, 1. / 60., SpeedPreset::Normal, false, 1.0);
            if p.squash < -0.05 {
                saw_squash = true;
            }
        }
        assert!(saw_squash, "Releasing drag should trigger landing squash");
    }

    #[test]
    fn v41_typing_alternates_strikes_and_cancels_on_move() {
        let mut ctrl = DoroController::new();
        let c = Vec2::new(500.0, 500.0);
        ctrl.snap_to_cursor(c, false, 1.0);

        // Pulse 1 -> left strike; advance briefly -> left > 0, right == 0
        ctrl.trigger_typing_pulse();
        let (p1, _) = ctrl.update(c, 0.05, SpeedPreset::Normal, false, 1.0);
        assert!(p1.typing > 0.5, "Typing blend should ease up fast: {}", p1.typing);
        assert!(p1.typing_left > 0.4, "First pulse should strike left: {}", p1.typing_left);
        assert_eq!(p1.typing_right, 0.0);

        // Wait past left strike duration, Pulse 2 -> right strike
        for _ in 0..8 {
            ctrl.update(c, 0.025, SpeedPreset::Normal, false, 1.0);
        }
        ctrl.trigger_typing_pulse();
        let (p2, _) = ctrl.update(c, 0.05, SpeedPreset::Normal, false, 1.0);
        assert!(p2.typing_right > 0.4, "Second pulse should strike right: {}", p2.typing_right);
        assert_eq!(p2.typing_left, 0.0);

        // Moving cursor cancels typing immediately
        let moved = Vec2::new(640.0, 520.0);
        let (pm, _) = ctrl.update(moved, 0.02, SpeedPreset::Normal, false, 1.0);
        assert_eq!(pm.typing, 0.0, "Cursor movement must cancel typing immediately");
    }
}
