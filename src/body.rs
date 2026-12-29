//! What makes a balloon a balloon: size and physics of every design.
//!
//! The sizes follow the real ones, but closer together: next to a car tyre of
//! 60 cm a table tennis ball of 4 cm could hardly be grabbed.

use crate::settings::Design;

/// Lengths are logical pixels, times are seconds.
#[derive(Clone, Copy, Debug)]
pub struct Body {
    pub radius: f32,
    /// 1 is a basketball. Heavy ones stretch the rope and do not care for it.
    pub mass: f32,
    /// Part of the usual gravity; the air carries a balloon.
    pub weight: f32,
    /// How much of its speed is left after hitting the floor.
    pub bounce: f32,
    /// Drag that grows with the speed, and drag that grows with its square.
    pub drag: f32,
    pub wind: f32,
    /// How soon it stops rolling.
    pub roll: f32,
    /// How fast it rolls out of the screen after the rope was cut.
    pub away: f32,
    /// Hangs on a string that winds up around its axle.
    pub reel: bool,
}

impl Design {
    pub const fn body(self) -> Body {
        let ball = Body {
            radius: 44.0,
            mass: 1.0,
            weight: 1.0,
            bounce: 0.72,
            drag: 0.7,
            wind: 0.00015,
            roll: 0.9,
            away: 420.0,
            reel: false,
        };
        match self {
            // Hardly weighs anything: jumps well, but the air stops it soon.
            Design::TableTennis => {
                Body { radius: 14.0, mass: 0.3, bounce: 0.82, wind: 0.0012, roll: 0.7, ..ball }
            }
            // The felt brakes it in the air and on the floor.
            Design::Tennis => {
                Body { radius: 21.0, mass: 0.6, bounce: 0.68, wind: 0.0004, roll: 1.6, ..ball }
            }
            Design::Basketball => ball,
            Design::Football => {
                Body { radius: 40.0, mass: 0.9, bounce: 0.64, wind: 0.0002, ..ball }
            }
            // Small and heavy: hardly jumps, but rolls and rolls.
            Design::Eight => Body {
                radius: 19.0,
                mass: 1.5,
                bounce: 0.28,
                drag: 0.45,
                wind: 0.00002,
                roll: 0.25,
                ..ball
            },
            // Sinks slowly, and no throw takes it far.
            Design::Balloon => Body {
                radius: 54.0,
                mass: 0.2,
                weight: 0.25,
                bounce: 0.5,
                wind: 0.014,
                roll: 1.5,
                away: 230.0,
                ..ball
            },
            Design::YoYo => {
                Body { radius: 22.0, mass: 0.7, bounce: 0.3, roll: 0.6, reel: true, ..ball }
            }
            // Soft dough: it lands with a plop.
            Design::Donut => {
                Body { radius: 28.0, mass: 0.6, bounce: 0.1, roll: 3.0, away: 300.0, ..ball }
            }
            Design::Tyre => {
                Body { radius: 74.0, mass: 2.4, bounce: 0.5, drag: 0.45, roll: 0.4, ..ball }
            }
        }
    }
}
