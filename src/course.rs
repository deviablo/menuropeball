//! The game around the ball: two buzzers to hit, confetti and the streak.
//!
//! The buzzers sit on two different edges of the screen, and only where a shot
//! has been seen to arrive: ghosts of the ball are let go from random places,
//! some with their rope cut on the way, to see what they hit. Two buzzers are
//! only a pair if a single shot can hit them both. None is on the lower edge.

use crate::physics::{Toy, Vec2, vec2};
use crate::settings::{Design, Settings};
use std::thread::{self, JoinHandle};

/// Of the button that is to be hit.
pub const BUTTON: f32 = 28.0;
/// From the middle of the button to the back of its housing.
pub const DEPTH: f32 = 20.0;
/// All of a buzzer is within this distance from its middle.
pub const AROUND: f32 = 52.0;

/// A slower ball only passes by. Less for a balloon.
const HARD: f32 = 260.0;
/// After the first buzzer the second takes less, as the ball has lost speed.
const GENTLER: f32 = 0.35;
/// The ball has to be let go this far away, or it would be no art.
const RUN_UP: f32 = 200.0;
/// How much farther than the rope reaches the ghosts are pulled.
const PULL: f32 = 900.0;
const GHOSTS: usize = 100;
const GHOST_TIME: f32 = 2.0;
/// No hand lets go with one finger and cuts with another any faster.
const CUT_SOONEST: f32 = 0.1;
/// How far an unsteady hand is off: in place, speed and the time of cutting.
const OFF_PLACE: f32 = 12.0;
const OFF_SPEED: f32 = 0.15;
const OFF_TIME: f32 = 0.03;
/// This part of the unsteady shots has to hit as well.
const TRIES: usize = 12;
const FAIR: f32 = 0.4;
/// A place found by a flick needs this many hits of so many plain shots.
const PLAIN_SHOTS: usize = 150;
const PLAIN_HITS: u32 = 3;
const GHOST_STEP: f32 = 1.0 / 120.0;

/// So many shots to look for those that hit both buzzers, and how many of the
/// same by an unsteady hand have to do so as well: hard, but no wonder.
const PAIR_SHOTS: usize = 600;
const PAIR_TRIES: usize = 24;
const PAIR_HITS: usize = 3;
/// So many of the shots have to hit one of them alone.
const ALONE: u32 = 8;
const PAIR_CUT_LATEST: f32 = 1.2;
/// So many to look for two new places.
const PAIR_SEARCH: usize = 8000;
/// On a smaller screen there is no room for two.
const ROOM: (f32, f32) = (700.0, 450.0);

/// Of the height of the screen, for the buzzers on the sides.
const LOWEST: f32 = 0.75;
/// Between two buzzers if they have to share an edge.
const APART: f32 = 250.0;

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
    /// The rope is too short to get here, it has to be cut.
    needs_cut: bool,
    /// How the ghost was let go that came here.
    from: Aim,
    /// The same, but of a plain shot after a flick had found the place.
    proof: Option<Aim>,
    /// The shot that hits this one and the other.
    both: Option<Aim>,
}

/// A shot that hits a buzzer, and where else it gets to an edge.
type Path = (Aim, Vec<(Vec2, Vec2)>);

/// Place and speed, and when to cut the rope.
pub type Aim = (Vec2, Vec2, Option<f32>);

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
    scout: JoinHandle<Course>,
}

pub struct Course {
    /// None if no shot gets to an edge.
    buzzers: [Option<Buzzer>; 2],
    confetti: Vec<Piece>,
    label: Option<Label>,
    streak: u32,
    /// The shot in the air, by its number.
    shot: Option<u32>,
    /// How long it may still hit both: until then nothing is moved.
    open_for: f32,
    /// The last shot that is over.
    done: Option<u32>,
    /// Which buzzers it has hit.
    hits: [bool; 2],
    /// What the buzzers were placed for.
    fits: Option<(Vec2, Settings)>,
    /// Where they were before.
    old: [Option<Vec2>; 2],
    /// Finding places takes some pictures, so it is done on the side.
    search: Option<Search>,
    /// There is no place for the one that is missing.
    in_vain: bool,
    /// Both have to move, but not while the ball may still hit one of them.
    waits: bool,
    seed: u64,
}

impl Course {
    pub fn new(seed: u64) -> Course {
        Course {
            buzzers: [None, None],
            confetti: Vec::new(),
            label: None,
            streak: 0,
            shot: None,
            open_for: 0.0,
            done: None,
            hits: [false; 2],
            fits: None,
            old: [None; 2],
            search: None,
            in_vain: false,
            waits: false,
            seed,
        }
    }

    pub fn buzzers(&self) -> impl Iterator<Item = &Buzzer> {
        self.buzzers.iter().flatten()
    }

    pub fn confetti(&self) -> &[Piece] {
        &self.confetti
    }

    pub fn label(&self) -> Option<Label> {
        self.label
    }

    /// Places the buzzers for this ball, if they are not already.
    pub fn fit(&mut self, toy: &Toy) {
        // The colour of the rope makes no difference.
        let set = Settings { rope_colour: 0, ..*toy.settings() };
        let fits = (toy.size(), set);
        if self.fits == Some(fits) {
            return;
        }
        self.fits = Some(fits);
        self.buzzers = [None, None];
        self.old = [None, None];
        self.in_vain = false;
        if !self.is_on() {
            self.streak = 0;
        }
        self.look_for_places();
    }

    fn is_on(&self) -> bool {
        self.fits.is_some_and(|(_, set)| set.buzzers && set.roped)
    }

    /// Fills the gaps: takes what was found, or sends someone out to search.
    fn look_for_places(&mut self) {
        // The tests must not depend on how fast the computer is.
        if self.search.as_ref().is_some_and(|s| s.scout.is_finished() || cfg!(test)) {
            let search = self.search.take().unwrap();
            if let Ok(scout) = search.scout.join()
                && self.fits == Some(search.fits)
                && self.is_on()
            {
                self.seed = scout.seed;
                let moves = self.buzzers.iter().zip(&scout.buzzers).any(|(mine, found)| {
                    mine.as_ref().is_some_and(|m| found.as_ref().is_none_or(|f| f.pos != m.pos))
                });
                if moves && self.shot.is_some() {
                    self.waits = true;
                    return;
                }
                for (mine, found) in self.buzzers.iter_mut().zip(scout.buzzers) {
                    // One that was hit in the meantime has to go first.
                    if !mine.as_ref().is_some_and(|m| {
                        m.is_lit() || found.as_ref().is_some_and(|f| f.pos == m.pos)
                    }) {
                        *mine = found;
                    }
                }
                self.in_vain = self.buzzers().count() < 2;
            }
        }
        let gap = self.buzzers().count() < 2 && !self.in_vain && !self.waits;
        let Some(fits) = self.fits.filter(|_| gap && self.is_on() && self.search.is_none()) else {
            return;
        };
        let mut scout = Course {
            buzzers: self.buzzers.clone(),
            fits: self.fits,
            old: self.old,
            ..Course::new(self.seed)
        };
        let scout = thread::spawn(move || {
            // The one that is left stays, if another goes with it.
            for side in 0..2 {
                if scout.buzzers[side].is_none() && scout.buzzers[1 - side].is_some() {
                    scout.buzzers[side] = scout.place(side, scout.old[side]);
                }
            }
            if scout.buzzers().count() < 2 {
                scout.buzzers = match (0..5).find_map(|i| scout.pair(i < 2)) {
                    Some(pair) => pair.map(Some),
                    None => [scout.place(0, scout.old[0]), None],
                };
            }
            scout
        });
        self.search = Some(Search { fits, scout });
        if cfg!(test) {
            self.look_for_places();
        }
    }

