//! What the user can choose, kept as `name = value` lines in
//! `~/.config/menuropeball/settings.conf`.

use std::ops::RangeInclusive;
use std::path::PathBuf;
use std::{env, fs, io};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Design {
    TableTennis,
    Tennis,
    Basketball,
    Football,
    Eight,
    Balloon,
    YoYo,
    Donut,
    Tyre,
}

impl Design {
    pub const ALL: [Design; 9] = [
        Design::TableTennis,
        Design::Tennis,
        Design::Basketball,
        Design::Football,
        Design::Eight,
        Design::Balloon,
        Design::YoYo,
        Design::Donut,
        Design::Tyre,
    ];

    /// For the settings file.
    pub fn id(self) -> &'static str {
        match self {
            Design::TableTennis => "table-tennis",
            Design::Tennis => "tennis",
            Design::Basketball => "basketball",
            Design::Football => "football",
            Design::Eight => "eight",
            Design::Balloon => "balloon",
            Design::YoYo => "yo-yo",
            Design::Donut => "donut",
            Design::Tyre => "tyre",
        }
    }

    /// For people, in English.
    pub fn name(self) -> &'static str {
        match self {
            Design::TableTennis => "Table tennis ball",
            Design::Tennis => "Tennis ball",
            Design::Basketball => "Basketball",
            Design::Football => "Football",
            Design::Eight => "Billiard ball",
            Design::Balloon => "Balloon",
            Design::YoYo => "Yo-yo",
            Design::Donut => "Donut",
            Design::Tyre => "Car tyre",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub design: Design,
    /// 1 is as the design does it by nature, 0 not at all, 2 twice as much.
    pub bounce: f32,
    pub roped: bool,
    /// Logical pixels.
    pub rope_length: f32,
    /// 0 is a rubber band, 1 hardly gives way.
    pub rope_stiffness: f32,
    /// 0xRRGGBB
    pub rope_colour: u32,
    /// Whether there is something to aim at.
    pub buzzers: bool,
}

impl Settings {
    pub const BOUNCE: RangeInclusive<f32> = 0.0..=2.0;
    pub const ROPE_LENGTH: RangeInclusive<f32> = 60.0..=800.0;
    pub const ROPE_STIFFNESS: RangeInclusive<f32> = 0.0..=1.0;

    pub const DEFAULT: Settings = Settings {
        design: Design::Basketball,
        bounce: 1.0,
        roped: true,
        rope_length: 240.0,
        rope_stiffness: 0.38,
        rope_colour: 0xd9b07a,
        buzzers: true,
    };

    /// Missing or broken lines simply mean the default.
    pub fn parse(text: &str) -> Settings {
        let mut s = Settings::DEFAULT;
        let number = |v: &str, range: RangeInclusive<f32>, default: f32| match v.parse::<f32>() {
            Ok(n) if n.is_finite() => n.clamp(*range.start(), *range.end()),
            _ => default,
        };
        for (name, v) in text.lines().filter_map(|l| l.split_once('=')) {
            let v = v.trim();
            match name.trim() {
                "design" => {
                    let known = Design::ALL.into_iter().find(|d| d.id() == v);
                    s.design = known.unwrap_or(s.design);
                }
                "bounce_factor" => s.bounce = number(v, Self::BOUNCE, s.bounce),
                "buzzers" => s.buzzers = v.parse().unwrap_or(s.buzzers),
                "roped" => s.roped = v.parse().unwrap_or(s.roped),
                "rope_length" => s.rope_length = number(v, Self::ROPE_LENGTH, s.rope_length),
                "rope_stiffness" => {
                    s.rope_stiffness = number(v, Self::ROPE_STIFFNESS, s.rope_stiffness)
                }
                "rope_colour" => {
                    let hex = v.strip_prefix('#').filter(|h| h.len() == 6);
                    let colour = hex.and_then(|h| u32::from_str_radix(h, 16).ok());
                    s.rope_colour = colour.unwrap_or(s.rope_colour);
                }
                _ => {}
            }
        }
        s
    }

    pub fn to_text(&self) -> String {
        format!(
            "design = {}\nbounce_factor = {}\nroped = {}\nrope_length = {}\nrope_stiffness = {}\nrope_colour = #{:06x}\nbuzzers = {}\n",
            self.design.id(),
            self.bounce,
            self.roped,
            self.rope_length,
            self.rope_stiffness,
            self.rope_colour,
            self.buzzers,
        )
    }

    pub fn load() -> Settings {
        Settings::parse(&fs::read_to_string(path()).unwrap_or_default())
    }

    pub fn save(&self) -> io::Result<()> {
        let path = path();
        fs::create_dir_all(path.parent().unwrap())?;
        // Never leave half a file; both programs may write.
        let new = path.with_extension(format!("{}.new", std::process::id()));
        fs::write(&new, self.to_text())?;
        fs::rename(new, path)
    }
}

/// `~/.config`, or what the desktop uses in its place.
pub fn config_dir() -> PathBuf {
    env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".config"))
}

fn path() -> PathBuf {
    config_dir().join("menuropeball").join("settings.conf")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn survives_saving_and_loading() {
        for design in Design::ALL {
            let s = Settings {
                design,
                bounce: 0.25,
                roped: false,
                rope_length: 333.0,
                rope_stiffness: 0.75,
                rope_colour: 0x00ff7f,
                buzzers: false,
            };
            assert_eq!(Settings::parse(&s.to_text()), s);
        }
    }

    #[test]
    fn nonsense_does_no_harm() {
        assert_eq!(Settings::parse(""), Settings::DEFAULT);
        let bad = "design = cube\nbounce_factor = NaN\nrope_length = x\nroped = maybe\nrope_colour = #é1234\n=\nfoo";
        assert_eq!(Settings::parse(bad), Settings::DEFAULT);
        let wild = Settings::parse("bounce_factor = 5\nrope_length = -3");
        assert_eq!((wild.bounce, wild.rope_length), (2.0, 60.0));
    }

    /// Whatever is in the file, the values stay within their limits.
    #[test]
    fn random_files_do_no_harm() {
        let parts = "design radius bounce_factor roped rope_length rope_stiffness rope_colour = # - . e inf NaN true 9 0 1e39 -1 ü \u{0} \n \r tyre";
        let parts: Vec<&str> = parts.split(' ').collect();
        let mut seed = 1u64;
        for _ in 0..50_000 {
            let mut text = String::new();
            for _ in 0..12 {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                text.push_str(parts[(seed >> 33) as usize % parts.len()]);
            }
            let s = Settings::parse(&text);
            assert!(Settings::BOUNCE.contains(&s.bounce));
            assert!(Settings::ROPE_LENGTH.contains(&s.rope_length));
            assert!(Settings::ROPE_STIFFNESS.contains(&s.rope_stiffness));
            assert!(s.rope_colour <= 0xffffff);
        }
    }
}
