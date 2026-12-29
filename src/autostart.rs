//! Start after signing in, with a file in `~/.config/autostart` as all Linux
//! desktops understand it.

use crate::{APP_ID, settings::config_dir};
use std::path::{Path, PathBuf};
use std::{env, fs, io};

fn path() -> PathBuf {
    config_dir().join("autostart").join(format!("{APP_ID}.desktop"))
}

/// Settings of the desktop switch an entry off instead of deleting it.
fn is_on(text: &str) -> bool {
    !text.is_empty()
        && !text.lines().filter_map(|l| l.split_once('=')).any(|(k, v)| {
            matches!(
                (k.trim(), v.trim()),
                ("Hidden", "true") | ("X-GNOME-Autostart-enabled", "false")
            )
        })
}

fn entry(program: &Path) -> String {
    // Spaces and the like need quotes, a percent sign has a meaning of its own.
    let mut quoted = String::new();
    for c in program.to_string_lossy().chars() {
        match c {
            '\\' => quoted.push_str("\\\\\\\\"),
            '"' | '`' | '$' => quoted.extend(['\\', '\\', c]),
            '%' => quoted.push_str("%%"),
            _ => quoted.push(c),
        }
    }
    format!("[Desktop Entry]\nType=Application\nName=Ropeball\nExec=\"{quoted}\"\n")
}

pub fn is_enabled() -> bool {
    is_on(&fs::read_to_string(path()).unwrap_or_default())
}

pub fn set(enabled: bool) -> io::Result<()> {
    let path = path();
    if enabled {
        fs::create_dir_all(path.parent().unwrap())?;
        let program = sibling("my-menuropeball")?;
        // A line break would start a line of its own in the entry.
        if program.to_string_lossy().contains(char::is_control) {
            return Err(io::Error::other("strange name of the program's folder"));
        }
        fs::write(path, entry(&program))
    } else {
        match fs::remove_file(path) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }
}

/// The ball and its settings window are installed next to each other.
pub fn sibling(name: &str) -> io::Result<PathBuf> {
    Ok(env::current_exe()?.with_file_name(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_desktop_can_switch_it_off() {
        let on = entry(Path::new("/opt/My Ball/50%"));
        assert!(on.contains("Exec=\"/opt/My Ball/50%%\"\n"));
        assert!(is_on(&on));
        assert!(!is_on(""));
        assert!(!is_on(&format!("{on}Hidden=true\n")));
        assert!(!is_on(&format!("{on}X-GNOME-Autostart-enabled=false\n")));
    }
}
