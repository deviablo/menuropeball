//! What is the same on every kind of desktop: the ball, its settings, the icon
//! in the panel and the wishes that come from outside.

use crate::tray;
use ropeball::UPDATE;
use ropeball::autostart;
use ropeball::control::{self, Word};
use ropeball::course::Course;
use ropeball::physics::Toy;
use ropeball::settings::Settings;
use smithay_client_toolkit::reexports::calloop::channel::{self, Channel};
use std::process::Command;
use std::time::{Instant, SystemTime};

/// What the panel icon and the settings window ask for.
#[derive(Debug)]
pub enum Wish {
    /// Hides the ball, or brings it back.
    Toggle,
    /// With the token that lets the window come to the front.
    OpenSettings(Option<String>),
    /// The same, but for the window that looks for a newer version.
    LookForUpdates(Option<String>),
    Reload,
    Again,
    Quit,
}

pub struct Game {
    pub settings: Settings,
    /// Kept for as long as the icon is to be there.
    _tray: Option<tray::Handle>,
    /// None while the ball is hidden.
    pub toy: Option<Toy>,
    pub course: Course,
    /// Of the place for the ball, in logical pixels.
    pub size: (u32, u32),
    started: Instant,
    /// None while the ball is at rest.
    last_frame: Option<Instant>,
}

impl Game {
    /// Also returns where the wishes arrive.
    pub fn start() -> (Game, Channel<Wish>) {
        let (wishes, from_outside) = channel::channel();
        let heard = wishes.clone();
        let listening = control::listen(move |word| {
            let _ = heard.send(match word {
                Word::Reload => Wish::Reload,
                Word::Again => Wish::Again,
                Word::Quit => Wish::Quit,
            });
        });
        if let Err(error) = listening {
            eprintln!("MenuRopeBall: settings will only work after a restart ({error})");
        }
        let settings = Settings::load();
        let game = Game {
            settings,
            _tray: tray::start(settings.design, wishes),
            toy: None,
            course: Course::new(seed()),
            size: (0, 0),
            started: Instant::now(),
            last_frame: None,
        };
        (game, from_outside)
    }

    /// Returns false if this was the wish to quit.
    pub fn fulfil(&mut self, wish: Wish) -> bool {
        match wish {
            Wish::Toggle if self.toy.is_some() => {
                self.toy = None;
                self.course.finish_shot();
                self.course.hide();
            }
            Wish::Toggle => self.show(),
            Wish::Reload => {
                self.settings = Settings::load();
                if let Some(toy) = &mut self.toy {
                    toy.apply(self.settings);
                    self.course.fit(toy);
                }
            }
            Wish::OpenSettings(token) => open_settings(token, &[]),
            Wish::LookForUpdates(token) => open_settings(token, &[UPDATE]),
            Wish::Again if self.toy.is_none() => self.show(),
            Wish::Again => open_settings(None, &[]),
            Wish::Quit => return false,
        }
        true
    }

    fn show(&mut self) {
        let (width, height) = self.size;
        if width > 0 && height > 0 {
            let mut toy = Toy::new(width as f32, height as f32, self.settings);
            self.course.new_ball(&mut toy);
            self.toy = Some(toy);
            self.last_frame = None;
        }
    }

    /// The first size also brings the ball.
    pub fn resize(&mut self, width: u32, height: u32) {
        let first = self.size == (0, 0);
        self.size = (width, height);
        match &mut self.toy {
            Some(toy) => {
                toy.resize(width as f32, height as f32);
                self.course.fit(toy);
            }
            None if first => self.show(),
            None => {}
        }
    }

    /// Seconds since the start, for the movements of the mouse.
    pub fn now(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    pub fn let_go(&mut self) {
        let now = self.now();
        if let Some(toy) = &mut self.toy {
            toy.let_go(now);
        }
    }

    /// Moves everything by the time since the last picture. Returns whether
    /// there has to be another one after this.
    pub fn advance(&mut self) -> bool {
        let now = Instant::now();
        if let Some(last) = self.last_frame {
            self.course.advance(self.toy.as_mut(), (now - last).as_secs_f32());
            if let Some(toy) = self.toy.take_if(|t| t.is_gone()) {
                self.course.finish_shot();
                if self.course.wants_new_ball(&toy) {
                    self.show();
                }
            }
        }
        let moving = self.toy.as_ref().is_some_and(|t| !t.is_asleep()) || self.course.is_moving();
        self.last_frame = moving.then_some(now);
        moving
    }

    /// The time that passes from now on does not count.
    pub fn pause(&mut self) {
        self.last_frame = None;
    }
}

/// Only so that the buzzer is not always in the same places.
fn seed() -> u64 {
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    now.map_or(1, |t| t.as_nanos() as u64)
}

pub fn open_settings(token: Option<String>, arguments: &[&str]) {
    let started = autostart::sibling("menuropeball-settings").and_then(|program| {
        let mut command = Command::new(program);
        command.args(arguments);
        if let Some(token) = token {
            command.env("XDG_ACTIVATION_TOKEN", token);
        }
        command.spawn()
    });
    match started {
        // Someone has to take note of its end, or a zombie stays behind.
        Ok(mut child) => drop(std::thread::spawn(move || child.wait())),
        Err(error) => eprintln!("MenuRopeBall: no settings window ({error})"),
    }
}
