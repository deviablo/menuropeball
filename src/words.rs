//! Texts. The English one is the key, German is the only translation so far.

use std::sync::OnceLock;

const GERMAN: &[(&str, &str)] = &[
    ("Show ball", "Ball zeigen"),
    ("Hide ball", "Ball verstecken"),
    ("Cut rope", "Seil durchschneiden"),
    ("Attach rope", "Seil befestigen"),
    ("Settings", "Einstellungen"),
    ("Settings…", "Einstellungen …"),
    ("Quit", "Beenden"),
    ("Quit ball", "Ball beenden"),
    ("Ball", "Ball"),
    ("Rope", "Seil"),
    ("General", "Allgemein"),
    ("Stripe", "Streifen"),
    ("Beach ball", "Strandball"),
    ("Basketball", "Basketball"),
    ("Tennis ball", "Tennisball"),
    ("Donut", "Donut"),
    ("Eight ball", "Billardkugel"),
    ("Size", "Größe"),
    ("Bounce", "Sprungkraft"),
    ("Length", "Länge"),
    ("Stiffness", "Steifheit"),
    ("Colour", "Farbe"),
    ("Without it the ball falls to the floor", "Ohne Seil fällt der Ball auf den Boden"),
    ("Start after signing in", "Nach dem Anmelden starten"),
    ("Restore defaults", "Standardwerte"),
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

pub fn t(english: &'static str) -> &'static str {
    let german = GERMAN.iter().find(|(e, _)| *e == english);
    debug_assert!(german.is_some(), "no translation for {english:?}");
    german.filter(|_| is_german()).map_or(english, |(_, g)| g)
}
