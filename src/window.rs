//! The settings window, a small program of its own: the ball does not need
//! GTK, and most of the time nobody needs this window.

mod update;

use adw::prelude::*;
use gtk::{gdk, gio, glib};
use ropeball::control::{self, Word};
use ropeball::settings::{Design, Settings};
use ropeball::{APP_ID, SORRY, UPDATE, autostart, draw, words::t};
use std::cell::{Cell, RefCell};
use std::ops::RangeInclusive;
use std::rc::Rc;

fn main() -> glib::ExitCode {
    // A second start hands its arguments to the first and ends.
    let app = adw::Application::builder()
        .application_id(format!("{APP_ID}-settings"))
        .flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();
    app.connect_startup(|_| {
        let css = gtk::CssProvider::new();
        css.load_from_string(".design:checked { box-shadow: inset 0 0 0 2px @accent_bg_color; }");
        if let Some(display) = gdk::Display::default() {
            let priority = gtk::STYLE_PROVIDER_PRIORITY_APPLICATION;
            gtk::style_context_add_provider_for_display(&display, &css, priority);
        }
    });
    app.connect_command_line(|app, line| {
        let arguments = line.arguments();
        let wanted = |word| arguments.iter().any(|a| a.to_str() == Some(word));
        let (name, open): (_, fn(&adw::Application) -> adw::ApplicationWindow) = if wanted(UPDATE) {
            ("update", look_for_updates)
        } else if wanted(SORRY) {
            ("sorry", say_sorry)
        } else {
            ("settings", Window::open)
        };
        let window = app.windows().into_iter().find(|w| w.widget_name() == name);
        let window = window.unwrap_or_else(|| {
            let window = open(app);
            window.set_widget_name(name);
            window.upcast()
        });
        window.present();
        glib::ExitCode::SUCCESS
    });
    app.run()
}

fn say_sorry(app: &adw::Application) -> adw::ApplicationWindow {
    let text = gtk::Label::builder()
        .label(t("Ropeball cannot be shown on this desktop. It runs on COSMIC, KDE Plasma, Sway, Hyprland and GNOME, and on X11 desktops with transparent windows."))
        .wrap(true)
        .max_width_chars(45)
        .build();
    small_window(app, &text)
}

fn small_window(app: &adw::Application, content: &impl IsA<gtk::Widget>) -> adw::ApplicationWindow {
    content.set_margin_top(MARGIN);
    content.set_margin_bottom(MARGIN);
    content.set_margin_start(MARGIN);
    content.set_margin_end(MARGIN);
    let view = adw::ToolbarView::new();
    view.add_top_bar(&adw::HeaderBar::builder().decoration_layout(":close").build());
    view.set_content(Some(content));
    let window = adw::ApplicationWindow::builder().application(app).title("Ropeball");
    window.resizable(false).content(&view).build()
}

/// Says whether there is a newer version. Getting it is up to the user.
fn look_for_updates(app: &adw::Application) -> adw::ApplicationWindow {
    let heading = gtk::Label::builder().label(t("Looking for updates …")).build();
    heading.add_css_class("title-3");
    let details = gtk::Label::builder()
        .label(format!("{}{}", t("Installed version: "), update::VERSION))
        .justify(gtk::Justification::Center)
        .build();
    let github = gtk::Button::builder()
        .label(t("Open on GitHub"))
        .halign(gtk::Align::Center)
        .margin_top(12)
        .visible(false)
        .build();
    let content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(6)
        .valign(gtk::Align::Center)
        .width_request(300)
        .build();
    content.append(&heading);
    content.append(&details);
    content.append(&github);
    let window = small_window(app, &content);

    let parent = window.downgrade();
    github.connect_clicked(move |_| {
        let closing = parent.clone();
        gtk::UriLauncher::new(update::PROJECT).launch(
            parent.upgrade().as_ref(),
            gio::Cancellable::NONE,
            move |result| match result {
                Ok(()) => closing.upgrade().iter().for_each(|w| w.close()),
                Err(error) => eprintln!("MenuRopeBall: no browser ({error})"),
            },
        );
    });
    glib::spawn_future_local(async move {
        let result = gio::spawn_blocking(update::look).await;
        let result = result.unwrap_or_else(|_| Err("the search broke off".into()));
        match result {
            Ok(None) => heading.set_label(t("Ropeball is up to date")),
            Ok(Some(newest)) => {
                heading.set_label(t("Update available"));
                let installed = details.label();
                details.set_label(&format!("{}{newest}\n{installed}", t("New version: ")));
                github.set_visible(true);
            }
            Err(error) => {
                eprintln!("MenuRopeBall: no answer about updates ({error})");
                heading.set_label(t("Could not check for updates"));
                details.set_label(t("Is this computer online?"));
            }
        }
    });
    window
}

