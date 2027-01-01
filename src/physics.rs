//! The ball and its rope. Knows nothing about Wayland or drawing.
//! Lengths are logical pixels, times are seconds, y points down.

mod yoyo;

use crate::body::Body;
use crate::settings::Settings;
use std::collections::VecDeque;
use std::ops::{Add, Mul, Sub};
use yoyo::Spool;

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
/// Pull of the stretched rope per pixel on a mass of 1, for the softest and stiffest rope.
const SOFTEST: f32 = 36.0;
const STIFFEST: f32 = 400.0;
/// Extra drag for slow movement, so that the ball comes to rest at some point.
const SLOW_DRAG: f32 = 1.2;
/// How much a stretched rope brakes, 1 is no swinging at all: always, and in
/// the first moment of a shot at the buzzers, where it has to sling.
const ROPE_BRAKES: f32 = 0.42;
const SLING_BRAKES: f32 = 0.08;
const SLING_TIME: f32 = 1.0;
/// A buzzer never lets go of a ball slower than this.
const KICK: f32 = 1100.0;
const KICKED_WIND: f32 = 0.0002;
const KICKED: f32 = 2.0;
/// The most drag there is in this moment.
const WHIZZES: f32 = 0.002;
/// How fast the rope glides to a new place, at most.
const GLIDES: f32 = 1100.0;
/// So long after letting go the rope can be cut without touching the ball.
const CUT_TIME: f32 = 2.5;
const WALL_GRIP: f32 = 0.98;
const MAX_SPEED: f32 = 2800.0;
/// A slower ball stays on the floor and rolls.
const SMALL_HOP: f32 = 60.0;
/// When the rest of a rope that was cut is pulled up.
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

/// A pull this short is a touch and not a shot.
const SHOT_WAY: f32 = 20.0;
/// Unless it is a quick throw.
const SHOT_SPEED: f32 = 300.0;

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
    start: (f64, Vec2),
    samples: VecDeque<(f64, Vec2)>,
}

/// The ball was pulled and let go.
#[derive(Clone, Copy)]
pub struct Shot {
    pub number: u32,
    pub from: Vec2,
    age: f32,
}

pub struct Toy {
    set: Settings,
    body: Body,
    spool: Spool,
    size: Vec2,
    anchor: Vec2,
    /// Where the anchor is gliding to.
    goal: Option<Vec2>,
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
    /// Until someone takes hold of the ball again.
    shot: Option<Shot>,
    shots: u32,
    /// Seconds of new swing left from a buzzer.
    kicked: f32,
    /// How often it has hit an edge of the screen.
    bumps: u32,
    /// Only for trying a shot: nobody sees its rope.
    ghost: bool,
}

/// The rope was cut and the ball is on its way out.
#[derive(Clone, Copy)]
struct Leaving {
    /// -1 is left, 1 is right.
    side: f32,
    time: f32,
    /// The next ball is waiting.
    hurry: bool,
}

impl Toy {
    /// The ball starts at the top edge and drops into its rope.
    pub fn new(width: f32, height: f32, set: Settings) -> Toy {
        let anchor = anchor(width, &set);
        let body = set.design.body();
        let pos = vec2(anchor.x + 1.0, body.radius);
        Toy {
            set,
            body,
            spool: Spool::new(body.radius),
            size: vec2(width, height),
            anchor,
            goal: None,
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
            shot: None,
            shots: 0,
            kicked: 0.0,
            bumps: 0,
            ghost: false,
        }
    }

    /// A ball that hangs at `anchor` and was just let go somewhere.
    pub(crate) fn ghost(size: Vec2, set: Settings, anchor: Vec2, from: Vec2) -> Toy {
        let mut toy = Toy::new(size.x, size.y, set);
        toy.ghost = true;
        toy.anchor = anchor;
        toy.pos = toy.inside(from);
        toy.vel = Vec2::default();
        if toy.is_yo_yo() {
            toy.pos = toy.within_string(toy.pos);
            toy.release_yo_yo(1.0, SHOT_WAY);
        }
        toy.shot = Some(Shot { number: 0, from: toy.pos, age: 0.0 });
        toy
    }

    /// The ball is new and starts there.
    pub fn start_at(&mut self, anchor: Vec2) {
        (self.anchor, self.goal) = (anchor, None);
        self.pos = self.inside(anchor + vec2(1.0, 0.0));
        self.rope = straight_rope(anchor, anchor, self.rope_length());
    }

    /// The anchor glides there and takes rope and ball along.
    pub fn hang_at(&mut self, anchor: Vec2) {
        if self.leaving.is_none() && self.anchor != anchor {
            self.goal = Some(anchor);
            self.wake();
        }
    }

