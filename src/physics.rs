//! The ball and its rope. Knows nothing about Wayland or drawing.
//! Lengths are logical pixels, times are seconds, y points down.

use crate::settings::Settings;
use std::collections::VecDeque;
use std::ops::{Add, Mul, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

pub fn vec2(x: f32, y: f32) -> Vec2 {
    Vec2 { x, y }
}

impl Vec2 {
    pub fn dot(self, o: Vec2) -> f32 {
        self.x * o.x + self.y * o.y
    }
    pub fn length(self) -> f32 {
        self.x.hypot(self.y)
    }
    fn limited(self, max: f32) -> Vec2 {
        let len = self.length();
        if len > max { self * (max / len) } else { self }
    }
}

impl Add for Vec2 {
    type Output = Vec2;
    fn add(self, o: Vec2) -> Vec2 {
        vec2(self.x + o.x, self.y + o.y)
    }
}
impl Sub for Vec2 {
    type Output = Vec2;
    fn sub(self, o: Vec2) -> Vec2 {
        vec2(self.x - o.x, self.y - o.y)
    }
}
impl Mul<f32> for Vec2 {
    type Output = Vec2;
    fn mul(self, f: f32) -> Vec2 {
        vec2(self.x * f, self.y * f)
    }
}

const GRAVITY: f32 = 2600.0;
/// Pull of the stretched rope per pixel, for the softest and stiffest rope.
const SOFTEST: f32 = 36.0;
const STIFFEST: f32 = 400.0;
const AIR_DRAG: f32 = 0.8;
/// Extra drag for slow movement, so that the ball comes to rest at some point.
const SLOW_DRAG: f32 = 1.2;
const WALL_GRIP: f32 = 0.98;
const MAX_SPEED: f32 = 2800.0;
/// A slower ball stays on the floor and rolls.
const SMALL_HOP: f32 = 60.0;
const ROLL_DRAG: f32 = 1.5;
/// How fast a ball that was cut off rolls away, and when its rope is pulled up.
const ROLL_AWAY: f32 = 420.0;
const ROPE_HANGS: f32 = 0.5;
const ROPE_LEAVES: f32 = 0.7;

const STEP: f32 = 1.0 / 240.0;
/// After a pause (screen locked, ball covered) do not catch up on all of it.
const MAX_FRAME: f32 = 1.0 / 20.0;

const SEGMENT_LENGTH: f32 = 12.0;
const ROPE_ITERATIONS: usize = 24;
const ROPE_DAMPING: f32 = 0.985;
/// Least distance between every other point, in segments; 2 is a stiff rod.
const MIN_BEND: f32 = 1.75;

/// Only this much of the last mouse movement counts for a throw.
const THROW_WINDOW: f64 = 0.08;

#[derive(Clone, Copy)]
struct RopePoint {
    pos: Vec2,
    prev: Vec2,
}

struct Drag {
    /// From the mouse to the middle of the ball.
    offset: Vec2,
    samples: VecDeque<(f64, Vec2)>,
}

pub struct Toy {
    set: Settings,
    size: Vec2,
    anchor: Vec2,
    pos: Vec2,
    vel: Vec2,
    /// Where the ring sits; 0 is the top of the ball, clockwise.
    angle: f32,
    spin: f32,
    rope: Vec<RopePoint>,
    drag: Option<Drag>,
    leftover: f32,
    still_for: f32,
    ball_still_for: f32,
    on_floor: bool,
    leaving: Option<Leaving>,
}

/// The rope was cut and the ball is on its way out.
#[derive(Clone, Copy)]
struct Leaving {
    /// -1 is left, 1 is right.
    side: f32,
    time: f32,
}

impl Toy {
    /// The ball starts at the top edge and drops into its rope.
    pub fn new(width: f32, height: f32, set: Settings) -> Toy {
        let anchor = vec2(width * 0.75, 0.0);
        let pos = vec2(anchor.x + 1.0, set.radius);
        Toy {
            set,
            size: vec2(width, height),
            anchor,
            pos,
            vel: vec2(60.0, 0.0),
            angle: 0.0,
            spin: 0.0,
            rope: if set.roped {
                straight_rope(anchor, anchor, set.rope_length)
            } else {
                Vec::new()
            },
            drag: None,
            leftover: 0.0,
            still_for: 0.0,
            ball_still_for: 0.0,
            on_floor: false,
            leaving: None,
        }
    }

    pub fn settings(&self) -> &Settings {
        &self.set
    }

    /// Takes effect at once, also on a ball in flight.
    pub fn apply(&mut self, mut set: Settings) {
        if self.leaving.is_some() {
            // Its rope is cut already, the next ball gets the new one.
            set.roped = self.set.roped;
            set.rope_length = self.set.rope_length;
        }
        let old = std::mem::replace(&mut self.set, set);
        self.pos = self.inside(self.pos);
        if !set.roped {
            self.rope.clear();
        } else if !old.roped || old.rope_length != set.rope_length {
            self.rope = straight_rope(self.anchor, self.ring(), set.rope_length);
        }
        self.wake();
    }

    /// Cuts the rope. The ball falls, rolls to the side and leaves the screen.
    pub fn cut(&mut self) {
        if self.leaving.is_some() {
            return;
        }
        self.drag = None;
        let side = if self.vel.x.abs() > 150.0 {
            self.vel.x.signum()
        } else if self.pos.x < self.size.x / 2.0 {
            -1.0
        } else {
            1.0
        };
        self.leaving = Some(Leaving { side, time: 0.0 });
        self.wake();
    }

    pub fn is_leaving(&self) -> bool {
        self.leaving.is_some()
    }

    /// The ball has rolled out and its rope was pulled up.
    pub fn is_gone(&self) -> bool {
        let margin = self.set.radius * 2.0;
        self.leaving.is_some_and(|l| l.time > ROPE_HANGS + ROPE_LEAVES)
            && (self.pos.x < -margin || self.pos.x > self.size.x + margin)
    }

    pub fn radius(&self) -> f32 {
        self.set.radius
    }

    /// Pull of the stretched rope per pixel; it hangs GRAVITY / this longer.
    fn stiffness(&self) -> f32 {
        SOFTEST * (STIFFEST / SOFTEST).powf(self.set.rope_stiffness)
    }

    pub fn resize(&mut self, width: f32, height: f32) {
        self.size = vec2(width, height);
        self.anchor = vec2(width * 0.75, 0.0);
        self.pos = self.inside(self.pos);
        self.wake();
    }

    pub fn ball(&self) -> Vec2 {
        self.pos
    }

    pub fn angle(&self) -> f32 {
        self.angle
    }

    pub fn ring(&self) -> Vec2 {
        self.pos + vec2(self.angle.sin(), -self.angle.cos()) * self.set.radius
    }

    /// From the anchor to the ring; empty without a rope.
    pub fn rope(&self) -> impl Iterator<Item = Vec2> + '_ {
        self.rope.iter().map(|p| p.pos)
    }

    pub fn is_held(&self) -> bool {
        self.drag.is_some()
    }

    /// Nothing moves any more, so nothing has to be drawn.
    pub fn is_asleep(&self) -> bool {
        self.still_for > 0.4
    }

    fn wake(&mut self) {
        self.still_for = 0.0;
        self.ball_still_for = 0.0;
    }

    /// Returns whether the ball is under the mouse and is now held.
    pub fn grab(&mut self, mouse: Vec2, now: f64) -> bool {
        if self.leaving.is_some() || (mouse - self.pos).length() > self.set.radius {
            return false;
        }
        self.drag =
            Some(Drag { offset: self.pos - mouse, samples: VecDeque::from([(now, mouse)]) });
        self.vel = Vec2::default();
        self.wake();
        true
    }

    pub fn drag_to(&mut self, mouse: Vec2, now: f64) {
        let Some(drag) = &mut self.drag else { return };
        drag.samples.push_back((now, mouse));
        // Keep one sample from before the window, as the start of the movement.
        while drag.samples.len() > 2 && drag.samples[1].0 < now - THROW_WINDOW {
            drag.samples.pop_front();
        }
        let target = mouse + drag.offset;
        self.pos = self.inside(target);
        self.wake();
    }

    pub fn let_go(&mut self, now: f64) {
        let Some(drag) = self.drag.take() else { return };
        self.wake();
        let (first, last) = (drag.samples[0], drag.samples[drag.samples.len() - 1]);
        self.vel = if now - last.0 > THROW_WINDOW {
            Vec2::default() // held still before letting go
        } else {
            let start = first.0.max(now - 2.0 * THROW_WINDOW);
            let time = (now - start).max(0.008) as f32;
            ((last.1 - first.1) * (1.0 / time)).limited(MAX_SPEED)
        };
    }

    pub fn advance(&mut self, seconds: f32) {
        self.leftover += seconds.clamp(0.0, MAX_FRAME);
        while self.leftover >= STEP {
            self.leftover -= STEP;
            self.step();
        }
    }

    fn inside(&self, p: Vec2) -> Vec2 {
        let r = self.set.radius;
        // min before max: also works if the area is smaller than the ball
        let x = p.x.min(self.size.x - r).max(r);
        // Nothing stops a ball that is leaving, except the floor.
        let x = if self.leaving.is_some() { p.x } else { x };
        vec2(x, p.y.min(self.size.y - r).max(r))
    }

    fn step(&mut self) {
        let mut acc = Vec2::default();
        let to_anchor = self.anchor - self.pos;
        let dist = to_anchor.length().max(0.001);
        let up = to_anchor * (1.0 / dist);
        let stretch = dist - self.set.rope_length - self.set.radius;
        let tied = self.set.roped && self.leaving.is_none();
        let taut = tied && stretch > -2.0;
        self.on_floor = false;

        if self.drag.is_none() {
            let drag = AIR_DRAG + if self.vel.length() < 40.0 { SLOW_DRAG } else { 0.0 };
            acc = vec2(0.0, GRAVITY) - self.vel * drag;
            if tied && stretch > 0.0 {
                // A rope pulls but never pushes.
                let stiffness = self.stiffness();
                let damping = 0.84 * stiffness.sqrt();
                let pull = stretch * stiffness - self.vel.dot(up) * damping;
                acc = acc + up * pull.max(0.0);
            }
            self.vel = (self.vel + acc * STEP).limited(MAX_SPEED);
            self.pos = self.pos + self.vel * STEP;
            self.bounce();
            if self.on_floor {
                acc.y = 0.0;
                let goal = self.leaving.map_or(0.0, |l| l.side * ROLL_AWAY);
                self.vel.x += (goal - self.vel.x) * ROLL_DRAG * STEP;
            }
        }

        if self.on_floor && (self.vel.x.abs() > 5.0 || !tied) {
            self.spin = self.vel.x / self.set.radius;
        } else if tied {
            // The ring turns towards the rope, harder when the rope is taut.
            let target = up.x.atan2(-up.y);
            let torque = if taut { 500.0 } else { 60.0 };
            self.spin += (target - self.angle).sin() * torque * STEP;
            self.spin *= 1.0 - if taut { 22.0 } else { 4.0 } * STEP;
        } else {
            self.spin *= 1.0 - if self.is_held() { 4.0 } else { 0.3 } * STEP;
        }
        self.angle += self.spin * STEP;

        let rope_speed = if self.set.roped { self.step_rope(taut) } else { 0.0 };

        if let Some(leaving) = &mut self.leaving {
            leaving.time += STEP;
            return; // no rest before it is gone
        }
        let ball_still = self.vel.length() < 3.0 && acc.length() < 60.0 && self.spin.abs() < 0.05;
        self.ball_still_for = if ball_still { self.ball_still_for + STEP } else { 0.0 };
        // Do not keep the computer busy forever with a rope that fidgets a little.
        let still = ball_still && (rope_speed < 4.0 || self.ball_still_for > 5.0);
        self.still_for = if still { self.still_for + STEP } else { 0.0 };
    }

    fn bounce(&mut self) {
        let p = self.inside(self.pos);
        if p.x != self.pos.x {
            let side = (self.pos.x - p.x).signum(); // 1 is the right wall
            if self.vel.x * side > 0.0 {
                self.spin = -side * self.vel.y / self.set.radius;
                self.vel = vec2(-self.vel.x * self.set.bounce, self.vel.y * WALL_GRIP);
            }
        }
        if p.y != self.pos.y {
            let side = (self.pos.y - p.y).signum(); // 1 is the floor
            if self.vel.y * side > 0.0 {
                self.spin = side * self.vel.x / self.set.radius;
                self.vel = vec2(self.vel.x * WALL_GRIP, -self.vel.y * self.set.bounce);
                if side > 0.0 && self.vel.y > -SMALL_HOP {
                    self.vel.y = 0.0;
                    self.on_floor = true;
                }
            }
        }
        self.pos = p;
    }

    /// Moves the rope between its two fixed ends. Returns its highest speed.
    fn step_rope(&mut self, taut: bool) -> f32 {
        let last = self.rope.len() - 1;
        // A rope that was cut hangs from the top for a moment, then goes up.
        let cut = self.leaving.map(|l| ((l.time - ROPE_HANGS) / ROPE_LEAVES).clamp(0.0, 1.0));
        let ring = if cut.is_some() { self.rope[last].pos } else { self.ring() };
        let before: Vec<Vec2> = self.rope().collect();
        // Its own weight would only make a taut rope buckle.
        let fall = if taut { 0.0 } else { GRAVITY * STEP * STEP };
        for p in &mut self.rope {
            let next = p.pos + (p.pos - p.prev) * ROPE_DAMPING + vec2(0.0, fall);
            p.prev = p.pos;
            p.pos = next;
        }
        let span = ring - self.anchor;
        let segment = match cut {
            Some(gone) => self.set.rope_length * (1.0 - gone),
            None => self.set.rope_length.max(span.length()),
        } / last as f32;
        for _ in 0..ROPE_ITERATIONS.max(last) {
            self.rope[0].pos = self.anchor;
            if cut.is_none() {
                self.rope[last].pos = ring;
            }
            for i in 0..last {
                let (a, b) = (self.rope[i].pos, self.rope[i + 1].pos);
                let delta = b - a;
                let len = delta.length().max(0.001);
                let fix = delta * ((len - segment) / len * 0.5);
                self.rope[i].pos = a + fix;
                self.rope[i + 1].pos = b - fix;
            }
            // A loose rope bends in soft loops and does not crumple.
            for i in 0..last - 1 {
                let (a, b) = (self.rope[i].pos, self.rope[i + 2].pos);
                let delta = b - a;
                let len = delta.length().max(0.001);
                let least = segment * MIN_BEND;
                if !taut && len < least {
                    let fix = delta * ((len - least) / len * 0.2);
                    self.rope[i].pos = a + fix;
                    self.rope[i + 2].pos = b - fix;
                }
            }
            for p in &mut self.rope[1..last] {
                p.pos.x = p.pos.x.min(self.size.x).max(0.0);
                p.pos.y = p.pos.y.min(self.size.y - 2.0).max(0.0);
                // A loose rope lies against the ball instead of behind it. A
                // taut one must be free to slip off, or it stays wound around.
                let out = p.pos - self.pos;
                let len = out.length().max(0.001);
                if !taut && cut.is_none() && len < self.set.radius + 2.0 {
                    p.pos = self.pos + out * ((self.set.radius + 2.0) / len);
                }
            }
        }
        if taut {
            // The passes above never get a taut rope quite straight.
            for (i, p) in self.rope.iter_mut().enumerate() {
                let straight = self.anchor + span * (i as f32 / last as f32);
                let shift = (straight - p.pos) * 0.2;
                p.pos = p.pos + shift;
                p.prev = p.prev + shift; // a correction, not a push
            }
        }
        self.rope[0].pos = self.anchor;
        if cut.is_none() {
            self.rope[last].pos = ring;
        }
        self.rope.iter().zip(before).map(|(p, b)| (p.pos - b).length() / STEP).fold(0.0, f32::max)
    }
}

