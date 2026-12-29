//! A ball on a rope that hangs over the desktop.
//!
//! One transparent layer covers the whole screen. Only the ball takes mouse
//! clicks, everything else goes through to the windows below.

mod tray;

use std::error::Error;
use std::io::ErrorKind;
use std::process::Command;
use std::time::Instant;

use ropeball::control::{self, Word};
use ropeball::draw::{self, Area, Painter};
use ropeball::physics::{Toy, vec2};
use ropeball::{SORRY, autostart, settings::Settings};
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState, FrameCallbackData, Region},
    delegate_dispatch2, delegate_registry,
    dispatch2::Dispatch2,
    output::{OutputHandler, OutputState},
    reexports::calloop::{self, EventLoop, channel},
    reexports::calloop_wayland_source::WaylandSource,
    reexports::client::{
        Connection, Proxy, QueueHandle,
        globals::registry_queue_init,
        protocol::{wl_output, wl_pointer, wl_seat, wl_shm, wl_surface},
    },
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{
        Capability, SeatHandler, SeatState,
        pointer::{
            CursorIcon, PointerEvent, PointerEventKind, PointerHandler, ThemeSpec, ThemedPointer,
        },
    },
    shell::{
        WaylandSurface,
        wlr_layer::{
            Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
            LayerSurfaceConfigure,
        },
    },
    shm::{
        Shm, ShmHandler,
        slot::{Buffer, SlotPool},
    },
};
use tiny_skia::PixmapMut;
use wayland_protocols::wp::{
    fractional_scale::v1::client::{
        wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
        wp_fractional_scale_v1::{self, WpFractionalScaleV1},
    },
    viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter},
};

const LEFT_BUTTON: u32 = 0x110;
const RIGHT_BUTTON: u32 = 0x111;

/// What the panel icon and the settings window ask for.
#[derive(Debug)]
pub enum Wish {
    Show,
    Hide,
    /// With the token that lets the window come to the front.
    OpenSettings(Option<String>),
    Reload,
    Again,
    Quit,
}