    fn glide(&mut self) {
        let Some(goal) = self.goal else { return };
        let way = goal - self.anchor;
        let step = (way.length() * 5.0 + 40.0).min(GLIDES) * STEP;
        if way.length() <= step {
            (self.anchor, self.goal) = (goal, None);
        } else {
            self.anchor = self.anchor + way * (step / way.length());
        }
        self.wake();
    }

    /// A yo-yo: its string does not stretch.
    pub fn is_on_a_string(&self) -> bool {
        self.body.reel
    }

    pub fn anchor(&self) -> Vec2 {
        self.anchor
    }

    pub fn size(&self) -> Vec2 {
        self.size
    }

    pub fn bumps(&self) -> u32 {
        self.bumps
    }

    /// Of the usual gravity, see `Body`.
    pub fn weight(&self) -> f32 {
        self.body.weight
    }

    pub fn velocity(&self) -> Vec2 {
        self.vel
    }

    /// In the game nobody could click on the ball in flight. For a moment the
    /// rope can be cut from where it was let go: there the mouse still is.
    pub fn cut_from(&self) -> Option<Vec2> {
        let waits = self.set.buzzers && self.set.roped && !self.is_leaving() && !self.is_asleep();
        self.shot.filter(|s| waits && s.age < CUT_TIME).map(|s| s.from)
    }

    pub fn shot(&self) -> Option<Shot> {
        self.shot
    }

    /// Takes the ball somewhere and lets it go with a speed.
    #[cfg(test)]
    pub fn shoot(&mut self, from: Vec2, vel: Vec2) {
        let ball = self.pos;
        self.grab(ball, 0.0);
        self.drag_to(from - vel * 0.05, 1.0);
        self.drag_to(from, 1.05);
        self.drag.as_mut().unwrap().samples.pop_front();
        self.let_go(1.05);
    }

    /// Jumps off the round button of a buzzer that looks to `front`, with new
    /// swing: as in a pinball machine it matters where it is touched.
    pub fn push_off(&mut self, button: Vec2, front: Vec2) {
        let away = self.pos - button;
        let away = away * (1.0 / away.length().max(0.001));
        let away = if away.dot(front) > 0.3 { away } else { front };
        self.vel = self.vel - away * (self.vel.dot(away).min(0.0) * 1.6);
        let back = self.vel.dot(front);
        self.vel = self.vel + front * (KICK * 0.2 - back).max(0.0);
        let speed = self.vel.length().max(1.0);
        self.vel = self.vel * (speed.max(KICK) / speed);
        self.kicked = KICKED;
        if let Some(leaving) = &mut self.leaving {
            leaving.side = if self.pos.x < self.size.x / 2.0 { -1.0 } else { 1.0 };
            leaving.hurry = true;
        }
        self.wake();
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
            set.buzzers = self.set.buzzers;
        }
        let old = std::mem::replace(&mut self.set, set);
        self.body = set.design.body();
        // In the game it stays where it is until there is a better place.
        let moved = (old.buzzers, old.roped) != (set.buzzers, set.roped);
        if moved {
            (self.anchor, self.goal) = (anchor(self.size.x, &set), None);
        }
        self.pos = self.inside(self.pos);
        if !set.roped {
            self.rope.clear();
        } else if !old.roped || old.rope_length != set.rope_length || moved {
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
        self.leaving = Some(Leaving { side, time: 0.0, hurry: false });
        self.wake();
    }

    pub fn is_leaving(&self) -> bool {
        self.leaving.is_some()
    }

    /// The ball has rolled out and its rope was pulled up.
    pub fn is_gone(&self) -> bool {
        let margin = self.body.radius * 2.0;
        self.leaving.is_some_and(|l| l.time > ROPE_HANGS + ROPE_LEAVES)
            && (self.pos.x < -margin || self.pos.x > self.size.x + margin)
    }

    pub fn radius(&self) -> f32 {
        self.body.radius
    }

    /// In the game never more than a good third of the screen, or no pull would
    /// make the rope taut.
    fn rope_length(&self) -> f32 {
        let most =
            if self.set.buzzers { (self.size.y * 0.36).clamp(60.0, 400.0) } else { f32::MAX };
        self.set.rope_length.min(most)
    }

    /// From the anchor to the middle of the toy when the rope is just taut.
    pub fn full_reach(&self) -> f32 {
        self.rope_length() + self.body.radius
    }

