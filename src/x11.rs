//! For desktops without layer shell: GNOME, which still runs X11 programs, and
//! desktops that are X11 themselves.
//!
//! One transparent window covers the main screen below the panels. Its input
//! shape is the ball, everything else goes through to the windows below.

use crate::game::{Game, Wish};
use ropeball::draw::{self, Area, Painter};
use ropeball::physics::vec2;
use smithay_client_toolkit::reexports::calloop::{
    self, EventLoop, Interest, Mode, PostAction, channel, generic::Generic,
};
use std::env;
use std::error::Error;
use std::io::ErrorKind;
use std::os::fd::AsFd;
use std::time::{Duration, Instant};
use tiny_skia::PixmapMut;
use x11rb::connection::{Connection, RequestConnection};
use x11rb::cursor::Handle as CursorTheme;
use x11rb::protocol::Event;
use x11rb::protocol::randr::{self, ConnectionExt as _};
use x11rb::protocol::shape::{self, ConnectionExt as _};
use x11rb::protocol::xproto::*;
use x11rb::resource_manager;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

type Anything<T> = Result<T, Box<dyn Error>>;

/// X11 does not say when the next picture is due.
const FRAME: Duration = Duration::from_micros(16_667);

const LEFT_BUTTON: u8 = 1;
const RIGHT_BUTTON: u8 = 3;

x11rb::atom_manager! {
    Atoms: AtomsCookie {
        _NET_WM_NAME,
        _NET_WM_WINDOW_TYPE,
        _NET_WM_WINDOW_TYPE_DOCK,
        _NET_WORKAREA,
        UTF8_STRING,
    }
}

pub struct Desktop {
    conn: RustConnection,
    screen: usize,
    /// With an alpha channel.
    visual: Visualid,
    atoms: Atoms,
}

pub fn find() -> Anything<Desktop> {
    let (conn, screen) = RustConnection::connect(None)?;
    let atoms = Atoms::new(&conn)?.reply()?;
    for name in [shape::X11_EXTENSION_NAME, randr::X11_EXTENSION_NAME] {
        conn.extension_information(name)?.ok_or_else(|| format!("X11 without {name}"))?;
    }
    conn.randr_query_version(1, 5)?.reply()?;
    let root = &conn.setup().roots[screen];
    let depth = root.allowed_depths.iter().find(|d| d.depth == 32);
    let visual = depth
        .and_then(|d| d.visuals.iter().find(|v| v.class == VisualClass::TRUE_COLOR))
        .map(|v| v.visual_id)
        .ok_or("X11 without transparency")?;
    // Under Wayland the desktop itself puts all windows together. On X11 a
    // compositor has to run, or the window would be a big black area.
    if env::var_os("WAYLAND_DISPLAY").is_none() {
        let name = format!("_NET_WM_CM_S{screen}");
        let atom = conn.intern_atom(false, name.as_bytes())?.reply()?.atom;
        if conn.get_selection_owner(atom)?.reply()?.owner == x11rb::NONE {
            return Err("no compositor is running".into());
        }
    }
    Ok(Desktop { conn, screen, visual, atoms })
}

pub fn run(desktop: Desktop) -> Anything<()> {
    let (game, from_outside) = Game::start();
    let mut app = App::new(desktop, game)?;

    let mut events: EventLoop<App> = EventLoop::try_new()?;
    let handle = events.handle();
    // Only wakes the loop below, which reads the events itself.
    let stream = app.conn.stream().as_fd().try_clone_to_owned()?;
    let source = Generic::new(stream, Interest::READ, Mode::Level);
    let wake = |_, _: &mut _, _: &mut App| Ok(PostAction::Continue);
    handle.insert_source(source, wake).map_err(|e| e.error)?;
    let on_wish = |event, _: &mut (), app: &mut App| {
        if let channel::Event::Msg(wish) = event {
            app.fulfil(wish);
        }
    };
    handle.insert_source(from_outside, on_wish).map_err(|e| e.error)?;

    while !app.exit {
        let now = Instant::now();
        if app.next_frame.is_some_and(|next| next <= now) {
            app.draw(now)?;
        }
        app.conn.flush()?;
        // Replies may have brought events along, so look before every sleep.
        let mut heard = false;
        while let Some(event) = app.conn.poll_for_event()? {
            app.handle(event)?;
            heard = true;
        }
        if heard {
            continue;
        }
        let pause = app.next_frame.map(|next| next.saturating_duration_since(Instant::now()));
        match events.dispatch(pause, &mut app) {
            Err(calloop::Error::IoError(e)) if e.kind() == ErrorKind::Interrupted => {}
            other => other?,
        }
    }
    Ok(())
}

