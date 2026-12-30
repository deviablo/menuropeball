//! What the ball and its settings window share.

pub mod autostart;
pub mod body;
pub mod control;
pub mod course;
pub mod draw;
mod letters;
pub mod physics;
pub mod settings;
pub mod words;

pub const APP_ID: &str = "io.github.deviablo.menuropeball";

/// Makes the settings program only say that this desktop cannot show the ball.
pub const SORRY: &str = "--sorry";

/// Makes the settings program look for a newer version instead.
pub const UPDATE: &str = "--update";