    /// Of the rope between the anchor and the ring.
    fn free_rope(&self) -> f32 {
        if self.body.reel { self.spool.out } else { self.rope_length() }
    }

    /// The first moment of a shot at the buzzers.
    fn slings(&self) -> bool {
        self.set.buzzers
            && (self.kicked > KICKED - SLING_TIME || self.shot.is_some_and(|s| s.age < SLING_TIME))
    }

    /// Pull of the stretched rope per pixel; it hangs GRAVITY / this longer.
    fn stiffness(&self) -> f32 {
        let set = SOFTEST * (STIFFEST / SOFTEST).powf(self.set.rope_stiffness);
        // In the game a heavy one needs a rope that can fling it.
        if self.set.buzzers { set.max(SOFTEST * self.body.mass) } else { set }
    }

    pub fn resize(&mut self, width: f32, height: f32) {
        self.size = vec2(width, height);
        self.goal = None;
        self.anchor = if self.set.buzzers && self.set.roped {
            vec2(self.anchor.x.min(width), 0.0)
        } else {
            anchor(width, &self.set)
        };
        self.pos = self.inside(self.pos);
        self.wake();
    }

    pub fn ball(&self) -> Vec2 {
        self.pos
    }

    pub fn angle(&self) -> f32 {
        self.angle
    }

    /// Where the rope is tied: on the rim, or in a yo-yo on the axle.
    pub fn ring(&self) -> Vec2 {
        let out = if self.body.reel { 0.0 } else { self.body.radius };
        self.pos + vec2(self.angle.sin(), -self.angle.cos()) * out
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
        if self.leaving.is_some() || (mouse - self.pos).length() > self.body.radius {
            return false;
        }
        self.drag = Some(Drag {
            offset: self.pos - mouse,
            start: (now, mouse),
            samples: VecDeque::from([(now, mouse)]),
        });
        self.vel = Vec2::default();
        self.shot = None;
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
        if self.is_yo_yo() {
            self.pos = self.within_string(self.pos);
        }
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
        let way = (last.1 - drag.start.1).length();
        if self.is_yo_yo() {
            self.release_yo_yo(now - drag.start.0, way);
        }
        if way >= SHOT_WAY || self.vel.length() > SHOT_SPEED {
            self.shots += 1;
            self.shot = Some(Shot { number: self.shots, from: self.pos, age: 0.0 });
        }
    }

    pub fn advance(&mut self, seconds: f32) {
        self.advance_with(seconds, |_| {});
    }

    /// Calls `after` for every small step on the way.
    pub fn advance_with(&mut self, seconds: f32, mut after: impl FnMut(&mut Toy)) {
        self.leftover += seconds.clamp(0.0, MAX_FRAME);
        while self.leftover >= STEP {
            self.leftover -= STEP;
            self.step();
            after(self);
        }
    }

    fn inside(&self, p: Vec2) -> Vec2 {
        let r = self.body.radius;
        // min before max: also works if the area is smaller than the ball
        let x = p.x.min(self.size.x - r).max(r);
        // Nothing stops a ball that is leaving, except the floor.
        let x = if self.leaving.is_some() { p.x } else { x };
        vec2(x, p.y.min(self.size.y - r).max(r))
    }

