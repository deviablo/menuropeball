//! The yo-yo. Its string does not stretch and is never loose: it winds up
//! around the axle. The yo-yo runs down, turns at the end and climbs up again
//! by its own spin, a little less high every time. A tap gives it the tug with
//! which a hand keeps it going.

use super::{GRAVITY, SHOT_WAY, SLOW_DRAG, STEP, Toy, Vec2, vec2};

/// Most of the weight goes into turning it, so it falls slowly.
const PULL: f32 = 0.28;
/// How much of its speed is left after turning at the end of the string.
const RETURN: f32 = 0.93;
/// Too slow to climb: it stays at the end.
const TOO_SLOW: f32 = 45.0;
const SWING_DRAG: f32 = 0.9;
/// How fast a string is wound up that is suddenly too long.
const REEL_IN: f32 = 1500.0;
const FASTEST: f32 = 1800.0;
/// In the game it shoots up its string when it was pulled and let go.
const SHOOTS_UP: f32 = 1000.0;

/// A press this short that hardly moves is a tap.
const TAP_TIME: f64 = 0.25;
const TAP_WAY: f32 = 8.0;

/// The yo-yo's own part of the state.
#[derive(Clone, Copy)]
pub(super) struct Spool {
    /// String between the anchor and the axle.
    pub out: f32,
    /// How fast it gets longer; less than 0 while climbing.
    pub speed: f32,
    /// Which way it turns. Changes at the top, not at the end of the string:
    /// there it keeps its spin, and just that winds it up again.
    turn: f32,
}

impl Spool {
    pub fn new(out: f32) -> Spool {
        Spool { out, speed: 0.0, turn: 1.0 }
    }
}

impl Toy {
    pub(super) fn is_yo_yo(&self) -> bool {
        self.body.reel && self.set.roped && self.leaving.is_none()
    }

    /// All of the string, but never down to the floor.
    pub(super) fn whole_string(&self) -> f32 {
        self.full_reach().min(self.size.y - self.body.radius).max(self.wound_up())
    }

    /// This much always stays visible.
    fn wound_up(&self) -> f32 {
        self.body.radius * 1.2
    }

    /// Where the hand can take it: not farther than the string allows.
    pub(super) fn within_string(&self, p: Vec2) -> Vec2 {
        let away = p - self.anchor;
        let (dist, whole) = (away.length(), self.whole_string());
        if dist <= whole {
            return p;
        }
        let (p, r) = (self.anchor + away * (whole / dist), self.body.radius);
        if p.y >= r || whole <= r {
            return p;
        }
        // Along the upper edge of the screen.
        self.anchor + vec2((whole * whole - r * r).sqrt() * away.x.signum(), r)
    }

    /// `pressed` is how long it was held, `way` how far the mouse went.
    pub(super) fn release_yo_yo(&mut self, pressed: f64, way: f32) {
        let away = self.pos - self.anchor;
        let dist = away.length().max(0.001);
        let speed = self.vel.dot(away) / dist;
        self.spool.out = dist;
        self.spool.speed = if pressed < TAP_TIME && way < TAP_WAY {
            // The tug: just enough to come up to the hand.
            -(2.0 * GRAVITY * PULL * (dist - self.wound_up()).max(0.0)).sqrt()
        } else if self.set.buzzers && way >= SHOT_WAY && speed.abs() < 300.0 {
            -SHOOTS_UP
        } else {
            speed.clamp(-FASTEST, FASTEST)
        };
    }

    /// One step on the string. Returns whether it is still.
    pub(super) fn step_yo_yo(&mut self) -> bool {
        let away = self.pos - self.anchor;
        let dist = away.length().max(0.001);
        let along = away * (1.0 / dist);
        let across = vec2(along.y, -along.x);
        self.on_floor = false;

        let mut swing = self.vel.dot(across);
        let mut push = 0.0;
        if self.is_held() {
            self.spool.out = dist;
            self.spool.speed = 0.0;
            self.vel = Vec2::default();
            self.spin *= 1.0 - 8.0 * STEP;
        } else {
            self.run_string(dist, along.y);
            let drag = SWING_DRAG + if swing.abs() < 40.0 { SLOW_DRAG } else { 0.0 };
            push = GRAVITY * across.y - swing * drag;
            swing = (swing + push * STEP).clamp(-FASTEST, FASTEST);

            let way = along * dist + across * (swing * STEP);
            let goal = self.anchor + way * (self.spool.out / way.length().max(0.001));
            self.pos = self.inside(goal);
            if self.pos.x != goal.x {
                swing *= -self.body.bounce;
                self.bumps += 1;
            }
            self.vel = along * self.spool.speed + across * swing;

            let goal = self.spool.turn * self.spool.speed.abs() / self.body.radius;
            self.spin += (goal - self.spin) * 30.0 * STEP;
        }
        self.angle += self.spin * STEP;

        // The string is always straight.
        let (last, span) = (self.rope.len() - 1, self.pos - self.anchor);
        for (i, p) in self.rope.iter_mut().enumerate() {
            p.prev = p.pos;
            p.pos = self.anchor + span * (i as f32 / last as f32);
        }
        self.spool.speed == 0.0 && swing.abs() < 3.0 && push.abs() < 60.0 && self.spin.abs() < 0.05
    }

