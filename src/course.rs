//! The game around the ball: a buzzer to hit, confetti and the streak.
//!
//! The buzzer sits on the upper edge of the screen, and only where a shot has
//! been seen to arrive: ghosts of the ball are pulled to random places and let
//! go to see what they hit. After every hit it moves on, and the rope glides
//! along the edge to where the buzzer can be reached without cutting it.

use crate::physics::{Toy, Vec2, vec2};
use crate::settings::Settings;
use std::thread::{self, JoinHandle};

/// Of the button that is to be hit.
pub const BUTTON: f32 = 28.0;
/// From the middle of the button to the back of its housing.
pub const DEPTH: f32 = 20.0;
/// All of a buzzer is within this distance from its middle.
pub const AROUND: f32 = 52.0;

/// A slower ball only passes by. Less for a balloon.
const HARD: f32 = 260.0;
/// The ball has to be let go this far away, or it would be no art.
const RUN_UP: f32 = 200.0;
/// How much farther than the rope reaches the ghosts are pulled, at most.
const PULL: f32 = 900.0;
/// So many to look for places, and so many more to see how hard those are.
const SCOUTS: usize = 200;
const GHOSTS: usize = 400;
const GHOST_TIME: f32 = 2.0;
const GHOST_STEP: f32 = 1.0 / 120.0;
/// How many of all shots may hit, at least and at most: neither luck nor a
/// matter of course. The others are for odd ropes that have no such place.
const SHARES: [(f32, f32); 4] = [(0.02, 0.06), (0.02, 0.12), (0.015, 0.25), (0.008, 1.0)];
const ATTEMPTS: usize = 10;
/// From the rope to the middle of the button. The ball hangs far below it.
const BESIDE: f32 = 75.0;
/// A good shot can be repeated: so far is an unsteady hand off, and so many of
/// its shots have to hit as well.
const OFF_PLACE: f32 = 12.0;
const TRIES: usize = 24;
const FAIR: f32 = 0.4;
/// A new place is at least this far from the one before.
const MOVES: f32 = 150.0;

const APPEARS: f32 = 0.25;
/// How long a buzzer stays lit after a hit, and when it is gone.
const LIT: f32 = 1.1;
const GONE: f32 = 1.3;

const CONFETTI: usize = 130;
const SPARKS: usize = 30;
const CONFETTI_TIME: f32 = 3.0;
const FADES: f32 = 0.6;
const COLOURS: [u32; 6] = [0xf94144, 0xf9c74f, 0x43aa8b, 0x4d96ff, 0xf48fb7, 0x9b5de5];
const GOLD: [u32; 4] = [0xffd34d, 0xf5b301, 0xfff0a8, 0xe0962e];

const LABEL_TIME: f32 = 1.8;

#[derive(Clone, Debug)]
pub struct Buzzer {
    /// The middle of the button.
    pub pos: Vec2,
    /// Where its front looks to, of length 1.
    pub front: Vec2,
    age: f32,
    /// Seconds since it was hit.
    hit: Option<f32>,
    /// Where the rope hangs to hit it.
    hook: Vec2,
    /// From where a ghost has hit it.
    #[cfg_attr(not(test), allow(dead_code))]
    from: Vec2,
}

impl Buzzer {
    pub fn is_lit(&self) -> bool {
        self.hit.is_some()
    }

    /// 0 is not there, 1 is all there.
    pub fn size(&self) -> f32 {
        let leaves = self.hit.map_or(1.0, |t| ((GONE - t) / (GONE - LIT)).clamp(0.0, 1.0));
        (self.age / APPEARS).min(1.0) * leaves
    }

    /// How far the button is pushed in, 0 to 1.
    pub fn pushed(&self) -> f32 {
        self.hit.map_or(0.0, |t| if t < 0.3 { 1.0 } else { (1.0 - (t - 0.3) / 0.2).max(0.0) })
    }

    fn moves(&self) -> bool {
        self.hit.is_some() || self.age < APPEARS
    }
}

