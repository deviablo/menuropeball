# My Menuropeball

A ball on a rope that hangs over your Linux desktop. Drag it, swing it, throw it, cut it off.

**Work in progress.** One screen only, no packages yet. In English and German.

## Using it

- **Left mouse button:** hold the ball, drag it and let go to throw it.
- **Right mouse button on the ball:** cuts the rope. The ball drops and rolls out of the screen.
- **Icon in the panel:** the right button opens a menu: settings, show or hide the ball (show also brings back one that rolled away), quit. The left button does nothing.
- **Settings:** nine toys – table tennis ball, tennis ball, basketball, football, billiard ball, balloon, yo-yo, donut and car tyre –, bounce, length, stiffness and colour of the rope, with or without a rope, start after signing in. Everything takes effect at once.

Each toy has its own size and its own physics: the balloon sinks slowly, the donut lands with a plop, the billiard ball hardly jumps but rolls and rolls, the tyre pulls the rope down, and the yo-yo runs up and down its string. When it hangs still, a tap on it gives it a tug and it climbs up again.

Clicks next to the ball go to the windows below. Without a panel for icons, start the program again: that brings the ball back or opens the settings.

## Installing

```sh
tools/install.sh             # for you only, below ~/.local; adds it to the app menu
tools/install.sh --remove    # takes it away again, your settings stay
```

## Building

Requires Rust, a C compiler, GTK 4.14 and libadwaita 1.5 with their development files. Runs on Wayland desktops with layer shell, such as COSMIC, KDE Plasma, Sway and Hyprland, but not GNOME. So far only tried on COSMIC.

```sh
cargo build --release
target/release/my-menuropeball
cargo test
```

Build before running: the settings window is a second program next to the first.

## About

By Deviablo, <https://github.com/deviablo/mymenuropeball>. MIT license, see [LICENSE](LICENSE).

The idea comes from the macOS app MenuRopeBall by Max Schneider. This project is written from scratch for Linux, uses none of its code or pictures and is not connected with it.
