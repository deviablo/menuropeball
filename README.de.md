# MenuRopeBall

Ein Ball am Seil, der über deinem Linux-Desktop hängt. Zieh ihn, schwing ihn, wirf ihn, schneide ihn ab. Im App-Menü heißt er **Ropeball**.

Dies ist ein freies Linux-Projekt von Deviablo und **nicht die macOS-App MenuRopeBall von Max Schneider**, siehe [Lizenz](#lizenz).

*English version: [README.md](README.md)*

## Herunterladen

| Dein System | Datei |
| --- | --- |
| Ubuntu, Pop!_OS, Debian | **[.deb herunterladen](https://github.com/deviablo/menuropeball/releases/download/v1.0.0/menuropeball_1.0.0_amd64.deb)** |
| Fedora, openSUSE | **[.rpm herunterladen](https://github.com/deviablo/menuropeball/releases/download/v1.0.0/menuropeball-1.0.0-1.x86_64.rpm)** |

**Benötigt COSMIC, KDE Plasma, Sway oder Hyprland mit Wayland. Unter GNOME läuft es nicht**, also nicht auf dem üblichen Desktop von Ubuntu und Fedora. Ausprobiert ist es bisher nur unter COSMIC.

Du weißt nicht, wie es weitergeht? Siehe [Installieren](#installieren).

![Die neun Gegenstände](data/screenshots/toys.png)

## Bedienung

- **Linke Maustaste:** Ball festhalten, ziehen und zum Werfen loslassen.
- **Rechte Maustaste auf den Ball:** schneidet das Seil durch. Der Ball fällt und rollt aus dem Bildschirm.
- **Symbol in der Leiste:** Die rechte Maustaste öffnet ein Menü: Einstellungen, Ball einblenden (holt auch einen weggerollten zurück) oder ausblenden, Beenden. Die linke macht nichts.

Klicks neben den Ball gehen an die Fenster darunter. Gibt es keine Leiste für Symbole, starte das Programm noch einmal: Dann kommt der Ball zurück, oder die Einstellungen öffnen sich.

## Die Gegenstände

Jeder hat seine eigene Größe und seine eigene Physik.

| Gegenstand | Verhalten |
| --- | --- |
| Tischtennisball | wiegt kaum etwas, springt gut, die Luft bremst ihn schnell |
| Tennisball | der Filz bremst ihn in der Luft und am Boden |
| Basketball | springt am höchsten |
| Fußball | etwas leichter, springt weniger |
| Billardkugel | klein und schwer, springt kaum, rollt aber sehr lange |
| Luftballon | sinkt langsam, fliegt nie weit |
| Jo-Jo | läuft an der Schnur auf und ab; ein kurzer Klick gibt ihm einen Ruck, und es klettert wieder hoch |
| Donut | plumpst |
| Autoreifen | groß und schwer, dehnt das Seil |

<img src="data/screenshots/settings.de.png" alt="Einstellungen" width="360">

In den Einstellungen wählst du außerdem Sprungkraft, Länge, Steifheit und Farbe des Seils, ob es überhaupt ein Seil gibt und ob der Ball nach dem Anmelden startet. Alles wirkt sofort. Auf Deutsch und Englisch.

## Installieren

Benötigt GTK 4.14 und libadwaita 1.5, also zum Beispiel Ubuntu 24.04, Debian 13, Fedora 40 oder neuer.

1. [Lade](#herunterladen) die Datei für dein System herunter. Sie liegt danach im Ordner `Downloads`.
2. Öffne die Datei mit einem Doppelklick und wähle „Installieren“. Klappt das nicht, öffne ein Terminal und führe den Befehl für dein System aus:

```sh
sudo apt install ~/Downloads/menuropeball_1.0.0_amd64.deb        # Ubuntu, Pop!_OS, Debian
sudo dnf install ~/Downloads/menuropeball-1.0.0-1.x86_64.rpm     # Fedora
sudo zypper install --allow-unsigned-rpm ~/Downloads/menuropeball-1.0.0-1.x86_64.rpm  # openSUSE
```

3. Öffne „Ropeball“ im App-Menü.

Alle Versionen findest du auf der [Release-Seite](https://github.com/deviablo/menuropeball/releases) unter „Assets“.

Zum Entfernen: `sudo apt remove menuropeball`, mit `dnf` oder `zypper` genauso.

## Grenzen

- Der Ball bleibt auf einem Bildschirm.
- Touchscreens werden nicht unterstützt.

## Datenschutz

Die App benutzt kein Netzwerk und sammelt nichts. Deine Einstellungen stehen in `~/.config/menuropeball/settings.conf`.

## Selbst bauen

Siehe [Building](README.md#building) in der englischen Fassung.

## Lizenz

Von Deviablo, unter der [MIT-Lizenz](LICENSE): Du darfst es benutzen, ändern und weitergeben.

Dies ist nicht die macOS-App MenuRopeBall von Max Schneider, von der die Idee stammt. Dieses Projekt ist für Linux von Grund auf neu geschrieben, verwendet weder Code noch Bilder daraus und steht in keiner Verbindung zu ihr oder ihrem Entwickler.