#[derive(Clone, Debug)]
pub struct Piece {
    pub pos: Vec2,
    vel: Vec2,
    /// Long and short side.
    pub size: Vec2,
    pub angle: f32,
    spin: f32,
    /// It tumbles and so shows more or less of itself.
    pub tilt: f32,
    pub colour: u32,
    age: f32,
}

impl Piece {
    pub fn alpha(&self) -> f32 {
        ((CONFETTI_TIME - self.age) / FADES).clamp(0.0, 1.0)
    }
}

/// How many shots in a row have hit, for a moment next to the buzzer.
#[derive(Clone, Copy, Debug)]
pub struct Label {
    pub streak: u32,
    pub pos: Vec2,
    age: f32,
}

impl Label {
    pub fn alpha(&self) -> f32 {
        (self.age / 0.15).min(1.0) * ((LABEL_TIME - self.age) / 0.5).clamp(0.0, 1.0)
    }
}

struct Search {
    fits: (Vec2, Settings),
    scout: JoinHandle<(Option<Buzzer>, u64)>,
}

pub struct Course {
    /// None if no shot gets to the edge, or while the next place is looked for.
    buzzer: Option<Buzzer>,
    /// Appears when the rope has arrived.
    next: Option<Buzzer>,
    /// Where the rope hangs in the game.
    hook: Option<Vec2>,
    confetti: Vec<Piece>,
    label: Option<Label>,
    streak: u32,
    /// The shot in the air, by its number.
    shot: Option<u32>,
    /// The last shot that is over.
    done: Option<u32>,
    /// What the buzzer was placed for.
    fits: Option<(Vec2, Settings)>,
    /// Where it was before.
    old: Option<Vec2>,
    /// Finding a place takes some pictures, so it is done on the side.
    search: Option<Search>,
    /// There is no place for one.
    in_vain: bool,
    seed: u64,
}

impl Course {
    pub fn new(seed: u64) -> Course {
        Course {
            buzzer: None,
            next: None,
            hook: None,
            confetti: Vec::new(),
            label: None,
            streak: 0,
            shot: None,
            done: None,
            fits: None,
            old: None,
            search: None,
            in_vain: false,
            seed,
        }
    }

    pub fn buzzer(&self) -> Option<&Buzzer> {
        self.buzzer.as_ref()
    }

    pub fn confetti(&self) -> &[Piece] {
        &self.confetti
    }

    pub fn label(&self) -> Option<Label> {
        self.label
    }

    /// Finds a place for the buzzer with this ball, if there is none yet.
    pub fn fit(&mut self, toy: &Toy) {
        // The colour of the rope makes no difference.
        let set = Settings { rope_colour: 0, ..*toy.settings() };
        let fits = (toy.size(), set);
        if self.fits == Some(fits) {
            return;
        }
        self.fits = Some(fits);
        (self.buzzer, self.next, self.old) = (None, None, None);
        self.in_vain = false;
        if !self.is_on() {
            self.streak = 0;
            self.hook = None;
        }
        self.look_for_a_place();
    }

    fn is_on(&self) -> bool {
        self.fits.is_some_and(|(_, set)| set.buzzers && set.roped)
    }

    /// Takes what was found, or sends someone out to search.
    fn look_for_a_place(&mut self) {
        // The tests must not depend on how fast the computer is.
        if self.search.as_ref().is_some_and(|s| s.scout.is_finished() || cfg!(test)) {
            let search = self.search.take().unwrap();
            if let Ok((found, seed)) = search.scout.join()
                && self.fits == Some(search.fits)
                && self.is_on()
            {
                self.seed = seed;
                self.in_vain = found.is_none();
                self.next = found;
            }
        }
        let gap = self.buzzer.is_none() && self.next.is_none() && !self.in_vain;
        let Some(fits) = self.fits.filter(|_| gap && self.is_on() && self.search.is_none()) else {
            return;
        };
        let (seed, old) = (self.seed, self.old);
        let scout = thread::spawn(move || {
            let mut scout = Course { fits: Some(fits), old, ..Course::new(seed) };
            (scout.place(), scout.seed)
        });
        self.search = Some(Search { fits, scout });
        if cfg!(test) {
            self.look_for_a_place();
        }
    }