/// The same on all sides of the window and between its parts.
const MARGIN: i32 = 24;

type Setter = fn(&mut Settings, f32);

struct Window {
    settings: Cell<Settings>,
    /// While the controls are being set, they do not report changes.
    filling: Cell<bool>,
    designs: Vec<(Design, gtk::ToggleButton)>,
    bounce: gtk::Scale,
    roped: adw::SwitchRow,
    rope_length: gtk::Scale,
    rope_stiffness: gtk::Scale,
    rope_colour: gtk::ColorDialogButton,
    rope_rows: Vec<adw::ActionRow>,
    buzzers: adw::SwitchRow,
    autostart: adw::SwitchRow,
    toasts: adw::ToastOverlay,
    /// So that a failure is only reported once.
    failed: RefCell<Option<String>>,
}

impl Window {
    fn open(app: &adw::Application) -> adw::ApplicationWindow {
        let ball = adw::PreferencesGroup::builder().title(t("Ball")).build();
        let choice = gtk::FlowBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .homogeneous(true)
            .min_children_per_line(5)
            .max_children_per_line(5)
            .row_spacing(6)
            .column_spacing(6)
            .margin_top(8)
            .margin_bottom(8)
            .margin_start(8)
            .margin_end(8)
            .build();
        let mut designs: Vec<(Design, gtk::ToggleButton)> = Vec::new();
        for design in Design::ALL {
            let button = gtk::ToggleButton::builder().tooltip_text(t(design.name())).build();
            button.update_property(&[gtk::accessible::Property::Label(t(design.name()))]);
            button.add_css_class("flat");
            button.add_css_class("design");
            button.set_child(Some(&picture(design)));
            button.set_group(designs.first().map(|(_, b)| b));
            choice.append(&button);
            designs.push((design, button));
        }
        // As a row, or the group would put it below all rows.
        let row = adw::PreferencesRow::builder().child(&choice).activatable(false).build();
        row.set_focusable(false);
        ball.add(&row);
        let (row, bounce) = slider("Bounce", Settings::BOUNCE);
        // As it is by nature.
        bounce.add_mark(1.0, gtk::PositionType::Bottom, None);
        ball.add(&row);

        let rope = adw::PreferencesGroup::builder().title(t("Rope")).build();
        let roped = adw::SwitchRow::builder()
            .title(t("Attach rope"))
            .subtitle(t("Without it the ball falls to the floor"))
            .build();
        rope.add(&roped);
        let (length_row, rope_length) = slider("Length", Settings::ROPE_LENGTH);
        let (stiffness_row, rope_stiffness) = slider("Stiffness", Settings::ROPE_STIFFNESS);
        let dialog = gtk::ColorDialog::builder().with_alpha(false).build();
        let rope_colour = gtk::ColorDialogButton::new(Some(dialog));
        rope_colour.set_valign(gtk::Align::Center);
        let colour_row = adw::ActionRow::builder().title(t("Colour")).build();
        colour_row.add_suffix(&rope_colour);
        colour_row.set_activatable_widget(Some(&rope_colour));
        let rope_rows = vec![length_row, stiffness_row, colour_row];
        for row in &rope_rows {
            rope.add(row);
        }

        let general = adw::PreferencesGroup::builder().title(t("General")).build();
        let start = adw::SwitchRow::builder().title(t("Start after signing in")).build();
        let buzzers = adw::SwitchRow::builder()
            .title(t("Buzzers"))
            .subtitle(t("Hit them with the ball for some confetti"))
            .build();
        general.add(&buzzers);
        general.add(&start);

        let defaults = gtk::Button::builder().label(t("Restore defaults")).hexpand(true).build();
        let quit = gtk::Button::builder().label(t("Quit")).hexpand(true).build();
        let buttons = gtk::Box::builder().spacing(12).homogeneous(true).build();
        buttons.append(&defaults);
        buttons.append(&quit);
        let last = adw::PreferencesGroup::new();
        last.add(&buttons);

        let page = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(MARGIN)
            .margin_top(MARGIN - 10) // a heading brings some space of its own
            .margin_bottom(MARGIN)
            .margin_start(MARGIN)
            .margin_end(MARGIN)
            .width_request(440)
            .build();
        for group in [&ball, &rope, &general, &last] {
            page.append(group);
        }
        // As high as its content, but never higher than the screen.
        let scrolled = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .max_content_height(screen_height() - 160)
            .child(&page)
            .build();
        let toasts = adw::ToastOverlay::new();
        toasts.set_child(Some(&scrolled));
        let view = adw::ToolbarView::builder().top_bar_style(adw::ToolbarStyle::Raised).build();
        view.add_top_bar(&adw::HeaderBar::builder().decoration_layout(":close").build());
        view.set_content(Some(&toasts));
        let window = adw::ApplicationWindow::builder()
            .application(app)
            .title(t("Settings"))
            .resizable(false)
            .content(&view)
            .build();

        let this = Rc::new(Window {
            settings: Cell::new(Settings::load()),
            filling: Cell::new(false),
            designs,
            bounce,
            roped,
            rope_length,
            rope_stiffness,
            rope_colour,
            rope_rows,
            buzzers,
            autostart: start,
            toasts,
            failed: RefCell::new(None),
        });
        this.fill();
        this.connect();
        let w = this.clone();
        defaults.connect_clicked(move |_| w.replace(Settings::DEFAULT));
        let closing = window.downgrade();
        quit.connect_clicked(move |_| {
            let _ = control::send(Word::Quit);
            if let Some(window) = closing.upgrade() {
                window.close();
            }
        });
        // Someone may have edited the file meanwhile.
        window.connect_is_active_notify(move |window| {
            if window.is_active() {
                this.settings.set(Settings::load());
                this.fill();
            }
        });
        window
    }