fn straight_rope(from: Vec2, to: Vec2, length: f32) -> Vec<RopePoint> {
    let segments = (length / SEGMENT_LENGTH).round().clamp(8.0, 50.0) as usize;
    (0..=segments)
        .map(|i| {
            let pos = from + (to - from) * (i as f32 / segments as f32);
            RopePoint { pos, prev: pos }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: f32 = 1975.0;
    const H: f32 = 1200.0;
    const SET: Settings = Settings::DEFAULT;
    const RADIUS: f32 = SET.radius;
    const ROPE_LENGTH: f32 = SET.rope_length;
    const FRAME: f32 = 1.0 / 60.0;

    fn run(toy: &mut Toy, seconds: f32) {
        for _ in 0..(seconds / FRAME) as usize {
            toy.advance(FRAME);
            let p = toy.ball();
            assert!(p.x.is_finite() && p.y.is_finite());
            let r = toy.radius();
            assert!(p.x >= r && p.x <= W - r, "left the screen: {p:?}");
            assert!(p.y >= r && p.y <= H - r, "left the screen: {p:?}");
            assert!(toy.rope().all(|p| p.x.is_finite() && p.y.is_finite()));
        }
    }

    fn at_rest() -> Toy {
        let mut toy = Toy::new(W, H, SET);
        run(&mut toy, 60.0);
        toy
    }

    #[test]
    fn hangs_below_the_anchor_and_falls_asleep() {
        let toy = at_rest();
        assert!(toy.is_asleep());
        let rest = ROPE_LENGTH + RADIUS + GRAVITY / toy.stiffness();
        assert!((toy.ball().x - W * 0.75).abs() < 2.0, "{:?}", toy.ball());
        assert!((toy.ball().y - rest).abs() < 2.0, "{:?}", toy.ball());
        assert!((toy.ring().y - (toy.ball().y - RADIUS)).abs() < 1.0);
    }

    #[test]
    fn only_the_ball_itself_can_be_grabbed() {
        let mut toy = at_rest();
        let ball = toy.ball();
        assert!(!toy.grab(ball + vec2(RADIUS + 1.0, 0.0), 0.0));
        assert!(toy.is_asleep());
        assert!(toy.grab(ball + vec2(RADIUS - 1.0, 0.0), 0.0));
        assert!(!toy.is_asleep());
        assert_eq!(toy.ball(), ball, "must not jump to the mouse");
    }

    #[test]
    fn a_throw_goes_where_the_mouse_went() {
        let mut toy = at_rest();
        let ball = toy.ball();
        toy.grab(ball, 0.0);
        for i in 1..=10 {
            toy.drag_to(ball + vec2(-10.0 * i as f32, 0.0), i as f64 * 0.01);
        }
        toy.let_go(0.1);
        assert!((toy.vel.x + 1000.0).abs() < 60.0, "{:?}", toy.vel);
        let from = toy.ball().x;
        run(&mut toy, 0.1);
        assert!(toy.ball().x < from - 50.0);
    }

    #[test]
    fn holding_still_before_letting_go_is_no_throw() {
        let mut toy = at_rest();
        let ball = toy.ball();
        toy.grab(ball, 0.0);
        toy.drag_to(ball + vec2(-100.0, 0.0), 0.05);
        toy.let_go(0.5);
        assert_eq!(toy.vel, Vec2::default());
    }

    #[test]
    fn wild_throws_stay_on_the_screen_and_come_to_rest() {
        for (x, y) in [(0.0, H), (W, H), (W, 0.0), (-500.0, 5000.0)] {
            let mut toy = at_rest();
            toy.grab(toy.ball(), 0.0);
            toy.drag_to(vec2(x, y), 0.01);
            run(&mut toy, 0.1);
            toy.let_go(0.02);
            run(&mut toy, 60.0);
            assert!(toy.is_asleep(), "still moving after a throw from {x}, {y}");
        }
    }

    #[test]
    fn a_held_ball_stays_and_its_rope_calms_down() {
        let mut toy = at_rest();
        toy.grab(toy.ball(), 0.0);
        let place = vec2(W * 0.75 - 60.0, 120.0);
        toy.drag_to(place, 0.1);
        run(&mut toy, 30.0);
        assert_eq!(toy.ball(), place);
        assert!(toy.is_asleep());
    }

    #[test]
    fn a_smaller_screen_keeps_the_ball_visible() {
        let mut toy = at_rest();
        toy.resize(400.0, 200.0);
        assert!(toy.ball().x <= 400.0 - RADIUS && toy.ball().y <= 200.0 - RADIUS);
    }

    /// Numbers for tuning: cargo test feel -- --ignored --nocapture
    #[test]
    #[ignore]
    fn feel() {
        let mut toy = at_rest();
        toy.grab(toy.ball(), 0.0);
        toy.drag_to(vec2(W * 0.75 - 500.0, 900.0), 0.1);
        run(&mut toy, 1.0);
        toy.let_go(1.0);
        let (mut fastest, mut hits, mut time) = (0.0_f32, 0, 0.0);
        while !toy.is_asleep() && time < 60.0 {
            let before = toy.vel;
            toy.advance(STEP * 1.001);
            fastest = fastest.max(toy.vel.length());
            hits += ((toy.vel - before).length() > 300.0) as u32;
            time += STEP;
        }
        println!("fastest {fastest:.0} px/s, {hits} wall hits, at rest after {time:.1} s");
    }

    /// How far the rope is from a straight line between its ends.
    fn sag(toy: &Toy) -> f32 {
        let span = toy.ring() - toy.anchor;
        let along = span * (1.0 / span.length().max(0.001));
        toy.rope()
            .map(|p| {
                let d = p - toy.anchor;
                (d.x * along.y - d.y * along.x).abs()
            })
            .fold(0.0, f32::max)
    }

    #[test]
    fn the_rope_never_stays_wound_around_the_ball() {
        let (mut taut, mut bent) = (0, 0);
        for n in 0..40 {
            let mut toy = at_rest();
            let from = toy.ball();
            let to = vec2(W * ((n * 7) % 40) as f32 / 40.0, H * ((n * 11) % 40) as f32 / 40.0);
            toy.grab(from, 0.0);
            for i in 1..=15 {
                toy.drag_to(from + (to - from) * (i as f32 / 15.0), i as f64 / 60.0);
                toy.advance(FRAME);
            }
            toy.let_go(0.25);
            for _ in 0..1800 {
                toy.advance(FRAME);
                if toy.is_asleep() {
                    break;
                }
                if (toy.ball() - toy.anchor).length() > ROPE_LENGTH + RADIUS {
                    taut += 1;
                    bent += (sag(&toy) > 8.0) as u32;
                }
            }
            assert!(toy.is_asleep(), "throw to {to:?}");
            assert!(sag(&toy) < 1.0, "throw to {to:?}: {}", sag(&toy));
        }
        // Right after a jerk a taut rope may still swing for a moment.
        assert!(bent * 20 < taut, "{bent} of {taut} pictures show a bent rope");
        println!("{bent} of {taut} bent");
    }

    fn throw(toy: &mut Toy, by: Vec2) {
        let from = toy.ball();
        toy.grab(from, 0.0);
        for i in 1..=10 {
            toy.drag_to(from + by * (i as f32 / 10.0), i as f64 / 60.0);
            toy.advance(FRAME);
        }
        toy.let_go(0.17);
    }

    #[test]
    fn every_setting_comes_to_rest_after_a_throw() {
        for radius in [16.0, 80.0] {
            for bounce in [0.0, 0.9] {
                for rope_length in [60.0, 800.0] {
                    for rope_stiffness in [0.0, 1.0] {
                        for roped in [true, false] {
                            let set = Settings {
                                radius,
                                bounce,
                                roped,
                                rope_length,
                                rope_stiffness,
                                ..SET
                            };
                            let mut toy = Toy::new(W, H, set);
                            run(&mut toy, 1.0);
                            throw(&mut toy, vec2(-500.0, -300.0));
                            run(&mut toy, 60.0);
                            assert!(toy.is_asleep(), "{set:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn without_a_rope_it_falls_and_lies_on_the_floor() {
        let mut toy = at_rest();
        toy.apply(Settings { roped: false, ..SET });
        assert_eq!(toy.rope().count(), 0);
        run(&mut toy, 60.0);
        assert!(toy.is_asleep());
        assert_eq!(toy.ball().y, H - RADIUS);

        toy.apply(SET);
        assert!(!toy.is_asleep());
        run(&mut toy, 60.0);
        assert!((toy.ball().x - W * 0.75).abs() < 2.0, "back on its rope: {:?}", toy.ball());
        assert!(sag(&toy) < 1.0);
    }

    #[test]
    fn a_rope_longer_than_the_screen_is_fine() {
        let mut toy = Toy::new(900.0, 500.0, Settings { rope_length: 800.0, ..SET });
        for _ in 0..3600 {
            toy.advance(FRAME);
        }
        assert!(toy.is_asleep());
        assert_eq!(toy.ball().y, 500.0 - RADIUS);
        assert!(toy.rope().all(|p| p.y <= 500.0 && p.x >= 0.0 && p.x <= 900.0));
    }

    #[test]
    fn changing_settings_in_flight_does_not_break_anything() {
        let mut toy = at_rest();
        throw(&mut toy, vec2(-400.0, 100.0));
        for i in 0..200 {
            let f = i as f32 / 200.0;
            toy.apply(Settings {
                radius: 16.0 + 64.0 * f,
                rope_length: 60.0 + 740.0 * (1.0 - f),
                roped: i % 7 != 0,
                ..SET
            });
            run(&mut toy, 0.05);
        }
    }

    #[test]
    fn a_cut_ball_rolls_out_of_the_screen() {
        for roped in [true, false] {
            for by in [vec2(0.0, 0.0), vec2(-900.0, 0.0), vec2(200.0, -200.0)] {
                let mut toy = Toy::new(W, H, Settings { roped, ..SET });
                run(&mut toy, 20.0);
                if by.x != 0.0 {
                    throw(&mut toy, by);
                }
                toy.cut();
                assert!(!toy.grab(toy.ball(), 0.0), "it is gone for good");
                let (mut time, mut on_floor) = (0.0, false);
                while !toy.is_gone() {
                    toy.advance(FRAME);
                    time += FRAME;
                    on_floor |= toy.on_floor;
                    assert!(toy.ball().y <= H - RADIUS);
                    assert!(!toy.is_asleep());
                    assert!(time < 12.0, "takes too long: {:?}", toy.ball());
                }
                assert!(on_floor || by.x != 0.0, "should roll, not fly");
                assert!(toy.rope().all(|p| p.y < 5.0), "the rope is pulled up");
            }
        }
    }

    #[test]
    fn cutting_while_holding_lets_go() {
        let mut toy = at_rest();
        toy.grab(toy.ball(), 0.0);
        toy.cut();
        assert!(!toy.is_held());
        toy.apply(Settings { roped: false, ..SET });
        toy.advance(FRAME);
        assert!(toy.rope().count() > 0, "the cut rope is still seen");
    }
}