    /// Takes the rope to where the next buzzer can be hit from.
    fn move_rope(&mut self, toy: &mut Toy) {
        let Some(next) = &self.next else { return };
        toy.hang_at(next.hook);
        if toy.anchor() == next.hook {
            self.appear();
        }
    }

    fn appear(&mut self) {
        if let Some(next) = self.next.take() {
            self.hook = Some(next.hook);
            self.buzzer = Some(next);
        }
    }

    fn clear_place(&mut self) {
        self.old = self.buzzer.take().map(|b| b.pos);
        self.in_vain = false;
    }

    /// A new ball on the rope. The streak goes on.
    pub fn new_ball(&mut self, toy: &mut Toy) {
        self.finish_shot();
        self.done = None;
        self.in_vain = false;
        self.fit(toy);
        self.appear();
        if let Some(hook) = self.hook {
            toy.start_at(hook);
        }
    }

    /// Nothing is to be seen any more.
    pub fn hide(&mut self) {
        self.confetti.clear();
        self.label = None;
        if self.buzzer.as_ref().is_some_and(Buzzer::is_lit) {
            self.clear_place();
        }
    }

    /// From where a ghost has hit the buzzer.
    #[cfg(test)]
    pub fn aim(&self) -> Option<Vec2> {
        self.buzzer.as_ref().map(|b| b.from)
    }

    /// Its rope was cut on the way to the buzzer, so there has to be a new ball.
    pub fn wants_new_ball(&self, toy: &Toy) -> bool {
        toy.shot().is_some() && self.is_on()
    }

    /// Something moves, apart from the ball.
    pub fn is_moving(&self) -> bool {
        !self.confetti.is_empty()
            || self.label.is_some()
            || self.search.is_some()
            || self.buzzer.as_ref().is_some_and(Buzzer::moves)
    }

    /// The ball has come to rest or is taken again: this shot has missed.
    pub fn finish_shot(&mut self) {
        if let Some(number) = self.shot.take() {
            self.done = Some(number);
            self.streak = 0;
        }
    }

    /// Moves everything, also the ball.
    pub fn advance(&mut self, mut toy: Option<&mut Toy>, seconds: f32) {
        let seconds = seconds.clamp(0.0, 0.05);
        if let Some(toy) = &mut toy {
            toy.advance_with(seconds, |toy| self.look_for_hits(toy));
            if toy.is_asleep() {
                self.finish_shot();
            }
        }
        if let Some(buzzer) = &mut self.buzzer {
            buzzer.age += seconds;
            if let Some(time) = &mut buzzer.hit {
                *time += seconds;
                if *time > GONE {
                    self.clear_place();
                }
            }
        }
        self.look_for_a_place();
        if let Some(toy) = toy {
            self.move_rope(toy);
        }
        for p in &mut self.confetti {
            p.age += seconds;
            // Paper soon falls at an even speed and sways.
            let sway = (p.age * 4.0 + p.spin).sin() * 60.0;
            p.vel.x += (sway - p.vel.x) * 2.5 * seconds;
            p.vel.y += (430.0 - p.vel.y) * 2.5 * seconds;
            p.pos = p.pos + p.vel * seconds;
            p.angle += p.spin * seconds;
            p.tilt = (p.age * 7.0 + p.spin * 3.0).cos();
        }
        let floor = self.fits.map_or(0.0, |(size, _)| size.y);
        self.confetti.retain(|p| p.age < CONFETTI_TIME && p.pos.y < floor + 20.0);
        if let Some(label) = &mut self.label {
            label.age += seconds;
            label.pos.y -= 18.0 * seconds;
        }
        self.label = self.label.filter(|l| l.age < LABEL_TIME);
    }

