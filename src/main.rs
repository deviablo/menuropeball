//! A ball on a rope that hangs over the desktop.

mod game;
mod tray;
mod wayland;
mod x11;

use ropeball::SORRY;
use ropeball::control::{self, Word};
use std::error::Error;

fn main() {
    if let Err(error) = run() {
        eprintln!("MenuRopeBall: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    // Held until the end, so that there is never a second ball.
    let Some(_only) = control::only_one()? else {
        return Ok(control::send(Word::Again)?); // the running ball takes over
    };
    let result = if let Some(desktop) = wayland::find() {
        wayland::run(desktop)
    } else {
        // GNOME, for example, only lets X11 programs do this.
        match x11::find() {
            Ok(desktop) => x11::run(desktop),
            Err(error) => {
                // From the app menu nobody sees what is printed.
                game::open_settings(None, &[SORRY]);
                return Err(format!("this desktop cannot show the ball ({error})").into());
            }
        }
    };
    control::stop_listening();
    result
}
