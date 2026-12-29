//! The icon in the panel and its menu.

use crate::Wish;
use ksni::blocking::TrayMethods;
use ksni::menu::{CheckmarkItem, MenuItem, StandardItem};
use ropeball::settings::{Design, Settings};
use ropeball::{APP_ID, draw, words::t};
use smithay_client_toolkit::reexports::calloop::channel::Sender;
use std::path::PathBuf;
use std::{env, fs, io};

pub type Handle = ksni::blocking::Handle<Tray>;

pub struct Tray {
    visible: bool,
    roped: bool,
    design: Design,
    /// The icon in one colour. Panels only adapt it to light and dark if it
    /// is a file, so it is put into the folder for temporary ones.
    symbol: Option<PathBuf>,
    /// In colour, in case there is no such file.
    icon: Vec<ksni::Icon>,
    wishes: Sender<Wish>,
}

/// None if this desktop has no place for such icons.
pub fn start(settings: Settings, wishes: Sender<Wish>) -> Option<Handle> {
    let tray = Tray {
        visible: true,
        roped: settings.roped,
        design: settings.design,
        symbol: symbol().inspect_err(|e| eprintln!("My Menuropeball: no symbol ({e})")).ok(),
        icon: icon(settings.design),
        wishes,
    };
    // After signing in the ball may be there before the panel is.
    match tray.assume_sni_available(true).spawn() {
        Ok(handle) => Some(handle),
        Err(error) => {
            eprintln!("My Menuropeball: no icon in the panel ({error})");
            None
        }
    }
}

fn symbol() -> io::Result<PathBuf> {
    let dir = env::var_os("XDG_RUNTIME_DIR")
        .ok_or_else(|| io::Error::other("XDG_RUNTIME_DIR is not set"))?;
    let path = PathBuf::from(dir).join("my-menuropeball-symbolic.svg");
    fs::write(&path, include_str!("../data/my-menuropeball-symbolic.svg"))?;
    Ok(path)
}

fn icon(design: Design) -> Vec<ksni::Icon> {
    let sizes = [24, 32, 48, 64];
    let pictures = sizes.into_iter().filter_map(|size| draw::picture(design, size));
    pictures
        .map(|p| {
            let argb = p.pixels().iter().flat_map(|c| {
                let c = c.demultiply();
                [c.alpha(), c.red(), c.green(), c.blue()]
            });
            ksni::Icon { width: p.width() as i32, height: p.height() as i32, data: argb.collect() }
        })
        .collect()
}

impl Tray {
    pub fn set(&mut self, visible: bool, settings: Settings) {
        self.visible = visible;
        self.roped = settings.roped;
        if self.design != settings.design {
            self.design = settings.design;
            self.icon = icon(settings.design);
        }
    }

    fn wish(&self, wish: Wish) {
        // Fails only while the program is ending.
        let _ = self.wishes.send(wish);
    }
}

impl ksni::Tray for Tray {
    /// Every click opens the menu, not only one with the right button.
    const MENU_ON_ACTIVATE: bool = true;

    fn id(&self) -> String {
        APP_ID.into()
    }

    fn title(&self) -> String {
        "My Menuropeball".into()
    }

    fn icon_name(&self) -> String {
        self.symbol.as_ref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        self.icon.clone()
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let show = if self.visible { "Hide ball" } else { "Show ball" };
        vec![
            StandardItem {
                label: t("Settings…").into(),
                activate: Box::new(|tray: &mut Self, token| tray.wish(Wish::OpenSettings(token))),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: t(show).into(),
                activate: Box::new(|tray: &mut Self, _| tray.wish(Wish::ShowOrHide)),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: t("Cut rope").into(),
                enabled: self.visible && self.roped,
                activate: Box::new(|tray: &mut Self, _| tray.wish(Wish::Cut)),
                ..Default::default()
            }
            .into(),
            CheckmarkItem {
                label: t("Attach rope").into(),
                checked: self.roped,
                activate: Box::new(|tray: &mut Self, _| tray.wish(Wish::Rope(!tray.roped))),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: t("Quit").into(),
                activate: Box::new(|tray: &mut Self, _| tray.wish(Wish::Quit)),
                ..Default::default()
            }
            .into(),
        ]
    }
}