    fn look_for_hits(&mut self, toy: &mut Toy) {
        let number = toy.shot().map(|s| s.number).filter(|n| Some(*n) != self.done);
        if number != self.shot {
            self.finish_shot();
            self.shot = number;
        }
        let Some(shot) = toy.shot().filter(|_| self.shot.is_some()) else { return };
        let Some(buzzer) = &mut self.buzzer else { return };
        let far = (shot.from - buzzer.pos).length() >= run_up(toy);
        if buzzer.moves() || !far || !strikes(toy, buzzer.pos) {
            return;
        }
        buzzer.hit = Some(0.0);
        let (pos, front) = (buzzer.pos, buzzer.front);
        toy.push_off(pos, front);
        // This shot is over, and it was a good one.
        self.done = self.shot.take();
        self.celebrate(pos, front, toy.is_leaving());
    }

    fn celebrate(&mut self, pos: Vec2, front: Vec2, trick: bool) {
        self.streak += 1;
        if self.streak > 1 {
            self.label = Some(Label { streak: self.streak, pos, age: 0.0 });
        }
        let size = self.fits.map_or(vec2(0.0, 0.0), |(size, _)| size);
        let colours: &[u32] = if trick { &GOLD } else { &COLOURS };
        for _ in 0..CONFETTI {
            let at = vec2(self.random(0.0, size.x), self.random(-420.0, -10.0));
            let vel = vec2(0.0, self.random(300.0, 700.0));
            self.throw_piece(at, vel, colours);
        }
        for _ in 0..SPARKS {
            let across = vec2(-front.y, front.x);
            let vel = front * self.random(150.0, 700.0) + across * self.random(-350.0, 350.0);
            self.throw_piece(pos, vel, colours);
        }
    }

    fn throw_piece(&mut self, pos: Vec2, vel: Vec2, colours: &[u32]) {
        // Two hits shortly after each other are enough.
        if self.confetti.len() >= CONFETTI * 3 {
            return;
        }
        let piece = Piece {
            pos,
            vel,
            size: vec2(self.random(8.0, 13.0), self.random(5.0, 8.0)),
            angle: self.random(0.0, 6.0),
            spin: self.random(-6.0, 6.0),
            tilt: 1.0,
            colour: colours[self.random(0.0, colours.len() as f32) as usize % colours.len()],
            age: 0.0,
        };
        self.confetti.push(piece);
    }

    fn random(&mut self, from: f32, to: f32) -> f32 {
        self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        from + (to - from) * ((self.seed >> 40) as f32 / (1u32 << 24) as f32)
    }

    /// Finds the next place, if possible well away from the one before.
    fn place(&mut self) -> Option<Buzzer> {
        for elsewhere in [true, false] {
            for shares in SHARES {
                let place = (0..ATTEMPTS).find_map(|_| self.try_to_place(shares, elsewhere));
                if place.is_some() {
                    return place;
                }
            }
            if self.old.is_none() {
                break;
            }
        }
        None
    }

    fn try_to_place(&mut self, (least, most): (f32, f32), elsewhere: bool) -> Option<Buzzer> {
        let (size, set) = self.fits?;
        let old = self.old.filter(|_| elsewhere);
        let hook = vec2(self.random(0.1, 0.9) * size.x, 0.0);
        let mut found: Vec<(Vec2, Vec2, u32)> = Vec::new();
        for _ in 0..SCOUTS {
            let ghost = Toy::ghost(size, set, hook, self.pull(hook));
            let from = ghost.ball();
            let place = follow(ghost).filter(|p| old.is_none_or(|old| (*p - old).length() > MOVES));
            found.extend(place.map(|pos| (pos, from, 0)));
        }
        if found.is_empty() {
            return None;
        }
        // Spread over all of the way the ball can get, or it would nearly always
        // be where most of the ghosts arrive.
        found.sort_by(|a, b| a.0.x.total_cmp(&b.0.x));
        let (first, last) = (found[0].0.x, found[found.len() - 1].0.x);
        let mut spread: Vec<(Vec2, Vec2, u32)> = Vec::new();
        for _ in 0..10 {
            let x = self.random(first, last + 0.1);
            let near = found.iter().min_by(|a, b| (a.0.x - x).abs().total_cmp(&(b.0.x - x).abs()));
            spread.extend(near.copied());
        }
        let mut found = spread;
        for _ in 0..GHOSTS {
            let mut ghost = Toy::ghost(size, set, hook, self.pull(hook));
            let from = ghost.ball();
            let mut open: Vec<usize> = (0..found.len())
                .filter(|i| (from - found[*i].0).length() >= run_up(&ghost))
                .collect();
            for _ in 0..steps(&ghost) {
                ghost.advance(GHOST_STEP);
                open.retain(|i| {
                    let hit = strikes(&ghost, found[*i].0);
                    found[*i].2 += hit as u32;
                    !hit
                });
            }
        }
        found.into_iter().find_map(|(pos, from, hits)| {
            let share = hits as f32 / GHOSTS as f32;
            let fair = (least..=most).contains(&share) && self.is_fair(pos, hook, from);
            fair.then_some(Buzzer { pos, front: vec2(0.0, 1.0), age: 0.0, hit: None, hook, from })
        })
    }

