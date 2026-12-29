//! A socket through which the settings window, or a second start of the
//! program, talks to the running ball. One word per connection.

use std::fs::{File, TryLockError};
use std::io::{self, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::time::Duration;
use std::{env, fs, thread};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Word {
    /// The settings file has changed.
    Reload,
    /// Someone started the program again.
    Again,
    Quit,
}

impl Word {
    const ALL: [(Word, &'static str); 3] =
        [(Word::Reload, "reload"), (Word::Again, "again"), (Word::Quit, "quit")];
}

fn path(ending: &str) -> io::Result<PathBuf> {
    // Only the user can get into this folder, so only the user can send words.
    let dir = env::var_os("XDG_RUNTIME_DIR")
        .ok_or_else(|| io::Error::other("XDG_RUNTIME_DIR is not set"))?;
    Ok(PathBuf::from(dir).join(format!("my-menuropeball.{ending}")))
}

/// None if a ball is running already. The lock ends with the program, however
/// that ends; keep the file for as long.
pub fn only_one() -> io::Result<Option<File>> {
    let file = File::create(path("lock")?)?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(error)) => Err(error),
    }
}

/// Fails if no ball is running.
pub fn send(word: Word) -> io::Result<()> {
    let text = Word::ALL.iter().find(|(w, _)| *w == word).unwrap().1;
    UnixStream::connect(path("sock")?)?.write_all(text.as_bytes())
}

/// Calls `heard` from a thread of its own. Only for the one running ball:
/// takes the place of a socket that a crashed one has left behind.
pub fn listen(mut heard: impl FnMut(Word) + Send + 'static) -> io::Result<()> {
    let path = path("sock")?;
    match fs::remove_file(&path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let listener = UnixListener::bind(path)?;
    thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else {
                // Do not run hot if this does not pass.
                thread::sleep(Duration::from_secs(1));
                continue;
            };
            let _ = stream.set_read_timeout(Some(Duration::from_secs(1)));
            let mut text = String::new();
            let _ = stream.take(32).read_to_string(&mut text);
            if let Some((word, _)) = Word::ALL.iter().find(|(_, t)| *t == text) {
                heard(*word);
            }
        }
    });
    Ok(())
}

pub fn stop_listening() {
    if let Ok(path) = path("sock") {
        let _ = fs::remove_file(path);
    }
}
