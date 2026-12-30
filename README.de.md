# MenuRopeBall

Ein Ball am Seil, der über deinem Linux-Desktop hängt. Zieh ihn, schwing ihn, wirf ihn, schneide ihn ab. Im App-Menü heißt er **Ropeball**.

*English version: [README.md](README.md)*

## Herunterladen

| Dein System | Datei |
| --- | --- |
| Ubuntu, Pop!_OS, Debian | **[.deb herunterladen](https://github.com/deviablo/menuropeball/releases/download/v1.2.1/menuropeball_1.2.1_amd64.deb)** |
| Fedora, openSUSE | **[.rpm herunterladen](https://github.com/deviablo/menuropeball/releases/download/v1.2.1/menuropeball-1.2.1-1.x86_64.rpm)** |

Läuft unter COSMIC, GNOME, KDE Plasma, Sway und Hyprland sowie auf X11-Desktops mit durchsichtigen Fenstern, zum Beispiel Cinnamon und Xfce. Ausprobiert ist es unter COSMIC und mit dem Fenstermanager von GNOME 50. Rückmeldungen zu anderen Desktops sind [willkommen](https://github.com/deviablo/menuropeball/issues).

Du weißt nicht, wie es weitergeht? Siehe [Installieren](#installieren).

![Die neun Gegenstände](data/screenshots/toys.png)

## Bedienung

- **Linke Maustaste:** Ball festhalten, ziehen und zum Werfen loslassen.
- **Rechte Maustaste auf den Ball:** schneidet das Seil durch. Der Ball fällt und rollt aus dem Bildschirm.
- **Symbol in der Leiste:** Ein Klick blendet den Ball aus und wieder ein, auch einen weggerollten. Die rechte Maustaste öffnet ein Menü: Einstellungen, Auf Updates prüfen, Beenden.

Klicks neben den Ball gehen an die Fenster darunter. Gibt es keine Leiste für Symbole, starte das Programm noch einmal: Dann kommt der Ball zurück, oder die Einstellungen öffnen sich.

## Die Buzzer

![Ein Buzzer wird getroffen](data/screenshots/game.de.png)

Zwei rote Buzzer sitzen an den Rändern des Bildschirms: oben, links oder rechts, nie unten. Zieh den Ball zurück, bis das Seil spannt, ziele und lass los. Bei einem Treffer regnet es Konfetti, und der Buzzer wandert an eine andere Stelle.

- Ist ein Rand für das Seil zu weit weg, schneide es mit einem Rechtsklick durch, während der Ball fliegt. Lass die Maus dort, wo du losgelassen hast; auf den Ball musst du nicht klicken. Triffst du so, ist das Konfetti golden. Ein neuer Ball kommt von selbst, auch nach einem Fehlschuss.
- Manche Plätze sind viel schwieriger als andere, erreichbar ist aber jeder.
- Es zählt nur ein richtiger Schuss. Den Ball mit der Hand dagegenzuhalten, reicht nicht.
- Treffer in Folge werden gezählt, ein Schuss daneben beendet die Serie.
- Beide Buzzer mit einem Schuss: dreimal so viel Konfetti. Sie sitzen immer so, dass es einen solchen Schuss gibt. Der erste schleudert den Ball weiter, und wohin, hängt davon ab, wo du ihn triffst. Nur bei ausgefallenen Seilen, also sehr kurz, sehr lang oder sehr weich, gibt es manchmal nur einen Buzzer.

Mit den Buzzern hängt der Ball in der Mitte des Bildschirms, ohne sie weiter rechts. In den Einstellungen kannst du sie ausschalten.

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

In den Einstellungen wählst du außerdem Sprungkraft, Länge, Steifheit und Farbe des Seils, ob es überhaupt ein Seil gibt, ob Buzzer da sind und ob der Ball nach dem Anmelden startet. Alles wirkt sofort. Auf Deutsch und Englisch.

## Installieren

Benötigt GTK 4.14 und libadwaita 1.5, also zum Beispiel Ubuntu 24.04, Debian 13, Fedora 40 oder neuer.

1. [Lade](#herunterladen) die Datei für dein System herunter. Sie liegt danach im Ordner `Downloads`.
2. Öffne die Datei mit einem Doppelklick und wähle „Installieren“. Klappt das nicht, öffne ein Terminal und führe den Befehl für dein System aus:

```sh
sudo apt install ~/Downloads/menuropeball_1.2.1_amd64.deb        # Ubuntu, Pop!_OS, Debian
sudo dnf install ~/Downloads/menuropeball-1.2.1-1.x86_64.rpm     # Fedora
sudo zypper install --allow-unsigned-rpm ~/Downloads/menuropeball-1.2.1-1.x86_64.rpm  # openSUSE
```

3. Öffne „Ropeball“ im App-Menü.

Alle Versionen findest du auf der [Release-Seite](https://github.com/deviablo/menuropeball/releases) unter „Assets“.

Zum Entfernen: `sudo apt remove menuropeball`, mit `dnf` oder `zypper` genauso.

## Grenzen

- Der Ball bleibt auf einem Bildschirm.
- Unter GNOME und X11 bleibt er auch über Vollbildfenstern sichtbar. Blende ihn für Filme über das Symbol in der Leiste aus oder beende ihn. Bei Skalierungen wie 150 % kann er etwas unscharf sein.
- GNOME zeigt das Symbol in der Leiste nur mit der Erweiterung [AppIndicator Support](https://extensions.gnome.org/extension/615/appindicator-support/). Bei Ubuntu ist sie dabei, bei Fedora nicht. Ohne sie startest du Ropeball noch einmal, dann öffnen sich die Einstellungen; dort kannst du es auch beenden. Blendet ein einfacher Klick auf das Symbol den Ball unter GNOME nicht aus, versuche einen Doppelklick.
- Touchscreens werden nicht unterstützt.

## Datenschutz

Die App sammelt nichts. Sie geht nur ins Internet, wenn du „Auf Updates prüfen“ wählst: Dann fragt sie GitHub nach der Nummer der neuesten Version. Sie lädt und installiert nichts. Deine Einstellungen stehen in `~/.config/menuropeball/settings.conf`.

## Selbst bauen

Siehe [Building](README.md#building) in der englischen Fassung.

## Lizenz

Von Deviablo, unter der [MIT-Lizenz](LICENSE): Du darfst es benutzen, ändern und weitergeben.