struct App {
    conn: RustConnection,
    root: Window,
    window: Window,
    context: Gcontext,
    atoms: Atoms,
    open_hand: Cursor,
    closed_hand: Cursor,
    game: Game,
    painter: Painter,
    /// Pixels of the window per logical pixel.
    scale: f32,
    /// Of the window, in pixels.
    place: Area,
    canvas: Vec<u8>,
    /// What was painted last.
    shown: Vec<Area>,
    /// None while the ball is at rest.
    next_frame: Option<Instant>,
    exit: bool,
}

impl App {
    fn new(desktop: Desktop, game: Game) -> Anything<App> {
        let Desktop { conn, screen, visual, atoms } = desktop;
        let root = conn.setup().roots[screen].root;
        let resources = resource_manager::new_from_default(&conn)?;
        let dpi = resources.get_value::<f32>("Xft.dpi", "")?.unwrap_or(96.0);
        let scale = if dpi.is_finite() { (dpi / 96.0).clamp(1.0, 4.0) } else { 1.0 };

        let hands = CursorTheme::new(&conn, screen, &resources)?.reply()?;
        let open_hand = hands.load_cursor(&conn, "grab")?;
        let closed_hand = hands.load_cursor(&conn, "grabbing")?;

        let colormap = conn.generate_id()?;
        conn.create_colormap(ColormapAlloc::NONE, colormap, root, visual)?;
        let window = conn.generate_id()?;
        let mouse = EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE;
        let look = CreateWindowAux::new()
            .background_pixel(0)
            .border_pixel(0)
            .colormap(colormap)
            .cursor(open_hand)
            .event_mask(mouse | EventMask::BUTTON1_MOTION | EventMask::EXPOSURE)
            // Never gets the keyboard, a frame or a place in the task bar.
            .override_redirect(1);
        let class = WindowClass::INPUT_OUTPUT;
        conn.create_window(32, window, root, 0, 0, 1, 1, 0, class, visual, &look)?;
        let (replace, string) = (PropMode::REPLACE, atoms.UTF8_STRING);
        conn.change_property8(replace, window, atoms._NET_WM_NAME, string, b"MenuRopeBall")?;
        let class = b"menuropeball\0MenuRopeBall\0";
        conn.change_property8(replace, window, AtomEnum::WM_CLASS, AtomEnum::STRING, class)?;
        // A panel casts no shadow, and neither should the empty window.
        let (kind, dock) = (atoms._NET_WM_WINDOW_TYPE, [atoms._NET_WM_WINDOW_TYPE_DOCK]);
        conn.change_property32(replace, window, kind, AtomEnum::ATOM, &dock)?;
        let context = conn.generate_id()?;
        conn.create_gc(context, window, &CreateGCAux::new())?;

        // Screens and panels come and go.
        let watch = ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE);
        conn.change_window_attributes(root, &watch)?;
        conn.randr_select_input(root, randr::NotifyMask::SCREEN_CHANGE)?;