fn main() {
    if let Err(error) = run() {
        eprintln!("My Menuropeball: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    // Held until the end, so that there is never a second ball.
    let Some(_only) = control::only_one()? else {
        return Ok(control::send(Word::Again)?); // the running ball takes over
    };
    let conn = Connection::connect_to_env()
        .map_err(|e| format!("no connection to a Wayland desktop ({e})"))?;
    let (globals, queue) = registry_queue_init(&conn)?;
    let qh = queue.handle();

    let compositor = CompositorState::bind(&globals, &qh)?;
    let Ok(layer_shell) = LayerShell::bind(&globals, &qh) else {
        // From the app menu nobody sees what is printed.
        open_settings(None, &[SORRY]);
        return Err("this desktop has no layer shell (GNOME, for example)".into());
    };
    let shm = Shm::bind(&globals, &qh)?;
    let viewporter: WpViewporter = globals.bind(&qh, 1..=1, Scaling)?;
    let fractional: Option<WpFractionalScaleManagerV1> = globals.bind(&qh, 1..=1, Scaling).ok();

    let (wishes, from_outside) = channel::channel();
    let heard = wishes.clone();
    let listening = control::listen(move |word| {
        let _ = heard.send(match word {
            Word::Reload => Wish::Reload,
            Word::Again => Wish::Again,
            Word::Quit => Wish::Quit,
        });
    });
    if let Err(error) = listening {
        eprintln!("My Menuropeball: settings will only work after a restart ({error})");
    }
    let settings = Settings::load();
    let tray = tray::start(settings.design, wishes);

    let mut events: EventLoop<App> = EventLoop::try_new()?;
    let handle = events.handle();
    WaylandSource::new(conn, queue).insert(handle.clone()).map_err(|e| e.error)?;
    let on_wish = {
        let qh = qh.clone();
        move |event, _: &mut (), app: &mut App| {
            if let channel::Event::Msg(wish) = event {
                app.fulfil(wish, &qh);
            }
        }
    };
    handle.insert_source(from_outside, on_wish).map_err(|e| e.error)?;

    let mut app = App {
        layer_shell,
        viewporter,
        fractional,
        place: None,
        lost: 0,
        settings,
        tray,
        painter: Painter::default(),
        registry: RegistryState::new(&globals),
        seats: SeatState::new(&globals, &qh),
        outputs: OutputState::new(&globals, &qh),
        compositor,
        shm,
        pointer: None,
        size: (0, 0),
        scale: 1.0,
        screen: None,
        toy: None,
        started: Instant::now(),
        last_frame: None,
        frame_pending: false,
        error: None,
        exit: false,
    };
    app.find_place(&qh)?;
    while !app.exit {
        match events.dispatch(None, &mut app) {
            Err(calloop::Error::IoError(e)) if e.kind() == ErrorKind::Interrupted => {}
            other => other?,
        }
    }
    control::stop_listening();
    app.error.map_or(Ok(()), Err)
}

fn open_settings(token: Option<String>, arguments: &[&str]) {
    let started = autostart::sibling("my-menuropeball-settings").and_then(|program| {
        let mut command = Command::new(program);
        command.args(arguments);
        if let Some(token) = token {
            command.env("XDG_ACTIVATION_TOKEN", token);
        }
        command.spawn()
    });
    match started {
        // Someone has to take note of its end, or a zombie stays behind.
        Ok(mut child) => drop(std::thread::spawn(move || child.wait())),
        Err(error) => eprintln!("My Menuropeball: no settings window ({error})"),
    }
}

/// The buffers for one screen size. New ones start out fully transparent.
struct Screen {
    pool: SlotPool,
    width: i32,
    height: i32,
    /// Each with the area that was painted into it last.
    buffers: Vec<(Buffer, Option<Area>)>,
    /// What the desktop is showing right now.
    shown: Option<Area>,
}

impl Screen {
    fn new(shm: &Shm, width: i32, height: i32) -> Result<Screen, Box<dyn Error>> {
        let pool = SlotPool::new(width as usize * height as usize * 8, shm)?;
        Ok(Screen { pool, width, height, buffers: Vec::new(), shown: None })
    }

    /// A buffer the desktop is not reading at the moment, if there is one.
    fn free_buffer(&mut self) -> Result<Option<usize>, Box<dyn Error>> {
        for (i, (buffer, _)) in self.buffers.iter().enumerate() {
            if buffer.canvas(&mut self.pool).is_some() {
                return Ok(Some(i));
            }
        }
        if self.buffers.len() == 3 {
            return Ok(None);
        }
        let (buffer, canvas) = self.pool.create_buffer(
            self.width,
            self.height,
            self.width * 4,
            wl_shm::Format::Argb8888,
        )?;
        canvas.fill(0);
        self.buffers.push((buffer, None));
        Ok(Some(self.buffers.len() - 1))
    }
}

/// The layer over a screen. Goes away together with the screen.
struct Place {
    layer: LayerSurface,
    viewport: WpViewport,
    fractional_scale: Option<WpFractionalScaleV1>,
    since: Instant,
}

impl Drop for Place {
    fn drop(&mut self) {
        // These two have to go before their surface.
        self.viewport.destroy();
        if let Some(scale) = &self.fractional_scale {
            scale.destroy();
        }
    }
}

struct App {
    layer_shell: LayerShell,
    viewporter: WpViewporter,
    fractional: Option<WpFractionalScaleManagerV1>,
    /// None while there is no screen.
    place: Option<Place>,
    /// How often in a row a new place was taken away at once.
    lost: u32,
    settings: Settings,
    tray: Option<tray::Handle>,
    painter: Painter,
    registry: RegistryState,
    seats: SeatState,
    outputs: OutputState,
    compositor: CompositorState,
    shm: Shm,
    pointer: Option<ThemedPointer>,
    /// Logical pixels.
    size: (u32, u32),
    scale: f32,
    screen: Option<Screen>,
    /// None while the ball is hidden.
    toy: Option<Toy>,
    started: Instant,
    /// None while the ball is at rest.
    last_frame: Option<Instant>,
    frame_pending: bool,
    error: Option<Box<dyn Error>>,
    exit: bool,
}

impl App {
    /// Asks for a layer on the screen the desktop thinks best.
    fn find_place(&mut self, qh: &QueueHandle<Self>) -> Result<(), Box<dyn Error>> {
        let surface = self.compositor.create_surface(qh);
        let viewport = self.viewporter.get_viewport(&surface, qh, Scaling);
        let fractional = self.fractional.as_ref();
        let fractional_scale = fractional.map(|m| m.get_fractional_scale(&surface, qh, Scaling));

        // Until the first picture the ball is nowhere, so take no clicks at all.
        surface.set_input_region(Some(Region::new(&self.compositor)?.wl_region()));
        let name = Some("my-menuropeball");
        let layer = self.layer_shell.create_layer_surface(qh, surface, Layer::Top, name, None);
        layer.set_anchor(Anchor::all());
        layer.set_exclusive_zone(0); // leave the panels their place
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        layer.commit();
        self.place = Some(Place { layer, viewport, fractional_scale, since: Instant::now() });
        Ok(())
    }

    /// The screen is gone: move to another one, or wait until there is one.
    fn lose_place(&mut self, qh: &QueueHandle<Self>) {
        let Some(place) = self.place.take() else { return };
        self.lost = if place.since.elapsed().as_secs() < 2 { self.lost + 1 } else { 0 };
        self.screen = None;
        self.frame_pending = false;
        self.last_frame = None;
        if let Some(toy) = &mut self.toy {
            toy.let_go(self.started.elapsed().as_secs_f64());
        }
        // Do not ask forever if the desktop does not want the ball.
        if self.lost < 5 && self.outputs.outputs().next().is_some() {
            self.or_give_up(|app| app.find_place(qh));
        }
    }

    fn or_give_up(&mut self, what: impl FnOnce(&mut Self) -> Result<(), Box<dyn Error>>) {
        if let Err(error) = what(self) {
            self.error = Some(error);
            self.exit = true;
        }
    }

    fn is_ours(&self, surface: &wl_surface::WlSurface) -> bool {
        self.place.as_ref().is_some_and(|p| p.layer.wl_surface() == surface)
    }

    fn fulfil(&mut self, wish: Wish, qh: &QueueHandle<Self>) {
        match wish {
            Wish::Show if self.toy.is_some() => {}
            Wish::Show => self.show(),
            Wish::Hide => self.toy = None,
            Wish::Reload => {
                self.settings = Settings::load();
                self.apply();
            }
            Wish::OpenSettings(token) => open_settings(token, &[]),
            Wish::Again if self.toy.is_none() => self.show(),
            Wish::Again => open_settings(None, &[]),
            Wish::Quit => self.exit = true,
        }
        self.refresh(qh);
        self.tell_tray();
    }

    fn tell_tray(&self) {
        if let Some(tray) = &self.tray {
            let visible = self.toy.is_some();
            tray.update(|t| t.visible = visible);
        }
    }

    fn show(&mut self) {
        let (width, height) = self.size;
        if width > 0 && height > 0 {
            self.toy = Some(Toy::new(width as f32, height as f32, self.settings));
            self.last_frame = None;
        }
    }

    fn apply(&mut self) {
        if let Some(toy) = &mut self.toy {
            toy.apply(self.settings);
        }
    }

    /// Draws now, unless the desktop will ask for the next picture anyway.
    fn refresh(&mut self, qh: &QueueHandle<Self>) {
        if self.frame_pending {
            return;
        }
        self.or_give_up(|app| app.draw(qh));
    }

    fn draw(&mut self, qh: &QueueHandle<Self>) -> Result<(), Box<dyn Error>> {
        if self.place.is_none() || self.size.0 == 0 || self.size.1 == 0 {
            return Ok(());
        }
        let now = Instant::now();
        if let (Some(toy), Some(last)) = (&mut self.toy, self.last_frame) {
            toy.advance((now - last).as_secs_f32());
            if toy.is_gone() {
                self.toy = None;
                self.tell_tray();
            }
        }

        let Some(place) = &self.place else { return Ok(()) };
        let width = (self.size.0 as f32 * self.scale).round() as i32;
        let height = (self.size.1 as f32 * self.scale).round() as i32;
        let screen = match &mut self.screen {
            Some(s) if (s.width, s.height) == (width, height) => s,
            other => other.insert(Screen::new(&self.shm, width, height)?),
        };

        let surface = place.layer.wl_surface();
        let free = screen.free_buffer()?;
        if let Some(i) = free {
            let area = self.toy.as_ref().map(|t| draw::area(t, self.scale, width, height));
            let area = area.unwrap_or_default(); // hidden: nothing to see
            let (buffer, painted) = &mut screen.buffers[i];
            let canvas = buffer.canvas(&mut screen.pool).ok_or("buffer is in use")?;
            if let Some(old) = painted.replace(area) {
                draw::clear(canvas, width * 4, old);
            }
            let mut pixmap = PixmapMut::from_bytes(canvas, width as u32, height as u32)
                .ok_or("screen has no size")?;
            if let Some(toy) = &self.toy {
                self.painter.paint(&mut pixmap, toy, self.scale);
            }

            match screen.shown.replace(area) {
                Some(old) => {
                    for a in [old, area] {
                        surface.damage_buffer(a.x, a.y, a.width, a.height);
                    }
                }
                None => surface.damage_buffer(0, 0, width, height),
            }
            buffer.attach_to(surface)?;
            place.viewport.set_destination(self.size.0 as i32, self.size.1 as i32);

            // Clicks only on the ball: a stack of strips in the shape of a disc.
            let region = Region::new(&self.compositor)?;
            if let Some(toy) = self.toy.as_ref().filter(|t| !t.is_leaving()) {
                let (ball, radius) = (toy.ball(), toy.radius());
                let mut y = -radius;
                while y < radius {
                    let half = (radius * radius - (y + 2.0).powi(2)).max(0.0).sqrt();
                    region.add(
                        (ball.x - half).round() as i32,
                        (ball.y + y).round() as i32,
                        (half * 2.0).round() as i32,
                        4,
                    );
                    y += 4.0;
                }
            }
            surface.set_input_region(Some(region.wl_region()));
        }

        // At rest nothing is drawn any more, until someone grabs the ball.
        let moving = self.toy.as_ref().is_some_and(|t| !t.is_asleep()) || free.is_none();
        self.last_frame = moving.then_some(now);
        self.frame_pending = moving;
        if moving {
            surface.frame(qh, FrameCallbackData(surface.clone()));
        }
        place.layer.commit();
        Ok(())
    }

    fn set_scale(&mut self, scale: f32, qh: &QueueHandle<Self>) {
        if scale > 0.0 && scale != self.scale {
            self.scale = scale;
            self.refresh(qh);
        }
    }

    fn set_cursor(&self, conn: &Connection, icon: CursorIcon) {
        if let Some(pointer) = &self.pointer {
            // Without a cursor theme the arrow simply stays.
            let _ = pointer.set_cursor(conn, icon);
        }
    }
}

impl PointerHandler for App {
    fn pointer_frame(
        &mut self,
        conn: &Connection,
        qh: &QueueHandle<Self>,
        _: &wl_pointer::WlPointer,
        events: &[PointerEvent],
    ) {
        for event in events {
            if !self.is_ours(&event.surface) {
                continue;
            }
            let now = self.started.elapsed().as_secs_f64();
            let mouse = vec2(event.position.0 as f32, event.position.1 as f32);
            let Some(toy) = &mut self.toy else { return };
            match event.kind {
                PointerEventKind::Enter { .. } => self.set_cursor(conn, CursorIcon::Grab),
                PointerEventKind::Motion { .. } if toy.is_held() => {
                    toy.drag_to(mouse, now);
                    self.refresh(qh);
                }
                PointerEventKind::Press { button: LEFT_BUTTON, .. } => {
                    if toy.grab(mouse, now) {
                        self.set_cursor(conn, CursorIcon::Grabbing);
                        self.refresh(qh);
                    }
                }
                PointerEventKind::Release { button: LEFT_BUTTON, .. } if toy.is_held() => {
                    toy.let_go(now);
                    self.set_cursor(conn, CursorIcon::Grab);
                    self.refresh(qh);
                }
                PointerEventKind::Leave { .. } if toy.is_held() => {
                    toy.let_go(now);
                    self.refresh(qh);
                }
                PointerEventKind::Press { button: RIGHT_BUTTON, .. } => {
                    toy.cut();
                    self.refresh(qh);
                }
                _ => {}
            }
        }
    }
}

impl LayerShellHandler for App {
    fn closed(&mut self, _: &Connection, qh: &QueueHandle<Self>, layer: &LayerSurface) {
        if self.is_ours(layer.wl_surface()) {
            self.lose_place(qh);
        }
    }

    fn configure(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        layer: &LayerSurface,
        configure: LayerSurfaceConfigure,
        _: u32,
    ) {
        let (width, height) = configure.new_size;
        if width == 0 || height == 0 || !self.is_ours(layer.wl_surface()) {
            return;
        }
        let first = self.size == (0, 0);
        self.size = (width, height);
        match &mut self.toy {
            Some(toy) => toy.resize(width as f32, height as f32),
            None if first => self.show(),
            None => {}
        }
        self.refresh(qh);
    }
}

impl CompositorHandler for App {
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        surface: &wl_surface::WlSurface,
        factor: i32,
    ) {
        if self.fractional.is_none() && self.is_ours(surface) {
            self.set_scale(factor as f32, qh);
        }
    }

    fn transform_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: wl_output::Transform,
    ) {
    }

    fn frame(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        surface: &wl_surface::WlSurface,
        _: u32,
    ) {
        if self.is_ours(surface) {
            self.frame_pending = false;
            self.refresh(qh);
        }
    }

    fn surface_enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }

    fn surface_leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
}