    fn clear_place(&mut self, side: usize) {
        self.old[side] = self.buzzers[side].take().map(|b| b.pos);
        self.in_vain = false;
    }

    /// A new ball on the rope. The streak goes on.
    pub fn new_ball(&mut self, toy: &Toy) {
        self.finish_shot();
        self.done = None;
        self.in_vain = false;
        self.fit(toy);
    }

    /// Nothing is to be seen any more.
    pub fn hide(&mut self) {
        self.confetti.clear();
        self.label = None;
        for side in 0..2 {
            if self.buzzers[side].as_ref().is_some_and(Buzzer::is_lit) {
                self.clear_place(side);
            }
        }
    }

    /// The shot that hits both.
    #[cfg(test)]
    pub fn double(&self) -> impl Iterator<Item = Aim> {
        self.buzzers().filter_map(|b| b.both).collect::<Vec<_>>().into_iter()
    }

    /// How a ghost has hit this buzzer.
    #[cfg(test)]
    pub fn aim(&self, side: usize) -> Option<Aim> {
        self.buzzers[side].as_ref().map(|b| b.from)
    }

    /// Its rope was cut on the way to a buzzer, so there has to be a new ball.
    pub fn wants_new_ball(&self, toy: &Toy) -> bool {
        toy.shot().is_some() && self.is_on()
    }

    /// Something moves, apart from the ball.
    pub fn is_moving(&self) -> bool {
        !self.confetti.is_empty()
            || self.label.is_some()
            || self.search.is_some()
            || self.open_for > 0.0
            || self.buzzers().any(Buzzer::moves)
    }

    pub fn finish_shot(&mut self) {
        self.waits = false;
        self.open_for = 0.0;
        let Some(number) = self.shot.take() else { return };
        self.done = Some(number);
        if self.hits == [false; 2] {
            self.streak = 0;
        }
        self.hits = [false; 2];
    }

    /// Moves everything, also the ball.
    pub fn advance(&mut self, toy: Option<&mut Toy>, seconds: f32) {
        let seconds = seconds.clamp(0.0, 0.05);
        if let Some(toy) = toy {
            toy.advance_with(seconds, |toy| self.look_for_hits(toy));
            if toy.is_asleep() {
                self.finish_shot();
            }
        }
        for side in 0..2 {
            let Some(buzzer) = &mut self.buzzers[side] else { continue };
            buzzer.age += seconds;
            if let Some(time) = &mut buzzer.hit {
                *time += seconds;
                if *time > GONE {
                    self.clear_place(side);
                }
            }
        }
        self.open_for -= seconds;
        if self.open_for <= 0.0 {
            self.look_for_places();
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
            self.open_for = GHOST_TIME / toy.weight();
        }
        let Some(shot) = toy.shot().filter(|_| self.shot.is_some()) else { return };
        for side in 0..2 {
            let Some(buzzer) = &mut self.buzzers[side] else { continue };
            let far = (shot.from - buzzer.pos).length() >= run_up(toy);
            // On its way out it may hit each of them only once, or it might be
            // sent back for ever.
            let again = toy.is_leaving() && self.hits[side];
            if buzzer.moves() || !far || again || !strikes_after(toy, buzzer, self.hits[1 - side]) {
                continue;
            }
            buzzer.hit = Some(0.0);
            let (pos, front) = (buzzer.pos, buzzer.front);
            toy.push_off(pos, front);
            self.celebrate(side, pos, front, toy.is_leaving());
        }
    }

