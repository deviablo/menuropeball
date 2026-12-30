# MenuRopeBall

A ball on a rope that hangs over your Linux desktop. Drag it, swing it, throw it, cut it off. In the app menu it is called **Ropeball**.

*Deutsche Fassung: [README.de.md](README.de.md)*

## Download

| Your system | File |
| --- | --- |
| Ubuntu, Pop!_OS, Debian | **[Download .deb](https://github.com/deviablo/menuropeball/releases/download/v1.2.1/menuropeball_1.2.1_amd64.deb)** |
| Fedora, openSUSE | **[Download .rpm](https://github.com/deviablo/menuropeball/releases/download/v1.2.1/menuropeball-1.2.1-1.x86_64.rpm)** |

Runs on COSMIC, GNOME, KDE Plasma, Sway and Hyprland, and on X11 desktops with transparent windows, such as Cinnamon and Xfce. Tried on COSMIC and with the window manager of GNOME 50; reports from other desktops are [welcome](https://github.com/deviablo/menuropeball/issues).

Not sure how to go on? See [Installing](#installing).

![The nine toys](data/screenshots/toys.png)

## Using it

- **Left mouse button:** hold the ball, drag it and let go to throw it.
- **Right mouse button on the ball:** cuts the rope. The ball drops and rolls out of the screen.
- **Icon in the panel:** a click hides the ball or shows it again, also one that rolled away. The right button opens a menu: settings, check for updates, quit.

Clicks next to the ball go to the windows below. Without a panel for icons, start the program again: that brings the ball back or opens the settings.

## The buzzers

![Hitting a buzzer](data/screenshots/game.png)

Two red buzzers sit on the edges of the screen: at the top, left or right, never at the bottom. Pull the ball back until the rope is taut, aim and let go. A hit makes confetti rain, and the buzzer moves on to another place.

- For edges beyond the reach of the rope, cut it with a right click while the ball is flying. Leave the mouse where you let go, there is no need to click on the ball. If you hit, the confetti is golden. A new ball comes by itself, also after a miss.
- Some places are much harder than others, but the ball can get to every one of them.
- Only a real shot counts. Pushing the ball against a buzzer by hand does not.
- Hits in a row are counted; a shot that misses ends the streak.
- Both buzzers with one shot: three times as much confetti. They are always placed so that such a shot exists. The first one flings the ball on its way, and where to depends on where you hit it. Only with odd ropes, very short, very long or very soft, there may be just one buzzer.

With the buzzers the ball hangs in the middle of the screen, without them farther to the right. You can switch them off in the settings.

## The toys

Each has its own size and its own physics.

| Toy | How it behaves |
| --- | --- |
| Table tennis ball | hardly weighs anything, jumps well, the air stops it soon |
| Tennis ball | the felt brakes it in the air and on the floor |
| Basketball | jumps highest |
| Football | a little lighter, jumps less |
| Billiard ball | small and heavy, hardly jumps, but rolls and rolls |
| Balloon | sinks slowly, no throw takes it far |
| Yo-yo | runs up and down its string; a tap gives it a tug and it climbs up again |
| Donut | lands with a plop |
| Car tyre | big and heavy, pulls the rope down |

<img src="data/screenshots/settings.png" alt="Settings" width="360">

In the settings you also choose bounce, length, stiffness and colour of the rope, whether there is a rope at all, whether there are buzzers, and whether the ball starts after signing in. Everything takes effect at once. In English and German.

## Installing

Requires GTK 4.14 and libadwaita 1.5, for example Ubuntu 24.04, Debian 13, Fedora 40 or later.

1. [Download](#download) the file for your system. It ends up in your `Downloads` folder.
2. Open the file with a double click and choose “Install”. If that does not work, open a terminal and run the command for your system:

```sh
sudo apt install ~/Downloads/menuropeball_1.2.1_amd64.deb        # Ubuntu, Pop!_OS, Debian
sudo dnf install ~/Downloads/menuropeball-1.2.1-1.x86_64.rpm     # Fedora
sudo zypper install --allow-unsigned-rpm ~/Downloads/menuropeball-1.2.1-1.x86_64.rpm  # openSUSE
```

3. Open “Ropeball” from the app menu.

All versions are on the [releases page](https://github.com/deviablo/menuropeball/releases), under “Assets”.

To remove it: `sudo apt remove menuropeball`, or the same with `dnf` or `zypper`.

## Limits

- The ball stays on one screen.
- On GNOME and X11 it also stays above full-screen windows; hide it with the icon in the panel, or quit it, to watch a film. With scales such as 150 % it can look a little blurred.
- GNOME shows the icon in the panel only with the extension [AppIndicator Support](https://extensions.gnome.org/extension/615/appindicator-support/). Ubuntu has it built in, Fedora does not. Without it, start Ropeball again to open the settings; there you can also quit it. If a single click on the icon does not hide the ball on GNOME, try a double click.
- Touchscreens are not supported.

## Privacy

The app collects nothing. It only goes online when you choose “Check for updates”: then it asks GitHub for the number of the newest version. It does not download or install anything. Your settings are in `~/.config/menuropeball/settings.conf`.

## Building

```sh
sudo apt install rustup build-essential libgtk-4-dev libadwaita-1-dev rpm
rustup default stable
cargo test                  # all tests
cargo build --release && target/release/menuropeball
packaging/build.sh          # .deb and .rpm in dist/
tools/install.sh            # for you only, below ~/.local; --remove takes it away again
```

Build before running: the settings window is a second program next to the first. Remove a copy below `~/.local` before you install a package, or the app menu keeps starting that one.

## License

By Deviablo, under the [MIT license](LICENSE): you may use, change and share it.