/// For the protocols behind screen scales like 175 %.
struct Scaling;

macro_rules! no_events {
    ($($proxy:ty),+) => {$(
        impl Dispatch2<$proxy, App> for Scaling {
            fn event(
                &self,
                _: &mut App,
                _: &$proxy,
                _: <$proxy as Proxy>::Event,
                _: &Connection,
                _: &QueueHandle<App>,
            ) {
            }
        }
    )+};
}
no_events!(WpViewporter, WpViewport, WpFractionalScaleManagerV1);

impl Dispatch2<WpFractionalScaleV1, App> for Scaling {
    fn event(
        &self,
        app: &mut App,
        _: &WpFractionalScaleV1,
        event: wp_fractional_scale_v1::Event,
        _: &Connection,
        qh: &QueueHandle<App>,
    ) {
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event {
            app.set_scale(scale as f32 / 120.0, qh);
        }
    }
}

impl SeatHandler for App {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seats
    }

    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}

    fn new_capability(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Pointer && self.pointer.is_none() {
            let cursor = self.compositor.create_surface(qh);
            let theme = ThemeSpec::default();
            match self.seats.get_pointer_with_theme::<App, ()>(
                qh,
                &seat,
                self.shm.wl_shm(),
                cursor,
                theme,
            ) {
                Ok(pointer) => self.pointer = Some(pointer),
                Err(error) => eprintln!("My Menuropeball: no mouse ({error})"),
            }
        }
    }

    fn remove_capability(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        _: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Pointer {
            self.pointer = None;
            if let Some(toy) = &mut self.toy {
                toy.let_go(self.started.elapsed().as_secs_f64());
                self.refresh(qh);
            }
        }
    }

    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl OutputHandler for App {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }
    fn new_output(&mut self, _: &Connection, qh: &QueueHandle<Self>, _: wl_output::WlOutput) {
        if self.place.is_none() {
            self.lost = 0;
            self.or_give_up(|app| app.find_place(qh));
        }
    }
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl ShmHandler for App {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl ProvidesRegistryState for App {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState, SeatState];
}

delegate_registry!(App);
delegate_dispatch2!(App);