    fn connect(self: &Rc<Self>) {
        for (design, button) in &self.designs {
            let (w, design) = (self.clone(), *design);
            button.connect_toggled(move |b| {
                if b.is_active() {
                    w.change(|s| s.design = design);
                }
            });
        }
        let sliders: [(&gtk::Scale, Setter); 3] = [
            (&self.bounce, |s, v| s.bounce = v),
            (&self.rope_length, |s, v| s.rope_length = v),
            (&self.rope_stiffness, |s, v| s.rope_stiffness = v),
        ];
        for (scale, set) in sliders {
            let w = self.clone();
            scale.connect_value_changed(move |x| w.change(|s| set(s, x.value() as f32)));
        }
        let w = self.clone();
        self.roped.connect_active_notify(move |row| {
            w.change(|s| s.roped = row.is_active());
            w.show_rope_rows();
        });
        let w = self.clone();
        self.buzzers.connect_active_notify(move |row| w.change(|s| s.buzzers = row.is_active()));
        let w = self.clone();
        self.rope_colour.connect_rgba_notify(move |b| w.change(|s| s.rope_colour = hex(b.rgba())));
        let w = self.clone();
        self.autostart.connect_active_notify(move |row| {
            if !w.filling.get() {
                w.report(autostart::set(row.is_active()));
            }
        });
    }