        let mut app = App {
            conn,
            root,
            window,
            context,
            atoms,
            open_hand,
            closed_hand,
            game,
            painter: Painter::default(),
            scale,
            place: Area::default(),
            canvas: Vec::new(),
            shown: Vec::new(),
            next_frame: None,
            exit: false,
        };
        app.set_grip()?; // before the window appears, or it would take all clicks
        app.settle()?;
        app.conn.map_window(window)?;
        Ok(app)
    }

    fn fulfil(&mut self, wish: Wish) {
        self.exit |= !self.game.fulfil(wish);
        self.refresh();
    }

    /// The next picture is due now, unless one is due anyway.
    fn refresh(&mut self) {
        self.next_frame.get_or_insert_with(Instant::now);
    }

    /// Covers the main screen without the panels.
    fn settle(&mut self) -> Anything<()> {
        let monitors = self.conn.randr_get_monitors(self.root, true)?.reply()?.monitors;
        let main = monitors.iter().find(|m| m.primary).or(monitors.first());
        let Some(m) = main.filter(|m| m.width > 0 && m.height > 0) else {
            return Ok(()); // no screen at the moment
        };
        let screen =
            Area { x: m.x as i32, y: m.y as i32, width: m.width as i32, height: m.height as i32 };
        let atom = self.atoms._NET_WORKAREA;
        let area = self.conn.get_property(false, self.root, atom, AtomEnum::CARDINAL, 0, 4)?;
        let area: Vec<u32> = area.reply()?.value32().map(Iterator::collect).unwrap_or_default();
        let place = match area[..] {
            [x, y, width, height] => without_panels(screen, [x, y, width, height]),
            _ => screen,
        };
        if place == self.place {
            return Ok(());
        }
        self.place = place;
        self.canvas = vec![0; place.width as usize * place.height as usize * 4];
        self.shown = vec![Area { x: 0, y: 0, ..place }]; // clears all of it
        let shape = ConfigureWindowAux::new()
            .x(place.x)
            .y(place.y)
            .width(place.width as u32)
            .height(place.height as u32)
            .stack_mode(StackMode::ABOVE);
        self.conn.configure_window(self.window, &shape)?;
        let logical = |pixels: i32| ((pixels as f32 / self.scale) as u32).max(1);
        self.game.resize(logical(place.width), logical(place.height));
        self.refresh();
        Ok(())
    }

    fn draw(&mut self, now: Instant) -> Anything<()> {
        let moving = self.game.advance();
        self.next_frame = moving.then(|| {
            // Keep the beat, but do not catch up on what was missed.
            let next = self.next_frame.unwrap_or(now) + FRAME;
            if next > now { next } else { now + FRAME }
        });
        let (width, height) = (self.place.width, self.place.height);
        if width == 0 || height == 0 {
            return Ok(());
        }
        let toy = self.game.toy.as_ref();
        let course = &self.game.course;
        let areas = draw::areas(toy, course, self.scale, width, height);
        for old in &self.shown {
            draw::clear(&mut self.canvas, width * 4, *old);
        }
        let mut pixmap = PixmapMut::from_bytes(&mut self.canvas, width as u32, height as u32)
            .ok_or("screen has no size")?;
        self.painter.scene(&mut pixmap, toy, course, self.scale);
        let old = std::mem::replace(&mut self.shown, areas);
        // The ball in one go with the place it came from, or it would flicker.
        let first = |areas: &[Area]| areas.first().copied().unwrap_or_default();
        self.send(first(&old).with(first(&self.shown)))?;
        for area in old.iter().skip(1).chain(self.shown.iter().skip(1)) {
            self.send(*area)?;
        }
        self.set_grip()
    }

    /// Sends a part of the canvas, in pieces as big as X11 takes them.
    fn send(&self, area: Area) -> Anything<()> {
        if area.width == 0 || area.height == 0 {
            return Ok(());
        }
        let row = area.width as usize * 4;
        let most = self.conn.maximum_request_bytes().saturating_sub(64).max(row);
        let rows = (most / row).min(area.height as usize);
        let stride = self.place.width as usize * 4;
        let mut data = Vec::with_capacity(rows * row);
        for top in (0..area.height as usize).step_by(rows) {
            data.clear();
            let bottom = (top + rows).min(area.height as usize);
            for y in top..bottom {
                let start = (area.y as usize + y) * stride + area.x as usize * 4;
                data.extend_from_slice(&self.canvas[start..start + row]);
            }
            self.conn.put_image(
                ImageFormat::Z_PIXMAP,
                self.window,
                self.context,
                area.width as u16,
                (bottom - top) as u16,
                area.x as i16,
                (area.y as usize + top) as i16,
                0,
                32,
                &data,
            )?;
        }
        Ok(())
    }

    /// Clicks only on the ball.
    fn set_grip(&self) -> Anything<()> {
        let strips = self.game.toy.as_ref().map(|t| draw::grip(t, self.scale)).unwrap_or_default();
        let strips: Vec<Rectangle> = strips
            .into_iter()
            .map(|[x, y, width, height]| Rectangle {
                x: x as i16,
                y: y as i16,
                width: width as u16,
                height: height as u16,
            })
            .collect();
        let (set, input, order) = (shape::SO::SET, shape::SK::INPUT, ClipOrdering::UNSORTED);
        self.conn.shape_rectangles(set, input, order, self.window, 0, 0, &strips)?;
        Ok(())
    }

    fn set_cursor(&self, cursor: Cursor) -> Anything<()> {
        let look = ChangeWindowAttributesAux::new().cursor(cursor);
        self.conn.change_window_attributes(self.window, &look)?;
        Ok(())
    }

    fn handle(&mut self, event: Event) -> Anything<()> {
        let now = self.game.now();
        let scale = self.scale;
        let mouse = |x: i16, y: i16| vec2(x as f32 / scale, y as f32 / scale);
        match event {
            Event::ButtonPress(e) => {
                let Some(toy) = &mut self.game.toy else { return Ok(()) };
                match e.detail {
                    LEFT_BUTTON if toy.grab(mouse(e.event_x, e.event_y), now) => {
                        self.set_cursor(self.closed_hand)?;
                    }
                    RIGHT_BUTTON => toy.cut(),
                    _ => return Ok(()),
                }
                self.refresh();
            }
            Event::MotionNotify(e) => {
                if let Some(toy) = self.game.toy.as_mut().filter(|t| t.is_held()) {
                    toy.drag_to(mouse(e.event_x, e.event_y), now);
                    self.refresh();
                }
            }
            Event::ButtonRelease(e) if e.detail == LEFT_BUTTON => {
                self.game.let_go();
                self.set_cursor(self.open_hand)?;
                self.refresh();
            }
            Event::Expose(e) => {
                let (x, y) = (e.x as i32, e.y as i32);
                let right = (x + e.width as i32).min(self.place.width);
                let bottom = (y + e.height as i32).min(self.place.height);
                let (width, height) = ((right - x).max(0), (bottom - y).max(0));
                self.send(Area { x, y, width, height })?;
            }
            Event::RandrScreenChangeNotify(_) => self.settle()?,
            Event::PropertyNotify(e) if e.atom == self.atoms._NET_WORKAREA => self.settle()?,
            Event::Error(e) => eprintln!("MenuRopeBall: X11 reports {:?}", e.error_kind),
            _ => {}
        }
        Ok(())
    }
}