    fn celebrate(&mut self, side: usize, pos: Vec2, front: Vec2, trick: bool) {
        if self.hits == [false; 2] {
            self.streak += 1;
            if self.streak > 1 {
                self.label = Some(Label { streak: self.streak, pos, age: 0.0 });
            }
        }
        let first = !self.hits[side];
        self.hits[side] = true;
        let both = first && self.hits == [true; 2];
        let size = self.fits.map_or(vec2(0.0, 0.0), |(size, _)| size);
        let colours: &[u32] = if trick { &GOLD } else { &COLOURS };
        for _ in 0..CONFETTI * if both { 3 } else { 1 } {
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
        if self.confetti.len() >= CONFETTI * 5 {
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

    /// Finds a new place for one of the two buzzers.
    fn place(&mut self, side: usize, old: Option<Vec2>) -> Option<Buzzer> {
        let paths = self.buzzers[1 - side].clone().map(|other| self.paths(&other));
        // Now and then no ghost gets anywhere.
        if paths.as_ref().is_some_and(Vec::is_empty) {
            return None;
        }
        let rounds = if paths.is_some() { 5 } else { 10 };
        (0..rounds)
            .find_map(|i| self.try_to_place(side, old, i, paths.as_deref()))
            .or_else(|| self.place_on_a_path(1 - side, old, &paths?))
    }

    fn try_to_place(
        &mut self,
        side: usize,
        old: Option<Vec2>,
        attempt: usize,
        paths: Option<&[Path]>,
    ) -> Option<Buzzer> {
        let (size, set) = self.fits?;
        let reach = Toy::new(size.x, size.y, set).full_reach();
        let mut found: Vec<Buzzer> = Vec::new();
        for i in 0..GHOSTS * 4 {
            // Every other one with the rope cut on the way.
            let cut = (i % 2 == 1).then(|| self.random(CUT_SOONEST, 0.6));
            let (vel, far) = if i < GHOSTS * 3 {
                // Pulled away, and the rope does the rest.
                // Half of them are also given a flick, as it only pulls to the anchor.
                let flick = vec2(self.random(-900.0, 900.0), self.random(-900.0, 0.0));
                let vel = if i % 4 < 2 { Vec2::default() } else { flick };
                (vel, reach + self.random(0.15, 1.0) * PULL)
            } else if !found.iter().any(|b| b.needs_cut == cut.is_some()) {
                // A rope that is never taut does nothing: thrown by hand.
                let vel = vec2(self.random(-1800.0, 1800.0), self.random(-1500.0, 600.0));
                (vel, reach * self.random(0.3, 1.0))
            } else {
                continue;
            };
            let angle = self.random(-1.7, 1.7);
            let ghost = Toy::ghost(size, set, vec2(angle.sin(), angle.cos()), far, vel);
            found.extend(follow(ghost, cut));
        }

        self.prove(&mut found, size, set, reach);
        // Nobody should have to cut the rope where it is not necessary.
        let with_rope: Vec<Vec2> = found.iter().filter(|b| !b.needs_cut).map(|b| b.front).collect();
        found.retain(|b| !b.needs_cut || !with_rope.contains(&b.front));

        let other = self.buzzers[1 - side].clone();
        // Wishes, the most important one first. After some attempts they are
        // dropped: rather on the same edge than hardly to be hit.
        let mut only = |insist: bool, wish: &dyn Fn(&Buzzer) -> bool| {
            if insist && attempt < 3 || attempt < 5 && found.iter().any(wish) {
                found.retain(wish);
            }
        };
        if let Some(other) = &other {
            only(true, &|b| b.front != other.front && !(b.needs_cut && other.needs_cut));
        } else {
            only(false, &|b| !b.needs_cut);
        }
        if let Some(old) = old {
            only(true, &|b| (b.pos - old).length() > APART);
        }
        if let Some(other) = &other {
            // On both sides of the rope, if it is too short for more.
            let apart = if attempt < 5 { APART } else { APART * 0.8 };
            found.retain(|b| (b.pos - other.pos).length() > apart);
        }
        while !found.is_empty() {
            // Every edge has the same chance, however many ghosts got there.
            let mut edges: Vec<Vec2> = Vec::new();
            for b in &found {
                if !edges.contains(&b.front) {
                    edges.push(b.front);
                }
            }
            let edge = edges[self.random(0.0, edges.len() as f32) as usize % edges.len()];
            let there: Vec<usize> = (0..found.len()).filter(|i| found[*i].front == edge).collect();
            let pick = self.random(0.0, there.len() as f32) as usize % there.len();
            let mut buzzer = found.swap_remove(there[pick]);
            if let (Some(other), Some(paths)) = (&other, paths) {
                buzzer.both = self.shot_at_both(&buzzer, other, paths);
                if buzzer.both.is_none() {
                    continue;
                }
            }
            if buzzer.proof.is_some() || self.is_fair(&buzzer, size, set) {
                return Some(buzzer);
            }
        }
        None
    }

    /// Some ghosts were given a flick, which no hand can repeat. Their places are
    /// only good if just pulling and letting go gets there as well, by a swing
    /// or a bounce.
    fn prove(&mut self, found: &mut Vec<Buzzer>, size: Vec2, set: Settings, reach: f32) {
        let mut hits = vec![0; found.len()];
        let open: Vec<usize> =
            (0..found.len()).filter(|i| found[*i].from.1 != Vec2::default()).take(20).collect();
        for _ in 0..if open.is_empty() { 0 } else { PLAIN_SHOTS } {
            let angle = self.random(-1.7, 1.7);
            let far = reach + self.random(0.15, 1.0) * PULL;
            let direction = vec2(angle.sin(), angle.cos());
            let mut ghost = Toy::ghost(size, set, direction, far, Vec2::default());
            let from = ghost.ball();
            let mut hit = vec![false; found.len()];
            for _ in 0..(GHOST_TIME / ghost.weight() / GHOST_STEP) as usize {
                ghost.advance(GHOST_STEP);
                for i in &open {
                    let b = &mut found[*i];
                    let far = (from - b.pos).length() >= run_up(&ghost) + 20.0;
                    if !hit[*i] && far && strikes(&ghost, b) {
                        hit[*i] = true;
                        hits[*i] += 1;
                        b.proof = Some((from, Vec2::default(), None));
                    }
                }
            }
        }
        for (b, hits) in found.iter_mut().zip(&hits) {
            match b.proof.filter(|_| *hits >= PLAIN_HITS) {
                Some(proof) => (b.from, b.needs_cut) = (proof, false),
                None => b.proof = None,
            }
        }
        found.retain(|b| b.proof.is_some() || b.from.1 == Vec2::default());
    }

    /// It may be hard to hit, but not only by a robot.
    fn is_fair(&mut self, buzzer: &Buzzer, size: Vec2, set: Settings) -> bool {
        // The second time is to make sure: of many places some pass by luck.
        [TRIES, TRIES * 3].into_iter().all(|tries| {
            let hits = (0..tries).filter(|_| self.unsteady(buzzer, size, set)).count();
            hits as f32 >= FAIR * tries as f32
        })
    }

    /// The shot that has found this place, but by an unsteady hand.
    fn unsteady(&mut self, buzzer: &Buzzer, size: Vec2, set: Settings) -> bool {
        let (ghost, cut) = self.unsteady_ghost(buzzer.from, size, set);
        arrives(ghost, cut, buzzer)
    }

    fn unsteady_ghost(&mut self, aim: Aim, size: Vec2, set: Settings) -> (Toy, Option<f32>) {
        let (place, vel, cut) = aim;
        let mut off = |most: f32| vec2(self.random(-most, most), self.random(-most, most));
        let place = place + off(OFF_PLACE);
        let vel = vel + off(vel.length() * OFF_SPEED);
        let cut = cut.map(|c| c + off(OFF_TIME).x);
        (ghost_from((place, vel, cut), size, set), cut)
    }

    /// Shots without a flick that hit this buzzer.
    fn paths(&mut self, other: &Buzzer) -> Vec<Path> {
        let Some((size, set)) = self.fits else { return Vec::new() };
        let toy = Toy::new(size.x, size.y, set);
        let (anchor, reach) = (toy.anchor(), toy.full_reach());
        let mut paths = Vec::new();
        for i in 0..PAIR_SHOTS {
            let cut = (i % 4 > 0).then(|| self.random(CUT_SOONEST, PAIR_CUT_LATEST));
            // Every other one is close to a shot that is known to hit it.
            let place = if i % 2 == 0 && other.from.1 == Vec2::default() {
                other.from.0 + vec2(self.random(-60.0, 60.0), self.random(-60.0, 60.0))
            } else {
                let angle = self.random(-1.7, 1.7);
                anchor + vec2(angle.sin(), angle.cos()) * (reach + self.random(0.15, 1.0) * PULL)
            };
            let ghost = ghost_from((place, Vec2::default(), cut), size, set);
            let aim = (ghost.ball(), Vec2::default(), cut);
            paths.extend(edges_on_the_way(ghost, cut, other).map(|edges| (aim, edges)));
        }
        paths
    }

    /// Two new places on the way of a single shot, if possible not where they
    /// were before.
    fn pair(&mut self, elsewhere: bool) -> Option<[Buzzer; 2]> {
        let (size, set) = self.fits?;
        let toy = Toy::new(size.x, size.y, set);
        let beside = toy.radius() + AROUND + 30.0;
        if size.x < ROOM.0 || size.y < ROOM.1 {
            return None;
        }
        let old: Vec<Vec2> = self.old.into_iter().flatten().filter(|_| elsewhere).collect();
        let mut seen = 0;
        for i in 0..PAIR_SEARCH {
            let cut = (i % 4 > 0).then(|| self.random(CUT_SOONEST, PAIR_CUT_LATEST));
            let angle = self.random(-1.7, 1.7);
            let far = toy.full_reach() + self.random(0.15, 1.0) * PULL;
            // Thrown only if letting go is not enough.
            let vel = if i < PAIR_SEARCH / 2 || i % 3 == 0 {
                Vec2::default()
            } else {
                vec2(self.random(-1500.0, 1500.0), self.random(-1500.0, 500.0))
            };
            let far = if vel == Vec2::default() { far } else { far.min(toy.full_reach()) };
            let mut ghost = Toy::ghost(size, set, vec2(angle.sin(), angle.cos()), far, vel);
            let aim = (ghost.ball(), vel, cut);
            // The ball need not touch the button right in the middle.
            let off = self.random(-0.7, 0.7) * (toy.radius() + BUTTON);
            let apart = if i < PAIR_SEARCH / 2 { APART } else { APART * 0.8 };
            let mut found: Vec<Buzzer> = Vec::new();
            for i in 0..(GHOST_TIME / ghost.weight() / GHOST_STEP) as usize {
                step(&mut ghost, cut, i, |ghost| {
                    for (pos, front) in edges_near(ghost) {
                        let along = vec2(front.y, front.x);
                        let pos = if found.is_empty() { pos + along * off } else { pos };
                        let fits = found.len() < 2
                            && fits_there(pos, front, size)
                            && (aim.0 - pos).length() >= run_up(ghost) + 20.0
                            && (front.x != 0.0 || (pos.x - toy.anchor().x).abs() > beside)
                            && found.iter().all(|b| (b.pos - pos).length() > apart)
                            && old.iter().all(|old| (*old - pos).length() > MOVES);
                        let buzzer = Buzzer {
                            pos,
                            front,
                            age: 0.0,
                            hit: None,
                            needs_cut: false,
                            from: aim,
                            proof: None,
                            both: Some(aim),
                        };
                        if fits && strikes_after(ghost, &buzzer, !found.is_empty()) {
                            ghost.push_off(pos, front);
                            found.push(buzzer);
                        }
                    }
                });
                if found.len() == 2 {
                    break;
                }
            }
            let Ok([mut a, mut b]) = <[Buzzer; 2]>::try_from(found) else {
                // Here the ball never gets to two.
                if i == PAIR_SEARCH * 3 / 4 && seen == 0 {
                    return None;
                }
                continue;
            };
            seen += 1;
            if self.can_be_repeated(aim, &a, &b)
                && self.aim_at(&mut a)
                && self.aim_at(&mut b)
                && !(a.needs_cut && b.needs_cut)
            {
                return Some(if self.random(0.0, 1.0) < 0.5 { [a, b] } else { [b, a] });
            }
        }
        None
    }

    /// One and the same shot hits both, also by an unsteady hand now and then.
    fn can_be_repeated(&mut self, aim: Aim, a: &Buzzer, b: &Buzzer) -> bool {
        let Some((size, set)) = self.fits else { return false };
        if !hits_both(ghost_from(aim, size, set), aim.2, a, b) {
            return false;
        }
        let hits = (0..PAIR_TRIES).filter(|_| {
            let (ghost, cut) = self.unsteady_ghost(aim, size, set);
            hits_both(ghost, cut, a, b)
        });
        hits.take(PAIR_HITS).count() == PAIR_HITS
    }

    /// The other way round: takes a shot that hits the other buzzer, puts this
    /// one where it gets to as well, and sees whether it can be hit alone.
    fn place_on_a_path(
        &mut self,
        other: usize,
        old: Option<Vec2>,
        paths: &[Path],
    ) -> Option<Buzzer> {
        let (size, set) = self.fits?;
        let toy = Toy::new(size.x, size.y, set);
        let other = self.buzzers[other].clone()?;
        let beside = toy.radius() + AROUND + 30.0;
        let mut tried = 0;
        for _ in 0..400 {
            let edges = &paths[self.random(0.0, paths.len() as f32) as usize % paths.len()].1;
            if edges.is_empty() {
                continue;
            }
            let (pos, front) = edges[self.random(0.0, edges.len() as f32) as usize % edges.len()];
            let near = |p: Vec2, far: f32| (p - pos).length() < far;
            if !fits_there(pos, front, size)
                || near(other.pos, APART * 0.8)
                || old.is_some_and(|old| near(old, MOVES))
                || front.y > 0.0 && (pos.x - toy.anchor().x).abs() < beside
            {
                continue;
            }
            let mut buzzer = Buzzer {
                pos,
                front,
                age: 0.0,
                hit: None,
                needs_cut: false,
                from: (pos, Vec2::default(), None),
                proof: None,
                both: None,
            };
            buzzer.both = self.shot_at_both(&buzzer, &other, paths);
            if buzzer.both.is_none() {
                continue;
            }
            if self.aim_at(&mut buzzer) && !(buzzer.needs_cut && other.needs_cut) {
                return Some(buzzer);
            }
            tried += 1;
            if tried == 6 {
                break;
            }
        }
        None
    }

    /// Finds a shot at this one alone that can be repeated, best with the rope.
    fn aim_at(&mut self, buzzer: &mut Buzzer) -> bool {
        let Some((size, set)) = self.fits else { return false };
        let toy = Toy::new(size.x, size.y, set);
        // Once may be luck: others have to hit as well.
        let (mut hits, mut fair) = (0, false);
        for i in 0..PAIR_SHOTS {
            let mut cut = (i >= PAIR_SHOTS / 3).then(|| self.random(CUT_SOONEST, 0.6));
            let angle = self.random(-1.7, 1.7);
            let far = toy.full_reach() + self.random(0.15, 1.0) * PULL;
            let ghost = Toy::ghost(size, set, vec2(angle.sin(), angle.cos()), far, Vec2::default());
            let from = ghost.ball();
            if (from - buzzer.pos).length() < run_up(&ghost) + 20.0 || !arrives(ghost, cut, buzzer)
            {
                continue;
            }
            hits += 1;
            if !fair {
                let aim = (from, Vec2::default(), None);
                if cut.is_some() && arrives(ghost_from(aim, size, set), None, buzzer) {
                    cut = None; // it was there before the cut
                }
                (buzzer.from, buzzer.needs_cut) = ((from, Vec2::default(), cut), cut.is_some());
                fair = self.is_fair(buzzer, size, set);
            }
            if fair && hits >= ALONE {
                return true;
            }
        }
        false
    }

    /// Looks among these shots for one that hits both.
    fn shot_at_both(&mut self, buzzer: &Buzzer, other: &Buzzer, paths: &[Path]) -> Option<Aim> {
        let (size, set) = self.fits?;
        let near = Toy::new(size.x, size.y, set).radius() + BUTTON;
        let passes = |edges: &[(Vec2, Vec2)]| {
            edges
                .iter()
                .any(|(p, front)| *front == buzzer.front && (*p - buzzer.pos).length() < near)
        };
        let hits: Vec<Aim> = paths
            .iter()
            .filter(|p| passes(&p.1))
            .map(|p| p.0)
            .take(12)
            .filter(|aim| hits_both(ghost_from(*aim, size, set), aim.2, buzzer, other))
            .take(3)
            .collect();
        hits.into_iter().find(|aim| self.can_be_repeated(*aim, buzzer, other))
    }
}

fn ghost_from((place, vel, _): Aim, size: Vec2, set: Settings) -> Toy {
    let away = place - Toy::new(size.x, size.y, set).anchor();
    let far = away.length().max(0.001);
    Toy::ghost(size, set, away * (1.0 / far), far, vel)
}

/// One step of a ghost whose rope is cut after a while, exactly as in the game.
fn step(ghost: &mut Toy, cut: Option<f32>, i: usize, after: impl FnMut(&mut Toy)) {
    if cut.is_some_and(|cut| i as f32 * GHOST_STEP >= cut) {
        ghost.cut();
    }
    ghost.advance_with(GHOST_STEP, after);
}

/// It bounces off the first one and goes on.
fn hits_both(mut ghost: Toy, cut: Option<f32>, a: &Buzzer, b: &Buzzer) -> bool {
    let from = ghost.ball();
    if [a, b].iter().any(|b| (from - b.pos).length() < run_up(&ghost)) {
        return false;
    }
    let mut hit = [false; 2];
    (0..(GHOST_TIME / ghost.weight() / GHOST_STEP) as usize).any(|i| {
        step(&mut ghost, cut, i, |ghost| {
            for (side, buzzer) in [a, b].into_iter().enumerate() {
                if !hit[side] && strikes_after(ghost, buzzer, hit[1 - side]) {
                    hit[side] = true;
                    ghost.push_off(buzzer.pos, buzzer.front);
                }
            }
        });
        hit == [true; 2]
    })
}

/// Not in a corner, and on the sides not far down either.
fn fits_there(pos: Vec2, front: Vec2, size: Vec2) -> bool {
    let (along, most) =
        if front.x == 0.0 { (pos.x, size.x - AROUND - 8.0) } else { (pos.y, size.y * LOWEST) };
    along >= AROUND + 8.0 && along <= most
}

/// Where this ghost gets to an edge, if it also hits the buzzer.
fn edges_on_the_way(
    mut ghost: Toy,
    cut: Option<f32>,
    buzzer: &Buzzer,
) -> Option<Vec<(Vec2, Vec2)>> {
    let near = ghost.radius() + BUTTON * 0.9;
    let far = (ghost.ball() - buzzer.pos).length() >= run_up(&ghost);
    let (mut hit, mut edges) = (false, Vec::new());
    for i in 0..(GHOST_TIME / ghost.weight() / GHOST_STEP) as usize {
        step(&mut ghost, cut, i, |ghost| {
            if !hit && far && strikes(ghost, buzzer) {
                hit = true;
                ghost.push_off(buzzer.pos, buzzer.front);
            }
        });
        for (pos, front) in edges_near(&ghost) {
            let into = -ghost.velocity().dot(front);
            if (ghost.ball() - pos).dot(front) <= near
                && into >= hard(&ghost) * if hit { 0.7 * GENTLER } else { 0.7 }
            {
                edges.push((pos, front));
            }
        }
    }
    hit.then_some(edges)
}

/// The places on the edges next to the ball. Not on the lower one: too few
/// shots get there.
fn edges_near(toy: &Toy) -> [(Vec2, Vec2); 3] {
    let (ball, size) = (toy.ball(), toy.size());
    [
        (vec2(DEPTH, ball.y), vec2(1.0, 0.0)),
        (vec2(size.x - DEPTH, ball.y), vec2(-1.0, 0.0)),
        (vec2(ball.x, DEPTH), vec2(0.0, 1.0)),
    ]
}

/// Whether this ghost hits the buzzer, also after touching other edges.
fn arrives(mut ghost: Toy, cut: Option<f32>, buzzer: &Buzzer) -> bool {
    (0..(GHOST_TIME / ghost.weight() / GHOST_STEP) as usize).any(|i| {
        if cut.is_some_and(|cut| i as f32 * GHOST_STEP >= cut) {
            ghost.cut();
        }
        ghost.advance(GHOST_STEP);
        strikes(&ghost, buzzer)
    })
}

/// It touches the buzzer from the front, and hard enough.
fn strikes(toy: &Toy, buzzer: &Buzzer) -> bool {
    strikes_after(toy, buzzer, false)
}

/// `second` if this shot has hit the other one already.
fn strikes_after(toy: &Toy, buzzer: &Buzzer, second: bool) -> bool {
    let into = -toy.velocity().dot(buzzer.front);
    let hard = hard(toy) * if second { GENTLER } else { 1.0 };
    touches(toy, buzzer.pos) && into >= hard * 0.7 && toy.velocity().length() >= hard
}

/// The place where this ghost arrives at an edge, if it is fit for a buzzer.
fn follow(mut ghost: Toy, cut: Option<f32>) -> Option<Buzzer> {
    let size = ghost.size();
    let (from, r, hard) = (ghost.ball(), ghost.radius(), hard(&ghost));
    let start = (from, ghost.velocity(), cut);
    let anchor = ghost.anchor().x;
    let near = r + BUTTON * 0.9;
    for i in 0..(GHOST_TIME / ghost.weight() / GHOST_STEP) as usize {
        if cut.is_some_and(|cut| i as f32 * GHOST_STEP >= cut) {
            ghost.cut();
        }
        ghost.advance(GHOST_STEP);
        // One bounce can be foreseen, but no more.
        if ghost.bumps() > 1 {
            return None;
        }
        let (ball, vel) = (ghost.ball(), ghost.velocity());
        for (pos, front) in edges_near(&ghost) {
            let into = -vel.dot(front);
            if (ball - pos).dot(front) > near || into <= 0.0 {
                continue;
            }
            // Arrived, but maybe too slow, in a corner or right next to the ball.
            let beside = r + AROUND + 40.0;
            let fits = fits_there(pos, front, size)
                && into > hard * 1.3
                && into > 0.35 * vel.length()
                && (from - pos).length() >= run_up(&ghost) + 20.0
                && (front.x != 0.0 || (pos.x - anchor).abs() > beside);
            if !fits {
                continue;
            }
            return Some(Buzzer {
                pos,
                front,
                age: 0.0,
                hit: None,
                needs_cut: ghost.is_leaving(),
                proof: None,
                both: None,
                from: (start.0, start.1, start.2.filter(|_| ghost.is_leaving())),
            });
        }
    }
    None
}

fn run_up(toy: &Toy) -> f32 {
    // The hand cannot take a yo-yo any farther than its string.
    let part = if toy.settings().design == Design::YoYo { 0.5 } else { 1.0 };
    (toy.full_reach() * part).min(RUN_UP)
}

fn hard(toy: &Toy) -> f32 {
    HARD * toy.weight()
}

fn touches(toy: &Toy, button: Vec2) -> bool {
    (toy.ball() - button).length() < toy.radius() + BUTTON
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 1.0 / 60.0;

    /// Lets the ball go like the ghost did. Returns which buzzers it hits until
    /// `seconds` are over.
    fn shoot(course: &mut Course, toy: &mut Toy, aim: Aim, seconds: f32) -> [bool; 2] {
        toy.shoot(aim.0, aim.1);
        let mut hits = [false; 2];
        for i in 0..(seconds / GHOST_STEP) as usize {
            if aim.2.is_some_and(|cut| i as f32 * GHOST_STEP >= cut) {
                toy.cut();
            }
            course.advance(Some(toy), GHOST_STEP);
            hits = [0, 1].map(|i| hits[i] || course.hits[i]);
        }
        hits
    }

    fn sets() -> Vec<Settings> {
        let mut all = Vec::new();
        for design in Design::ALL {
            for rope_length in [60.0, 240.0, 430.0, 800.0] {
                for rope_stiffness in [0.0, 0.38, 1.0] {
                    all.push(Settings { design, rope_length, rope_stiffness, ..Settings::DEFAULT });
                }
            }
        }
        all
    }

    #[test]
    fn every_buzzer_can_be_hit_the_way_its_ghost_did() {
        std::thread::scope(|threads| {
            for (i, some) in sets().chunks(6).map(<[_]>::to_vec).enumerate() {
                threads.spawn(move || {
                    for (k, set) in some.into_iter().enumerate() {
                        for (w, h) in [(1975.0, 1170.0), (1280.0, 720.0)] {
                            can_be_hit(set, w, h, (i * 100 + k) as u64);
                        }
                    }
                });
            }
        });
    }

    fn can_be_hit(set: Settings, w: f32, h: f32, seed: u64) {
        let mut places = Course::new(seed);
        places.fit(&Toy::new(w, h, set));
        for side in 0..2 {
            let mut toy = Toy::new(w, h, set);
            // The search takes long, so there is only one for both sides.
            let mut course = Course {
                buzzers: places.buzzers.clone(),
                fits: places.fits,
                in_vain: true,
                ..Course::new(seed)
            };
            course.advance(Some(&mut toy), 0.05);
            let buzzer = course.buzzers[side].clone();
            let Some(buzzer) = buzzer else {
                // Nearly nothing can be reached with some odd ropes.
                assert!(
                    set.rope_length != 240.0 || set.rope_stiffness != 0.38,
                    "{side} {set:?} {w}"
                );
                println!("only one or none: {side} {set:?} {w}");
                continue;
            };
            let other = course.buzzers[1 - side].as_ref().unwrap_or(&buzzer).clone();
            assert!(buzzer.pos == other.pos || (buzzer.pos - other.pos).length() > APART * 0.8);
            if (set.rope_length, set.rope_stiffness) == (240.0, 0.38)
                && !matches!(set.design, Design::Balloon | Design::YoYo)
            {
                let both = buzzer.needs_cut && other.needs_cut;
                assert!(!both, "{set:?}: both are hard to reach");
            }
            let at_edge = [(buzzer.pos.x, w), (buzzer.pos.y, h)];
            assert!(at_edge.iter().any(|(p, size)| *p == DEPTH || *p == size - DEPTH));
            for _ in 0..30 {
                course.advance(Some(&mut toy), FRAME);
            }
            let time = GHOST_TIME / toy.weight() + 0.2;
            let hits = shoot(&mut course, &mut toy, buzzer.from, time);
            // The other one may be in the way, which is just as good.
            assert!(hits != [false; 2], "{buzzer:?} missed with {set:?} on {w}x{h}");
            assert_eq!(course.streak, 1);
        }
    }

    /// Someone who knows nothing of the ghosts and simply tries: pulls the ball
    /// to many places, lets go, and cuts the rope never or after a while.
    /// Returns how many of these shots hit, in 1/1000.
    fn player(set: Settings, size: Vec2, buzzer: &Buzzer) -> f32 {
        let (mut hits, mut shots) = (0, 0);
        for x in 1..24 {
            for y in 1..14 {
                let mut at = vec2(x as f32 / 24.0 * size.x, y as f32 / 14.0 * size.y);
                if set.design == Design::YoYo {
                    // The string stops the hand.
                    let reach = set.rope_length + 30.0;
                    at = vec2(
                        size.x / 2.0 + (x as f32 / 12.0 - 1.0) * reach,
                        y as f32 / 14.0 * reach,
                    );
                }
                if (at - buzzer.pos).length() < RUN_UP {
                    continue;
                }
                for cut in (1..13).map(|i| (i > 1).then_some(i as f32 * 0.05)) {
                    let away = at - vec2(size.x / 2.0, 0.0);
                    let far = away.length();
                    let ghost = Toy::ghost(size, set, away * (1.0 / far), far, Vec2::default());
                    hits += arrives(ghost, cut, buzzer) as u32;
                    shots += 1;
                }
            }
        }
        hits as f32 * 1000.0 / shots as f32
    }

    /// The report: cargo test --release --lib one_shot -- --nocapture
    #[test]
    fn one_shot_can_hit_both_wherever_they_are() {
        std::thread::scope(|threads| {
            for design in Design::ALL {
                for rope_length in [140.0, 240.0, 430.0] {
                    threads.spawn(move || {
                        let set = Settings { design, rope_length, ..Settings::DEFAULT };
                        let (mut pairs, mut single) = (Vec::new(), 0);
                        for seed in 0..3 {
                            let mut course = Course::new(seed * 77 + 1);
                            course.fit(&Toy::new(1975.0, 1170.0, set));
                            for turn in 0..5 {
                                let [Some(a), Some(b)] = course.buzzers.clone() else {
                                    single += 1;
                                    break;
                                };
                                assert!(a.front.y >= 0.0 && b.front.y >= 0.0, "one is below");
                                pairs.push((a, b));
                                // The next one has to go with the one that stays.
                                course.clear_place(turn % 2);
                                course.look_for_places();
                            }
                        }
                        let (mut edges, mut cuts) = ([0; 3], 0);
                        for (a, b) in &pairs {
                            for b in [a, b] {
                                let edge = if b.front.y > 0.0 { 2 } else { (b.front.x < 0.0) as usize };
                                edges[edge] += 1;
                            }
                            // In the game itself, not among ghosts.
                            let aims = [a.both, b.both].into_iter().flatten();
                            let hit = aims.clone().find(|aim| {
                                let mut toy = Toy::new(1975.0, 1170.0, set);
                                let mut course = Course::new(1);
                                course.fit(&toy);
                                course.buzzers = [Some(a.clone()), Some(b.clone())];
                                course.advance(None, 0.05);
                                for b in course.buzzers.iter_mut().flatten() {
                                    b.age = 1.0;
                                }
                                toy.shoot(aim.0, aim.1);
                                let mut hits = [false; 2];
                                for i in 0..(GHOST_TIME / toy.weight() / GHOST_STEP) as usize {
                                    if aim.2.is_some_and(|cut| i as f32 * GHOST_STEP >= cut) {
                                        toy.cut();
                                    }
                                    course.advance(Some(&mut toy), GHOST_STEP);
                                    hits = [0, 1].map(|i| hits[i] || course.hits[i]);
                                }
                                hits == [true; 2]
                            });
                            assert!(hit.is_some(), "{set:?}: no shot hits {a:?} and {b:?}");
                            cuts += hit.unwrap().2.is_some() as u32;
                        }
                        // Too light for so long a rope.
                        let light = design == Design::TableTennis && rope_length == 430.0;
                        assert!(light || single == 0, "{set:?}: only one buzzer");
                        println!(
                            "{design:?} {rope_length}: {} pairs, {cuts} need a cut, {single} times only one; left, right, top {edges:?}",
                            pairs.len()
                        );
                    });
                }
            }
        });
    }

    /// The report: cargo test --release --lib any_player -- --nocapture
    #[test]
    fn any_player_can_hit_every_buzzer() {
        std::thread::scope(|threads| {
            for design in Design::ALL {
                threads.spawn(move || {
                    let (mut found, mut shared) = (Vec::new(), 0);
                    for rope_length in [140.0, 240.0, 430.0] {
                        let set = Settings { design, rope_length, ..Settings::DEFAULT };
                        let size = vec2(1975.0, 1170.0);
                        for seed in 0..4 {
                            let mut course = Course::new(seed * 991 + 7);
                            course.fit(&Toy::new(size.x, size.y, set));
                            // On a long rope this one is too light to hit two.
                            let light = design == Design::TableTennis && rope_length == 430.0;
                            assert!(light || course.buzzers().count() == 2, "{set:?}");
                            let same = course.buzzers().all(|b| {
                                Some(b.front) == course.buzzers().next().map(|b| b.front)
                            });
                            shared += same as u32;
                            for b in course.buzzers() {
                                let share = player(set, size, b);
                                assert!(share > 0.0, "nobody can hit {b:?} with {set:?}");
                                found.push((share, b.front, b.needs_cut, rope_length));
                            }
                        }
                    }
                    found.sort_by(|a, b| a.0.total_cmp(&b.0));
                    let share: Vec<f32> = found.iter().map(|f| f.0).collect();
                    let on = |x: f32, y: f32| found.iter().filter(|f| f.1 == vec2(x, y)).count();
                    println!(
                        "{design:?}: of 1000 shots hit {:.1} (hardest) {:.1} (middle) {:.1} (easiest); left {} right {} top {} bottom {}, {} of {} need a cut, {shared} times on the same edge",
                        share[0],
                        share[share.len() / 2],
                        share[share.len() - 1],
                        on(1.0, 0.0),
                        on(-1.0, 0.0),
                        on(0.0, 1.0),
                        on(0.0, -1.0),
                        found.iter().filter(|f| f.2).count(),
                        found.len()
                    );
                });
            }
        });
    }

    /// Numbers for tuning: cargo test --lib how_hard -- --ignored --nocapture
    #[test]
    #[ignore]
    fn how_hard() {
        std::thread::scope(|threads| {
            for design in Design::ALL {
                threads.spawn(move || how_hard_with(design));
            }
        });
    }

    fn how_hard_with(design: Design) {
        {
            let set = Settings { design, ..Settings::DEFAULT };
            let mut edges = [[0; 2]; 4];
            let (mut near, mut any, mut shots) = ([0; 3], 0, 0);
            for seed in 0..10 {
                let toy = Toy::new(1975.0, 1170.0, set);
                let mut course = Course::new(seed * 77 + 5);
                course.fit(&toy);
                for side in 0..2 {
                    let Some(b) = course.buzzers[side].clone() else {
                        println!("no buzzer {side}");
                        continue;
                    };
                    let edge = match (b.front.x as i32, b.front.y as i32) {
                        (1, _) => 0,
                        (-1, _) => 1,
                        (_, 1) => 2,
                        _ => 3,
                    };
                    edges[edge][b.needs_cut as usize] += 1;
                    for (i, off) in [15.0, 40.0, 80.0].into_iter().enumerate() {
                        for k in 0..4 {
                            let a = k as f32 * 1.57 + 0.4;
                            let mut toy = Toy::new(1975.0, 1170.0, set);
                            let mut c =
                                Course { buzzers: course.buzzers.clone(), ..Course::new(1) };
                            c.fits = course.fits;
                            c.advance(None, 0.05);
                            for _ in 0..20 {
                                c.advance(Some(&mut toy), FRAME);
                            }
                            let time = GHOST_TIME / toy.weight();
                            let to = (b.from.0 + vec2(a.cos(), a.sin()) * off, b.from.1, b.from.2);
                            near[i] += shoot(&mut c, &mut toy, to, time)[side] as u32;
                        }
                    }
                }
                let mut toy = Toy::new(1975.0, 1170.0, set);
                for _ in 0..8 {
                    let a = course.random(-1.5, 1.5);
                    let far = course.random(150.0, 1100.0);
                    let to = vec2(987.0 + a.sin() * far, a.cos() * far);
                    any += (shoot(&mut course, &mut toy, (to, Vec2::default(), None), 4.0)
                        != [false; 2]) as u32;
                    shots += 1;
                }
            }
            println!(
                "{design:?}: left, right, top, bottom, each with and without the rope {edges:?}; off by 15/40/80 px still hits {:?} %; random shots {} %",
                near.map(|n| n * 100 / 80),
                any * 100 / shots
            );
        }
    }

    fn ready(set: Settings) -> (Toy, Course) {
        let mut toy = Toy::new(1975.0, 1170.0, set);
        let mut course = Course::new(3);
        course.new_ball(&toy);
        for _ in 0..1200 {
            course.advance(Some(&mut toy), FRAME);
        }
        (toy, course)
    }

    #[test]
    fn pushing_it_by_hand_or_from_close_by_does_not_count() {
        let (mut toy, mut course) = ready(Settings::DEFAULT);
        let buzzer = course.buzzers[0].clone().unwrap();
        toy.grab(toy.ball(), 0.0);
        for i in 0..60 {
            let far = 300.0 - i as f32 * 10.0;
            toy.drag_to(buzzer.pos + buzzer.front * far, i as f64 / 60.0);
            course.advance(Some(&mut toy), FRAME);
        }
        assert!(!course.buzzers[0].as_ref().unwrap().is_lit());
        // A flick right in front of it.
        toy.drag_to(buzzer.pos + buzzer.front * 110.0, 2.0);
        toy.drag_to(buzzer.pos + buzzer.front * 80.0, 2.016);
        toy.let_go(2.017);
        course.advance(Some(&mut toy), FRAME);
        course.advance(Some(&mut toy), FRAME);
        assert!(!course.buzzers[0].as_ref().unwrap().is_lit());
    }

    #[test]
    fn a_streak_grows_with_hits_and_ends_with_a_miss() {
        let (mut toy, mut course) = ready(Settings::DEFAULT);
        for n in 1..=6 {
            // One of the two can be reached without cutting the rope.
            let side = (0..2).find(|i| !course.buzzers[*i].as_ref().unwrap().needs_cut).unwrap();
            let buzzer = course.buzzers[side].clone().unwrap();
            assert!(shoot(&mut course, &mut toy, buzzer.from, 2.0)[side], "shot {n}");
            assert_eq!(course.streak, n);
            for _ in 0..2400 {
                course.advance(Some(&mut toy), FRAME);
            }
            assert!(toy.is_asleep(), "{:?} {:?} {:?}", toy.ball(), toy.velocity(), course.buzzers);
            assert!(!course.is_moving(), "all is quiet after a while");
            let [a, b] = [0, 1].map(|i| course.buzzers[i].clone().unwrap());
            assert!(a.front != b.front, "both on the same edge");
            let moved = if side == 0 { a } else { b };
            assert!((moved.pos - buzzer.pos).length() > MOVES, "it stays where it was");
        }
        // Only a little to the side.
        let to = toy.ball() + vec2(30.0, 0.0);
        assert_eq!(shoot(&mut course, &mut toy, (to, Vec2::default(), None), 30.0), [false; 2]);
        assert_eq!(course.streak, 0);
    }

    #[test]
    fn a_shot_with_a_cut_rope_brings_a_new_ball_and_gold_if_it_hits() {
        for design in Design::ALL {
            let set = Settings { design, ..Settings::DEFAULT };
            // Until there is a buzzer that needs it.
            let found = (0..40).find_map(|seed| {
                let mut course = Course::new(seed);
                course.fit(&Toy::new(1975.0, 1170.0, set));
                let side =
                    course.buzzers.iter().position(|b| b.as_ref().is_some_and(|b| b.needs_cut))?;
                Some((side, course.buzzers[side].clone().unwrap(), course))
            });
            let Some((side, buzzer, mut course)) = found else {
                // With the light ones it may never be necessary.
                let light = [Design::TableTennis, Design::YoYo, Design::Balloon];
                assert!(light.contains(&design), "no buzzer needs a cut with {design:?}");
                continue;
            };
            // As any player, it may need some tries.
            let hit = (0..20).find_map(|try_| {
                course.new_ball(&Toy::new(1975.0, 1170.0, set));
                let mut toy = Toy::new(1975.0, 1170.0, set);
                toy.shoot(buzzer.from.0, buzzer.from.1);
                let cut = buzzer.from.2.unwrap() + (try_ - 10) as f32 * 0.004;
                for step in 0..1000 {
                    if step as f32 * GHOST_STEP >= cut {
                        toy.cut();
                    }
                    course.advance(Some(&mut toy), GHOST_STEP);
                    if course.hits[side] {
                        return Some(toy);
                    }
                }
                None
            });
            let mut toy = hit.unwrap_or_else(|| panic!("{design:?} missed {buzzer:?}"));
            assert!(course.confetti.iter().any(|p| GOLD.contains(&p.colour)));
            let mut time = 0.0;
            while !toy.is_gone() {
                course.advance(Some(&mut toy), FRAME);
                time += FRAME;
                assert!(time < 15.0, "{design:?} does not leave");
            }
            assert!(course.wants_new_ball(&toy));
            course.new_ball(&Toy::new(1975.0, 1170.0, set));
            assert!(course.streak >= 1, "the new ball ends the streak");
        }
    }

    #[test]
    fn a_ball_cut_off_at_rest_stays_away() {
        let (mut toy, course) = ready(Settings::DEFAULT);
        toy.cut();
        assert!(!course.wants_new_ball(&toy));
    }

    #[test]
    fn no_buzzers_without_a_rope_or_if_switched_off() {
        for set in [
            Settings { roped: false, ..Settings::DEFAULT },
            Settings { buzzers: false, ..Settings::DEFAULT },
        ] {
            let (_, course) = ready(set);
            assert_eq!(course.buzzers().count(), 0);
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
                course.new_ball(&toy);
                shoot(
                    &mut course,
                    &mut toy,
                    (vec2(w * 0.3, h * 0.6), vec2(500.0, 0.0), Some(0.2)),
                    5.0,
                );
            }
        }
    }

    /// It happens between two pictures, so it has to be quick.
    #[test]
    #[ignore]
    fn placing_time() {
        for design in [Design::Basketball, Design::YoYo, Design::Balloon] {
            for rope_length in [60.0, 240.0, 800.0] {
                let toy =
                    Toy::new(1975.0, 1170.0, Settings { design, rope_length, ..Settings::DEFAULT });
                let mut course = Course::new(1);
                course.fit(&toy);
                let mut times: Vec<_> = (0..40)
                    .map(|i| {
                        let start = std::time::Instant::now();
                        let old = course.buzzers[i % 2].as_ref().map(|b| b.pos);
                        course.buzzers[i % 2] = course.place(i % 2, old);
                        start.elapsed()
                    })
                    .collect();
                times.sort();
                println!(
                    "place one, {design:?} {rope_length}: {:.1?}, at most {:.1?}",
                    times[20], times[39]
                );
            }
        }
    }
}