    fn step(&mut self) {
        if let Some(shot) = &mut self.shot {
            shot.age += STEP;
        }
        self.kicked -= STEP;
        self.glide();
        if self.is_yo_yo() {
            let still = self.step_yo_yo();
            self.still_for = if still { self.still_for + STEP } else { 0.0 };
            return;
        }
        let mut acc = Vec2::default();
        let to_anchor = self.anchor - self.pos;
        let dist = to_anchor.length().max(0.001);
        let up = to_anchor * (1.0 / dist);
        let stretch = dist - self.full_reach();
        let tied = self.set.roped && self.leaving.is_none();
        let taut = tied && stretch > -2.0;
        self.on_floor = false;

        if self.drag.is_none() {
            let body = self.body;
            let speed = self.vel.length();
            // A balloon whizzes off before the air gets hold of it.
            let wind = if self.kicked > 0.0 {
                body.wind.min(KICKED_WIND)
            } else if self.slings() {
                body.wind.min(WHIZZES)
            } else {
                body.wind
            };
            let drag = body.drag + wind * speed + if speed < 40.0 { SLOW_DRAG } else { 0.0 };
            acc = vec2(0.0, GRAVITY * body.weight) - self.vel * drag;
            if tied && stretch > 0.0 {
                // A rope pulls but never pushes.
                let stiffness = self.stiffness();
                let brakes = if self.slings() { SLING_BRAKES } else { ROPE_BRAKES };
                let damping = 2.0 * brakes * (stiffness * body.mass).sqrt();
                let pull = stretch * stiffness - self.vel.dot(up) * damping;
                acc = acc + up * (pull.max(0.0) / body.mass);
            }
            if let Some(leaving) = self.leaving.filter(|_| body.weight < 1.0) {
                // A draught, or a balloon would never get anywhere.
                let draught = if leaving.hurry { 4.0 } else { 0.8 };
                self.vel.x += (leaving.side * body.away - self.vel.x) * draught * STEP;
            }
            self.vel = (self.vel + acc * STEP).limited(MAX_SPEED);
            self.pos = self.pos + self.vel * STEP;
            self.bounce();
            if self.on_floor {
                acc.y = 0.0;
                if let Some(leaving) = &mut self.leaving {
                    leaving.hurry |= self.shot.is_some();
                }
                let goal = self.leaving.map_or(0.0, |l| l.side * body.away);
                let rolling = self.leaving.map_or(body.roll, |l| if l.hurry { 6.0 } else { 1.5 });
                self.vel.x += (goal - self.vel.x) * rolling * STEP;
            }
        }

        if self.on_floor && (self.vel.x.abs() > 5.0 || !tied) {
            self.spin = self.vel.x / self.body.radius;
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

        let rope_speed = if self.set.roped && !self.ghost { self.step_rope(taut) } else { 0.0 };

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
        let keep = (self.body.bounce * self.set.bounce).min(0.92);
        let p = self.inside(self.pos);
        if p.x != self.pos.x {
            let side = (self.pos.x - p.x).signum(); // 1 is the right wall
            if self.vel.x * side > 0.0 {
                self.bumps += 1;
                self.spin = -side * self.vel.y / self.body.radius;
                self.vel = vec2(-self.vel.x * keep, self.vel.y * WALL_GRIP);
            }
        }
        if p.y != self.pos.y {
            let side = (self.pos.y - p.y).signum(); // 1 is the floor
            if self.vel.y * side > 0.0 {
                self.bumps += 1;
                self.spin = side * self.vel.x / self.body.radius;
                self.vel = vec2(self.vel.x * WALL_GRIP, -self.vel.y * keep);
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
            Some(gone) => self.free_rope() * (1.0 - gone),
            None => self.free_rope().max(span.length()),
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
                if !taut && cut.is_none() && len < self.body.radius + 2.0 {
                    p.pos = self.pos + out * ((self.body.radius + 2.0) / len);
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

/// Usually on the right, where it is less in the way. In the game it starts in
/// the middle and moves on from there.
fn anchor(width: f32, set: &Settings) -> Vec2 {
    vec2(width * if set.buzzers && set.roped { 0.5 } else { 0.75 }, 0.0)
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
    use crate::settings::Design;

    const W: f32 = 1975.0;
    const H: f32 = 1200.0;
    const SET: Settings = Settings { buzzers: false, ..Settings::DEFAULT };
    const RADIUS: f32 = SET.design.body().radius;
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
        std::thread::scope(|threads| {
            for design in Design::ALL {
                threads.spawn(move || comes_to_rest(design));
            }
        });
    }

    fn comes_to_rest(design: Design) {
        for bounce in [0.0, 1.0, 2.0] {
            for rope_length in [60.0, 800.0] {
                for rope_stiffness in [0.0, 1.0] {
                    for roped in [true, false] {
                        let set =
                            Settings { design, bounce, roped, rope_length, rope_stiffness, ..SET };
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
                design: Design::ALL[i / 5 % 9],
                rope_length: 60.0 + 740.0 * (1.0 - f),
                roped: i % 7 != 0,
                ..SET
            });
            run(&mut toy, 0.05);
        }
    }

    #[test]
    fn a_cut_toy_rolls_out_of_the_screen() {
        for design in Design::ALL {
            for by in [vec2(0.0, 0.0), vec2(-900.0, 0.0), vec2(200.0, -200.0)] {
                let mut toy = Toy::new(W, H, Settings { design, roped: by.x != 200.0, ..SET });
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
                    assert!(toy.ball().y <= H - toy.radius());
                    assert!(!toy.is_asleep());
                    assert!(time < 15.0, "{design:?} takes too long: {:?}", toy.ball());
                }
                assert!(on_floor || by.x != 0.0 || design == Design::Balloon, "should roll");
                assert!(toy.rope().all(|p| p.y < 5.0), "the rope is pulled up");
            }
        }
    }

    /// Without a rope, from a height of 800: time to the floor, height of the
    /// first jump, time until it lies still.
    fn drop(design: Design) -> (f32, f32, f32) {
        let mut toy = Toy::new(W, H, Settings { design, roped: false, ..SET });
        (toy.pos.y, toy.vel) = (H - toy.radius() - 800.0, Vec2::default());
        let (mut time, mut landed, mut jump) = (0.0, 0.0, 0.0_f32);
        while !toy.is_asleep() && time < 60.0 {
            toy.advance(STEP * 1.001);
            time += STEP;
            let height = H - toy.radius() - toy.ball().y;
            if landed == 0.0 && height <= 0.0 {
                landed = time;
            } else if landed > 0.0 {
                jump = jump.max(height);
            }
        }
        (landed, jump, time)
    }

    #[test]
    fn each_falls_and_jumps_after_its_nature() {
        let of = |d| {
            let result = drop(d);
            println!(
                "{d:?}: floor after {:.2} s, jumps {:.0}, still after {:.1} s",
                result.0, result.1, result.2
            );
            result
        };
        let [table, tennis, basket, foot, eight, balloon, yoyo, donut, tyre] = Design::ALL.map(of);
        assert!(balloon.0 > 3.0 * basket.0, "a balloon sinks");
        assert!(table.0 > eight.0, "the air holds a table tennis ball up");
        for lively in [table, tennis, basket, foot] {
            assert!(lively.1 > 2.5 * eight.1.max(donut.1).max(yoyo.1));
        }
        assert!(basket.1 > foot.1 && basket.1 > tennis.1 && basket.1 > tyre.1);
        assert!(donut.1 < 20.0, "dough does not jump");
    }

    #[test]
    fn heavy_ones_stretch_the_rope_more() {
        let rests = |design| {
            let mut toy = Toy::new(W, H, Settings { design, ..SET });
            run(&mut toy, 60.0);
            toy.ball().y - toy.full_reach()
        };
        let [table, .., tyre] = Design::ALL.map(rests);
        assert!(table < 12.0 && tyre > 50.0, "{table} {tyre}");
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

    /// Hours of a child at the mouse: everything at any time in any order.
    #[test]
    fn survives_wild_use() {
        std::thread::scope(|threads| {
            for seed in 1..=8u64 {
                threads.spawn(move || wild_use(seed));
            }
        });
    }

    fn wild_use(mut seed: u64) {
        let mut random = move |n: u32| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as u32 % n
        };
        let mut set = SET;
        let mut size = vec2(W, H);
        let mut toy = Toy::new(size.x, size.y, set);
        let mut course = crate::course::Course::new(1);
        course.new_ball(&mut toy);
        let mut now = 0.0;
        for _ in 0..12_000 {
            now += random(100) as f64 / 1000.0;
            let mouse = vec2(random(5000) as f32 - 1000.0, random(4000) as f32 - 1000.0);
            match random(40) {
                0 => {
                    set = Settings {
                        design: Design::ALL[random(9) as usize],
                        bounce: random(3) as f32,
                        roped: random(4) > 0,
                        rope_length: 60.0 + random(741) as f32,
                        rope_stiffness: random(2) as f32,
                        // Rarely, as every search for places takes its time.
                        buzzers: random(20) == 0,
                        ..SET
                    };
                    toy.apply(set);
                }
                1 => {
                    // From a tiny window to a wall of screens.
                    size = vec2(1.0 + random(8000) as f32, 1.0 + random(4000) as f32);
                    toy.resize(size.x, size.y);
                    course.fit(&toy);
                }
                2 if random(10) == 0 => toy.cut(),
                3..=6 => {
                    toy.grab(toy.ball(), now);
                }
                7..=9 => toy.let_go(now),
                10..=20 => toy.drag_to(mouse, now),
                _ => course.advance(Some(&mut toy), random(300) as f32 / 1000.0),
            }
            let area = crate::draw::area(&toy, 1.75, size.x as i32, size.y as i32);
            assert!(area.x >= 0 && area.x + area.width <= size.x as i32);
            assert!(area.y >= 0 && area.y + area.height <= size.y as i32);
            let all =
                toy.rope().chain([toy.ball(), toy.ring(), toy.vel, vec2(toy.angle, toy.spin)]);
            for p in all {
                assert!(p.x.is_finite() && p.y.is_finite(), "{set:?} {size:?}");
                assert!(p.length() < 100_000.0, "{p:?} {set:?} {size:?}");
            }
            if toy.is_gone() {
                toy = Toy::new(size.x, size.y, set);
                course.new_ball(&mut toy);
            }
        }
    }
}