    /// Somewhere a hand might take the ball: on the screen, not too far away.
    fn pull(&mut self, hook: Vec2) -> Vec2 {
        let Some((size, set)) = self.fits else { return Vec2::default() };
        let toy = Toy::new(size.x, size.y, set);
        let (middle, far) = (hook.x, toy.full_reach() + PULL);
        let x = self.random((middle - far).max(0.0), (middle + far).min(size.x));
        vec2(x, self.random(0.0, far.min(size.y)))
    }

    fn is_fair(&mut self, pos: Vec2, hook: Vec2, from: Vec2) -> bool {
        let Some((size, set)) = self.fits else { return false };
        let hits = (0..TRIES).filter(|_| {
            let mut off = || self.random(-OFF_PLACE, OFF_PLACE);
            let from = from + vec2(off(), off());
            arrives(Toy::ghost(size, set, hook, from), None, pos)
        });
        hits.count() as f32 >= FAIR * TRIES as f32
    }
}

/// Of a ghost until it is given up.
fn steps(ghost: &Toy) -> usize {
    (GHOST_TIME / ghost.weight() / GHOST_STEP) as usize
}

/// Whether this ghost hits a buzzer there, also after touching other edges.
fn arrives(mut ghost: Toy, cut: Option<f32>, pos: Vec2) -> bool {
    (0..steps(&ghost)).any(|i| {
        if cut.is_some_and(|cut| i as f32 * GHOST_STEP >= cut) {
            ghost.cut();
        }
        ghost.advance(GHOST_STEP);
        strikes(&ghost, pos)
    })
}

/// It touches the buzzer from below, and hard enough.
fn strikes(toy: &Toy, pos: Vec2) -> bool {
    let hard = hard(toy);
    touches(toy, pos) && -toy.velocity().y >= hard * 0.7 && toy.velocity().length() >= hard
}

/// Where this ghost arrives at the upper edge, if a buzzer fits there.
fn follow(mut ghost: Toy) -> Option<Vec2> {
    let size = ghost.size();
    let (from, r, hard) = (ghost.ball(), ghost.radius(), hard(&ghost));
    for _ in 0..steps(&ghost) {
        ghost.advance(GHOST_STEP);
        // One bounce can be foreseen, but no more.
        if ghost.bumps() > 1 {
            return None;
        }
        let (ball, vel) = (ghost.ball(), ghost.velocity());
        let pos = vec2(ball.x, DEPTH);
        // Not too slow or flat, in a corner or right next to the rope.
        if ball.y - DEPTH <= r + BUTTON * 0.9
            && -vel.y > hard * 1.2
            && -vel.y > 0.3 * vel.length()
            && pos.x > AROUND + 8.0
            && pos.x < size.x - AROUND - 8.0
            && (pos.x - ghost.anchor().x).abs() > BESIDE.min(ghost.full_reach() * 0.6)
            && (from - pos).length() >= run_up(&ghost) + 20.0
        {
            return Some(pos);
        }
    }
    None
}

fn run_up(toy: &Toy) -> f32 {
    // The hand cannot take a yo-yo any farther than its string.
    let part = if toy.is_on_a_string() { 0.5 } else { 1.0 };
    (toy.full_reach() * part).min(RUN_UP)
}

/// On a short rope nothing gets as fast.
fn hard(toy: &Toy) -> f32 {
    HARD * toy.weight() * (toy.full_reach() / 200.0).min(1.0).sqrt()
}

