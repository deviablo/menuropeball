//! Texts. The English one is the key, German is the only translation so far.

use std::sync::OnceLock;

const GERMAN: &[(&str, &str)] = &[
    ("Attach rope", "Seil befestigen"),
    ("Settings", "Einstellungen"),
    ("Quit", "Beenden"),
    ("Check for updates", "Auf Updates prüfen"),
    ("Looking for updates …", "Suche nach Updates …"),
    ("Ropeball is up to date", "Ropeball ist aktuell"),
    ("Update available", "Update vorhanden"),
    ("Could not check for updates", "Suche nach Updates fehlgeschlagen"),
    ("Is this computer online?", "Ist der Computer mit dem Internet verbunden?"),
    ("Installed version: ", "Installierte Version: "),
    ("New version: ", "Neue Version: "),
    ("Open on GitHub", "Auf GitHub öffnen"),
    ("Ball", "Ball"),
    ("Buzzers", "Buzzer"),
    ("Hit them with the ball for some confetti", "Triff sie mit dem Ball, dann regnet es Konfetti"),
    ("in a row", "in Folge"),
    ("Rope", "Seil"),
    ("General", "Allgemein"),
    ("Table tennis ball", "Tischtennisball"),
    ("Tennis ball", "Tennisball"),
    ("Basketball", "Basketball"),
    ("Football", "Fußball"),
    ("Billiard ball", "Billardkugel"),
    ("Balloon", "Luftballon"),
    ("Yo-yo", "Jo-Jo"),
    ("Donut", "Donut"),
    ("Car tyre", "Autoreifen"),
    ("Bounce", "Sprungkraft"),
    ("Length", "Länge"),
    ("Stiffness", "Steifheit"),
    ("Colour", "Farbe"),
    ("Without it the ball falls to the floor", "Ohne Seil fällt der Ball auf den Boden"),
    ("Start after signing in", "Nach dem Anmelden starten"),
    ("Restore defaults", "Standardwerte"),
    (
        "Ropeball cannot be shown on this desktop. It runs on COSMIC, KDE Plasma, Sway, Hyprland and GNOME, and on X11 desktops with transparent windows.",
        "Ropeball kann auf diesem Desktop nicht angezeigt werden. Es läuft unter COSMIC, KDE Plasma, Sway, Hyprland und GNOME sowie auf X11-Desktops mit durchsichtigen Fenstern.",
    ),
    ("Could not save: ", "Speichern fehlgeschlagen: "),
];

fn is_german() -> bool {
    static GERMAN: OnceLock<bool> = OnceLock::new();
    *GERMAN.get_or_init(|| {
        let set = |name| std::env::var(name).ok().filter(|v| !v.is_empty());
        let language = ["LC_ALL", "LC_MESSAGES", "LANG"].into_iter().find_map(set);
        let language = language.unwrap_or_default();
        // LANGUAGE is a list in order of preference, but means nothing in "C".
        let first = set("LANGUAGE").filter(|_| !language.is_empty() && language != "C");
        first.unwrap_or(language).starts_with("de")
    })
}

#[cfg(test)]
pub fn both(english: &str) -> [&'static str; 2] {
    GERMAN.iter().find(|(e, _)| *e == english).map(|(e, g)| [*e, *g]).unwrap()
}

pub fn t(english: &'static str) -> &'static str {
    let german = GERMAN.iter().find(|(e, _)| *e == english);
    debug_assert!(german.is_some(), "no translation for {english:?}");
    german.filter(|_| is_german()).map_or(english, |(_, g)| g)
}