/// The part of the screen that is in the work area. X11 only knows one work
/// area for all screens, so it is ignored if it does not fit.
fn without_panels(screen: Area, work: [u32; 4]) -> Area {
    let [x, y, width, height] = work.map(|v| v.min(i32::MAX as u32 / 2) as i32);
    let left = screen.x.max(x);
    let top = screen.y.max(y);
    let right = (screen.x + screen.width).min(x + width);
    let bottom = (screen.y + screen.height).min(y + height);
    if right - left < screen.width / 2 || bottom - top < screen.height / 2 {
        return screen;
    }
    Area { x: left, y: top, width: right - left, height: bottom - top }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stays_below_the_panels() {
        let screen = Area { x: 0, y: 0, width: 1920, height: 1080 };
        let below = Area { x: 0, y: 32, width: 1920, height: 1048 };
        assert_eq!(without_panels(screen, [0, 32, 1920, 1048]), below);
        // The second of two screens, with the panel on the first.
        let second = Area { x: 1920, y: 0, width: 1280, height: 1024 };
        assert_eq!(without_panels(second, [0, 0, 3200, 1080]), second);
        assert_eq!(without_panels(second, [0, 32, 1920, 1048]), second);
        assert_eq!(without_panels(screen, [0, 0, 0, 0]), screen);
        assert_eq!(without_panels(screen, [u32::MAX; 4]), screen);
    }
}