fn touches(toy: &Toy, button: Vec2) -> bool {
    (toy.ball() - button).length() < toy.radius() + BUTTON
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Design;

    const FRAME: f32 = 1.0 / 60.0;
    const SCREEN: Vec2 = Vec2 { x: 1975.0, y: 1170.0 };

    fn new_toy(set: Settings) -> Toy {
        Toy::new(SCREEN.x, SCREEN.y, set)
    }

    /// Lets the ball go there. Returns whether it hits in the next seconds.
    fn shoot(course: &mut Course, toy: &mut Toy, from: Vec2, seconds: f32) -> bool {
        toy.shoot(from, Vec2::default());
        (0..(seconds / GHOST_STEP) as usize).any(|_| {
            course.advance(Some(toy), GHOST_STEP);
            course.buzzer().is_some_and(Buzzer::is_lit)
        })
    }

    /// The ball hangs still and the buzzer is there.
    fn ready(set: Settings, seed: u64) -> (Toy, Course) {
        let mut toy = new_toy(set);
        let mut course = Course::new(seed);
        course.new_ball(&mut toy);
        settle(&mut course, &mut toy);
        (toy, course)
    }

    fn settle(course: &mut Course, toy: &mut Toy) {
        for _ in 0..3600 {
            course.advance(Some(toy), FRAME);
            if toy.is_asleep() && !course.is_moving() {
                return;
            }
        }
        panic!("no rest: {:?} {:?}", toy.ball(), course.buzzer);
    }

    fn places(set: Settings, size: Vec2, count: usize) -> Vec<Option<Buzzer>> {
        let mut course = Course { fits: Some((size, set)), ..Course::new(7) };
        (0..count)
            .map(|_| {
                let place = course.place();
                course.old = place.as_ref().map(|p| p.pos);
                place
            })
            .collect()
    }

    /// Someone who knows nothing of the ghosts: pulls the ball to places all
    /// over the screen and lets go. Returns how many of 100 shots hit.
    fn player(set: Settings, size: Vec2, buzzer: &Buzzer) -> f32 {
        let (mut hits, mut shots) = (0, 0);
        for x in 1..24 {
            for y in 1..14 {
                let at = vec2(x as f32 / 24.0 * size.x, y as f32 / 14.0 * size.y);
                let ghost = Toy::ghost(size, set, buzzer.hook, at);
                let far = (ghost.ball() - buzzer.pos).length() >= run_up(&ghost);
                hits += (far && arrives(ghost, None, buzzer.pos)) as u32;
                shots += 1;
            }
        }
        hits as f32 * 100.0 / shots as f32
    }

    /// The report: cargo test --release --lib any_player -- --nocapture
    #[test]
    fn any_player_can_hit_every_buzzer_with_every_ball() {
        std::thread::scope(|threads| {
            for design in Design::ALL {
                threads.spawn(move || {
                    for rope_length in [140.0, 240.0, 430.0] {
                        let set = Settings { design, rope_length, ..Settings::DEFAULT };
                        let (mut found, mut left, mut away) = (Vec::new(), 0, Vec::new());
                        for place in places(set, SCREEN, 20) {
                            let place = place.unwrap_or_else(|| panic!("no place with {set:?}"));
                            assert_eq!((place.pos.y, place.front), (DEPTH, vec2(0.0, 1.0)));
                            let share = player(set, SCREEN, &place);
                            assert!(share >= 0.3, "too hard: {place:?} with {set:?}: {share}");
                            left += (place.pos.x < SCREEN.x / 2.0) as u32;
                            assert_eq!(place.hook.y, 0.0);
                            found.push((share, place.pos.x));
                            away.push((place.pos.x - place.hook.x).abs());
                        }
                        assert!((2..=18).contains(&left), "always on the same side: {set:?}");
                        found.sort_by(|a, b| a.0.total_cmp(&b.0));
                        away.sort_by(f32::total_cmp);
                        let far = found.iter().map(|f| f.1);
                        println!(
                            "{design:?} {rope_length}: of 100 shots hit {:.1} (hardest) {:.1} (middle) {:.1} (easiest); {left} of 20 left; at {:.0} to {:.0}; {:.0}, {:.0}, {:.0} from the rope",
                            found[0].0,
                            found[found.len() / 2].0,
                            found[found.len() - 1].0,
                            far.clone().fold(f32::MAX, f32::min),
                            far.fold(0.0, f32::max),
                            away[0],
                            away[10],
                            away[19],
                        );
                    }
                });
            }
        });
    }

    #[test]
    fn there_is_a_place_with_every_rope_and_usual_screen() {
        std::thread::scope(|threads| {
            for design in Design::ALL {
                threads.spawn(move || {
                    let mut missing = Vec::new();
                    for rope_length in [60.0, 240.0, 800.0] {
                        for rope_stiffness in [0.0, 0.38, 1.0] {
                            for size in [SCREEN, vec2(1280.0, 720.0), vec2(3440.0, 1400.0)] {
                                let set = Settings {
                                    design,
                                    rope_length,
                                    rope_stiffness,
                                    ..Settings::DEFAULT
                                };
                                if places(set, size, 3).iter().any(Option::is_none) {
                                    missing.push((rope_length, rope_stiffness, size));
                                }
                            }
                        }
                    }
                    assert!(missing.is_empty(), "{design:?}: {missing:?}");
                });
            }
        });
    }

    #[test]
    fn a_streak_grows_with_hits_and_ends_with_a_miss() {
        std::thread::scope(|threads| {
            for design in Design::ALL {
                threads.spawn(move || {
                    let (mut toy, mut course) = ready(Settings { design, ..Settings::DEFAULT }, 3);
                    for n in 1..=8 {
                        let buzzer = course.buzzer().unwrap().clone();
                        assert!(
                            shoot(&mut course, &mut toy, buzzer.from, 8.0),
                            "{design:?} {n}: {buzzer:?}"
                        );
                        assert_eq!(course.streak, n);
                        settle(&mut course, &mut toy);
                        let next = course.buzzer().unwrap();
                        assert_eq!(toy.anchor(), next.hook, "the rope has not come along");
                        assert!((next.pos - buzzer.pos).length() > MOVES, "stays where it was");
                        assert_eq!(course.streak, n, "coming to rest is no miss");
                    }
                    let to = toy.ball() + vec2(30.0, 0.0);
                    assert!(!shoot(&mut course, &mut toy, to, 40.0));
                    assert_eq!(course.streak, 0);
                });
            }
        });
    }

    #[test]
    fn pushing_it_by_hand_or_from_close_by_does_not_count() {
        let (mut toy, mut course) = ready(Settings::DEFAULT, 3);
        let buzzer = course.buzzer().unwrap().clone();
        toy.grab(toy.ball(), 0.0);
        for i in 0..60 {
            let far = 300.0 - i as f32 * 10.0;
            toy.drag_to(buzzer.pos + buzzer.front * far, i as f64 / 60.0);
            course.advance(Some(&mut toy), FRAME);
        }
        assert!(!course.buzzer().unwrap().is_lit());
        // A flick right in front of it.
        toy.drag_to(buzzer.pos + buzzer.front * 110.0, 2.0);
        toy.drag_to(buzzer.pos + buzzer.front * 80.0, 2.016);
        toy.let_go(2.017);
        course.advance(Some(&mut toy), FRAME);
        course.advance(Some(&mut toy), FRAME);
        assert!(!course.buzzer().unwrap().is_lit());
    }

    #[test]
    fn a_hit_with_a_cut_rope_is_golden_and_brings_a_new_ball() {
        // Cut shortly before it gets there.
        let (mut toy, mut course, cut) = (0..40)
            .find_map(|seed| {
                let (toy, course) = ready(Settings::DEFAULT, seed);
                let b = course.buzzer().unwrap().clone();
                let hits = |cut: f32| {
                    arrives(Toy::ghost(SCREEN, Settings::DEFAULT, b.hook, b.from), Some(cut), b.pos)
                };
                // The latest one that still makes a difference.
                let plain = (0..steps(&toy)).find(|i| {
                    let mut ghost = Toy::ghost(SCREEN, Settings::DEFAULT, b.hook, b.from);
                    (0..=*i).any(|_| {
                        ghost.advance(GHOST_STEP);
                        strikes(&ghost, b.pos)
                    })
                })?;
                let cut = (plain as f32 - 4.0) * GHOST_STEP;
                (cut > 0.05 && hits(cut)).then_some((toy, course, cut))
            })
            .unwrap();
        let pos = course.buzzer().unwrap().pos;
        toy.shoot(course.aim().unwrap(), Vec2::default());
        for i in 0..1000 {
            if i as f32 * GHOST_STEP >= cut {
                toy.cut();
            }
            course.advance(Some(&mut toy), GHOST_STEP);
        }
        assert_eq!(course.streak, 1);
        while !toy.is_gone() {
            course.advance(Some(&mut toy), FRAME);
        }
        assert!(course.wants_new_ball(&toy));
        let mut toy = new_toy(Settings::DEFAULT);
        course.new_ball(&mut toy);
        assert_eq!(Some(toy.anchor()), course.hook);
        assert_eq!(course.streak, 1, "the new ball does not end the streak");
        assert!(course.buzzer().unwrap().pos != pos);

        // And the colour.
        let mut course = Course::new(1);
        course.celebrate(pos, vec2(0.0, 1.0), true);
        assert!(course.confetti.iter().all(|p| GOLD.contains(&p.colour)));
    }

    #[test]
    fn a_ball_cut_off_at_rest_stays_away() {
        let (mut toy, course) = ready(Settings::DEFAULT, 3);
        toy.cut();
        assert!(!course.wants_new_ball(&toy));
    }

    #[test]
    fn hidden_after_a_hit_it_goes_on_with_the_next_place() {
        let (mut toy, mut course) = ready(Settings::DEFAULT, 5);
        let from = course.aim().unwrap();
        assert!(shoot(&mut course, &mut toy, from, 8.0));
        course.finish_shot();
        course.hide();
        for _ in 0..600 {
            course.advance(None, FRAME);
        }
        assert!(!course.is_moving(), "nothing to draw while it is hidden");
        let mut toy = new_toy(Settings::DEFAULT);
        course.new_ball(&mut toy);
        assert_eq!(Some(toy.anchor()), course.hook);
        assert!(course.buzzer().is_some_and(|b| !b.is_lit()));
    }

    #[test]
    fn no_buzzer_without_a_rope_or_if_switched_off() {
        for set in [
            Settings { roped: false, ..Settings::DEFAULT },
            Settings { buzzers: false, ..Settings::DEFAULT },
        ] {
            assert!(ready(set, 3).1.buzzer().is_none());
        }
    }

    #[test]
    fn odd_screens_do_no_harm() {
        for (w, h) in
            [(1.0, 1.0), (50.0, 3000.0), (300.0, 200.0), (8000.0, 100.0), (9000.0, 4000.0)]
        {
            for design in Design::ALL {
                let mut toy = Toy::new(w, h, Settings { design, ..Settings::DEFAULT });
                let mut course = Course::new(9);
                course.new_ball(&mut toy);
                shoot(&mut course, &mut toy, vec2(w * 0.3, h * 0.6), 5.0);
            }
        }
    }

    /// How long a search takes: cargo test --release placing_time -- --ignored --nocapture
    #[test]
    #[ignore]
    fn placing_time() {
        for design in [Design::Basketball, Design::YoYo, Design::Balloon] {
            for rope_length in [60.0, 240.0, 800.0] {
                let set = Settings { design, rope_length, ..Settings::DEFAULT };
                let mut course = Course { fits: Some((SCREEN, set)), ..Course::new(1) };
                let mut times: Vec<_> = (0..20)
                    .map(|_| {
                        let start = std::time::Instant::now();
                        course.old = course.place().map(|p| p.pos);
                        start.elapsed()
                    })
                    .collect();
                times.sort();
                println!("{design:?} {rope_length}: {:.1?}, at most {:.1?}", times[10], times[19]);
            }
        }
    }
}