    /// From the settings to the controls.
    fn fill(&self) {
        let s = self.settings.get();
        self.filling.set(true);
        for (design, button) in &self.designs {
            button.set_active(*design == s.design);
        }
        self.bounce.set_value(s.bounce as f64);
        self.roped.set_active(s.roped);
        self.rope_length.set_value(s.rope_length as f64);
        self.rope_stiffness.set_value(s.rope_stiffness as f64);
        self.rope_colour.set_rgba(&rgba(s.rope_colour));
        self.buzzers.set_active(s.buzzers);
        self.autostart.set_active(autostart::is_enabled());
        self.show_rope_rows();
        self.filling.set(false);
    }

    fn show_rope_rows(&self) {
        for row in &self.rope_rows {
            row.set_sensitive(self.roped.is_active());
        }
        // Without a rope there is nothing to shoot with.
        self.buzzers.set_sensitive(self.roped.is_active());
    }

    /// From a control to the settings and on to the ball.
    fn change(&self, change: impl FnOnce(&mut Settings)) {
        if self.filling.get() {
            return;
        }
        let old = self.settings.get();
        let mut new = old;
        change(&mut new);
        if new != old {
            self.settings.set(new);
            self.report(new.save());
            // Fails if no ball is running; it will read the file at its start.
            let _ = control::send(Word::Reload);
        }
    }

    fn replace(&self, settings: Settings) {
        self.change(|s| *s = settings);
        self.fill();
    }

    fn report(&self, result: std::io::Result<()>) {
        let error = result.err().map(|e| e.to_string());
        let old = self.failed.replace(error.clone());
        if let Some(error) = error.filter(|e| Some(e) != old.as_ref()) {
            let text = format!("{}{error}", t("Could not save: "));
            self.toasts.add_toast(adw::Toast::builder().title(text).use_markup(false).build());
        }
    }
}

/// Of the smallest screen, in logical pixels.
fn screen_height() -> i32 {
    let monitors = gdk::Display::default().map(|d| d.monitors());
    let monitors = monitors.iter().flat_map(|m| m.iter::<gdk::Monitor>().flatten());
    monitors.map(|m| m.geometry().height()).filter(|h| *h > 0).min().unwrap_or(768)
}

fn slider(title: &'static str, range: RangeInclusive<f32>) -> (adw::ActionRow, gtk::Scale) {
    let (from, to) = (*range.start() as f64, *range.end() as f64);
    let step = (to - from) / 50.0;
    let scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, from, to, step);
    scale.set_round_digits(3);
    scale.set_width_request(230);
    scale.set_valign(gtk::Align::Center);
    scale.update_property(&[gtk::accessible::Property::Label(t(title))]);
    let row = adw::ActionRow::builder().title(t(title)).build();
    row.add_suffix(&scale);
    (row, scale)
}

fn picture(design: Design) -> gtk::Image {
    let image = gtk::Image::builder().pixel_size(48).margin_top(6).margin_bottom(6).build();
    if let Some(p) = draw::picture(design, 128) {
        let (width, height) = (p.width() as i32, p.height() as i32);
        let bytes = glib::Bytes::from(p.data());
        let format = gdk::MemoryFormat::R8g8b8a8Premultiplied;
        let texture = gdk::MemoryTexture::new(width, height, format, &bytes, width as usize * 4);
        image.set_paintable(Some(&texture));
    }
    image
}

fn rgba(colour: u32) -> gdk::RGBA {
    let [_, r, g, b] = colour.to_be_bytes().map(|c| c as f32 / 255.0);
    gdk::RGBA::new(r, g, b, 1.0)
}

fn hex(colour: gdk::RGBA) -> u32 {
    let byte = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
    u32::from_be_bytes([0, byte(colour.red()), byte(colour.green()), byte(colour.blue())])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_survive_the_colour_button() {
        for colour in [0x000000, 0xffffff, 0xd9b07a, 0x123456] {
            assert_eq!(hex(rgba(colour)), colour);
        }
    }
}