    /// `down` is 1 if the string hangs straight down.
    fn run_string(&mut self, dist: f32, down: f32) {
        let (top, whole) = (self.wound_up(), self.whole_string());
        let spool = &mut self.spool;
        spool.out = dist;
        if dist > whole + 1.0 {
            // It has just been tied to a shorter string.
            spool.out = (dist - REEL_IN * STEP).max(whole);
            spool.speed = 0.0;
            return;
        }
        if dist >= whole - 0.01 && spool.speed == 0.0 {
            spool.out = whole;
            return; // hangs at the end until someone tugs
        }
        let before = spool.speed;
        spool.speed += GRAVITY * PULL * down * STEP;
        if before < 0.0 && spool.speed >= 0.0 {
            spool.turn = -spool.turn;
        }
        spool.out += spool.speed * STEP;
        if spool.out >= whole {
            spool.out = whole;
            spool.speed *= -RETURN;
            if spool.speed > -TOO_SLOW {
                spool.speed = 0.0;
            }
        } else if spool.out <= top {
            spool.out = top;
            if spool.speed < 0.0 {
                spool.speed = 0.0;
                spool.turn = -spool.turn;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{Design, Settings};

    const W: f32 = 1975.0;
    const H: f32 = 1200.0;
    const FRAME: f32 = 1.0 / 60.0;

    fn new() -> Toy {
        Toy::new(W, H, Settings { design: Design::YoYo, buzzers: false, ..Settings::DEFAULT })
    }

    /// Returns the highest and lowest place on the way.
    fn run(toy: &mut Toy, seconds: f32) -> (f32, f32) {
        let mut range = (f32::MAX, 0.0_f32);
        for _ in 0..(seconds / FRAME) as usize {
            toy.advance(FRAME);
            let y = toy.ball().y;
            range = (range.0.min(y), range.1.max(y));
            let dist = (toy.ball() - toy.anchor).length();
            assert!(dist <= toy.whole_string() + 0.1, "the string stretches: {dist}");
        }
        range
    }

    #[test]
    fn runs_up_and_down_until_it_hangs() {
        let mut toy = new();
        let (mut turns, mut before, mut time) = (Vec::new(), 1.0_f32, 0.0);
        while !toy.is_asleep() && time < 60.0 {
            toy.advance(FRAME);
            time += FRAME;
            if before < 0.0 && toy.spool.speed >= 0.0 {
                turns.push(toy.ball().y);
            }
            before = toy.spool.speed;
        }
        println!("{} times up in {time:.1} s, to {:.0?}", turns.len(), turns);
        assert!(turns.len() > 10 && (10.0..40.0).contains(&time));
        assert!(turns[0] < 0.35 * toy.whole_string(), "comes up nearly to the hand");
        assert!(turns.windows(2).all(|t| t[1] >= t[0] - 1.0), "a little less every time");
        assert!((toy.ball().y - toy.whole_string()).abs() < 1.0);
    }

    #[test]
    fn a_tap_brings_it_up_again() {
        let mut toy = new();
        run(&mut toy, 60.0);
        assert!(toy.is_asleep());
        toy.grab(toy.ball(), 1.0);
        toy.let_go(1.1);
        let (top, _) = run(&mut toy, 1.5);
        assert!(top < 2.0 * toy.wound_up(), "only up to {top}");
        // But holding it for long and letting go is no tug.
        run(&mut toy, 60.0);
        toy.grab(toy.ball(), 1.0);
        toy.let_go(3.0);
        let (top, _) = run(&mut toy, 1.0);
        assert!(top > toy.whole_string() - 1.0);
    }

    #[test]
    fn the_hand_winds_it_up_and_cannot_stretch_it() {
        let mut toy = new();
        run(&mut toy, 60.0);
        toy.grab(toy.ball(), 0.0);
        toy.drag_to(vec2(100.0, 1100.0), 0.5);
        assert!((toy.ball() - toy.anchor).length() <= toy.whole_string() + 0.1);
        toy.drag_to(toy.anchor + vec2(0.0, 80.0), 1.0);
        run(&mut toy, 0.5);
        assert_eq!(toy.ball().y, 80.0);
        toy.let_go(2.0);
        let (_, low) = run(&mut toy, 1.0);
        assert!((low - toy.whole_string()).abs() < 5.0, "runs down to the end: {low}");
    }

    #[test]
    fn thrown_down_it_is_faster() {
        let time = |throw: f32| {
            let mut toy = new();
            toy.grab(toy.ball(), 0.0);
            for i in 1..=5 {
                let y = 30.0 + throw * i as f32;
                toy.drag_to(toy.anchor + vec2(0.0, y), i as f64 * 0.016);
            }
            toy.let_go(0.4_f64.min(if throw > 0.0 { 0.085 } else { 0.4 }));
            let mut time = 0.0;
            while toy.spool.speed >= 0.0 && time < 5.0 {
                toy.advance(FRAME);
                time += FRAME;
            }
            time
        };
        assert!(time(12.0) < 0.5 * time(0.0), "{} {}", time(12.0), time(0.0));
    }

    #[test]
    fn swings_and_comes_to_rest_below_the_anchor() {
        let mut toy = new();
        run(&mut toy, 60.0);
        toy.grab(toy.ball(), 0.0);
        toy.drag_to(toy.anchor + vec2(-200.0, 60.0), 0.5);
        toy.let_go(1.0);
        run(&mut toy, 60.0);
        assert!(toy.is_asleep());
        assert!((toy.ball().x - toy.anchor.x).abs() < 2.0);
    }

    #[test]
    fn a_ball_from_the_floor_is_reeled_in() {
        let set =
            Settings { design: Design::YoYo, roped: false, buzzers: false, ..Settings::DEFAULT };
        let mut toy = Toy::new(W, H, set);
        for _ in 0..600 {
            toy.advance(FRAME);
        }
        assert!(toy.is_asleep());
        toy.apply(Settings { roped: true, ..set });
        let before = toy.ball();
        toy.advance(FRAME);
        assert!((toy.ball() - before).length() < 40.0, "must not jump");
        for _ in 0..3600 {
            toy.advance(FRAME);
        }
        assert!(toy.is_asleep());
        assert!((toy.ball().y - toy.whole_string()).abs() < 1.0);
    }
}
