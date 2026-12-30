//! Paints the toy. Wayland wants the bytes as BGRA and tiny-skia writes RGBA,
//! so every colour is made with red and blue swapped, see `rgb`.

use crate::course::{AROUND, BUTTON, Buzzer, Course, DEPTH, Label, Piece};
use crate::letters;
use crate::physics::{Toy, Vec2, vec2};
use crate::settings::Design;
use crate::words::t;
use std::f32::consts::{PI, TAU};
use tiny_skia::{
    Color, FillRule, FilterQuality, GradientStop, LineCap, LineJoin, Mask, Paint, Path,
    PathBuilder, Pixmap, PixmapMut, PixmapPaint, Point, RadialGradient, Shader, SpreadMode, Stroke,
    Transform,
};

/// Everything around the ball, as parts of its radius.
const SHADOW: f32 = 1.3;
const SHADOW_DROP: f32 = 0.18;
const DONUT_HOLE: f32 = 0.3;
const TYRE_HOLE: f32 = 0.5;

fn rgb(hex: u32, alpha: u8) -> Color {
    let [_, r, g, b] = hex.to_be_bytes();
    Color::from_rgba8(b, g, r, alpha)
}

/// An area of the buffer in its own pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Area {
    /// The smallest area with both in it.
    pub fn with(self, other: Area) -> Area {
        if self.width == 0 || self.height == 0 {
            return other;
        }
        if other.width == 0 || other.height == 0 {
            return self;
        }
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        let right = (self.x + self.width).max(other.x + other.width);
        let bottom = (self.y + self.height).max(other.y + other.height);
        Area { x, y, width: right - x, height: bottom - y }
    }
}

/// Everything `paint` may touch, cut to the buffer.
pub fn area(toy: &Toy, scale: f32, width: i32, height: i32) -> Area {
    let r = toy.radius();
    let around = |p: Vec2, r: f32| (p.x - r, p.y - r, p.x + r, p.y + r);
    let (x0, y0, x1, y1) =
        [around(toy.ball(), r + 1.0), around(toy.ring(), 9.0), around(shadow(toy), r * SHADOW)]
            .into_iter()
            .chain(toy.rope().map(|p| around(p, 5.0)))
            .reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)))
            .unwrap();
    cut([x0, y0, x1, y1], scale, width, height)
}

/// Left, top, right and bottom in logical pixels as an area of the buffer.
fn cut([x0, y0, x1, y1]: [f32; 4], scale: f32, width: i32, height: i32) -> Area {
    let left = ((x0 * scale).floor() as i32 - 1).clamp(0, width);
    let top = ((y0 * scale).floor() as i32 - 1).clamp(0, height);
    let right = ((x1 * scale).ceil() as i32 + 1).clamp(left, width);
    let bottom = ((y1 * scale).ceil() as i32 + 1).clamp(top, height);
    Area { x: left, y: top, width: right - left, height: bottom - top }
}

/// All areas that `Painter::scene` may touch. Many small ones, as the space
/// between ball, buzzers and confetti would be a lot to clear and send.
pub fn areas(toy: Option<&Toy>, course: &Course, scale: f32, width: i32, height: i32) -> Vec<Area> {
    let around = |p: Vec2, r: f32| cut([p.x - r, p.y - r, p.x + r, p.y + r], scale, width, height);
    let mut all = Vec::new();
    if let Some(toy) = toy {
        all.push(area(toy, scale, width, height));
        all.extend(course.buzzers().map(|b| around(b.pos, AROUND)));
    }
    all.extend(course.confetti().iter().map(|p| around(p.pos, p.size.length() / 2.0 + 1.0)));
    if let Some(label) = course.label() {
        let (lines, corner) = label_lines(&label, width as f32 / scale);
        let (mut low, mut high) = (corner, corner);
        for p in lines.iter().flatten() {
            low = vec2(low.x.min(p.x), low.y.min(p.y));
            high = vec2(high.x.max(p.x), high.y.max(p.y));
        }
        let edge = LABEL_EDGE / 2.0 + 1.0;
        let sides = [low.x - edge, low.y - edge, high.x + edge, high.y + edge];
        all.push(cut(sides, scale, width, height));
    }
    all.retain(|a| a.width > 0 && a.height > 0);
    all
}

const LABEL_SIZE: f32 = 3.4;
const LABEL_WIDTH: f32 = 5.5;
const LABEL_EDGE: f32 = 11.0;

/// The lines of the label and its upper left corner. It stays on the screen.
fn label_lines(label: &Label, width: f32) -> (Vec<Vec<Vec2>>, Vec2) {
    let (mut lines, wide) = letters::write(&format!("{} {}", label.streak, t("in a row")));
    let wide = wide * LABEL_SIZE;
    let x = (label.pos.x - wide / 2.0).min(width - wide - 20.0).max(20.0);
    // Above the buzzer, or below it if there is no room.
    let above = label.pos.y - AROUND - 45.0;
    let y = if above > 20.0 { above } else { label.pos.y + AROUND + 25.0 };
    for p in lines.iter_mut().flatten() {
        *p = *p * LABEL_SIZE + vec2(x, y);
    }
    (lines, vec2(x, y))
}

fn shadow(toy: &Toy) -> Vec2 {
    toy.ball() + vec2(0.0, toy.radius() * SHADOW_DROP)
}

/// Where the mouse can take hold of the ball or cut its rope: strips in the
/// shape of discs, each as x, y, width and height.
pub fn grip(toy: &Toy, scale: f32) -> Vec<[i32; 4]> {
    /// The hand moves a little between letting go and cutting.
    const UNSTEADY: f32 = 50.0;
    if toy.is_leaving() {
        return Vec::new();
    }
    let mut strips: Vec<_> = disc(toy.ball() * scale, toy.radius() * scale).collect();
    if let Some(mouse) = toy.cut_from() {
        strips.extend(disc(mouse * scale, (toy.radius() + UNSTEADY) * scale));
    }
    strips
}

fn disc(centre: Vec2, radius: f32) -> impl Iterator<Item = [i32; 4]> {
    const STRIP: f32 = 4.0;
    let strips = (radius * 2.0 / STRIP).ceil() as usize;
    (0..strips).map(move |i| {
        let y = -radius + i as f32 * STRIP;
        let half = (radius * radius - (y + STRIP / 2.0).powi(2)).max(0.0).sqrt();
        let (left, top) = ((centre.x - half).round(), (centre.y + y).round());
        [left as i32, top as i32, (half * 2.0).round() as i32, STRIP as i32]
    })
}

pub fn clear(canvas: &mut [u8], stride: i32, area: Area) {
    for y in area.y..area.y + area.height {
        let start = (y * stride + area.x * 4) as usize;
        canvas[start..start + area.width as usize * 4].fill(0);
    }
}

/// Keeps the pattern of the ball, so that it is only drawn once and then turned.
#[derive(Default)]
pub struct Painter {
    pattern: Option<(Design, f32, Pixmap)>,
}

impl Painter {
    /// The ball, if there is one, and the game around it.
    pub fn scene(
        &mut self,
        pixmap: &mut PixmapMut,
        toy: Option<&Toy>,
        course: &Course,
        scale: f32,
    ) {
        let ts = Transform::from_scale(scale, scale);
        if let Some(toy) = toy {
            for buzzer in course.buzzers() {
                paint_buzzer(pixmap, ts, buzzer);
            }
            self.paint(pixmap, toy, scale);
        }
        for piece in course.confetti() {
            paint_piece(pixmap, ts, piece);
        }
        if let Some(label) = course.label() {
            paint_label(pixmap, ts, &label, pixmap.width() as f32 / scale);
        }
    }

    pub fn paint(&mut self, pixmap: &mut PixmapMut, toy: &Toy, scale: f32) {
        let ts = Transform::from_scale(scale, scale);
        let r = toy.radius();

        let c = shadow(toy);
        let stops = vec![
            GradientStop::new(0.6, rgb(0x000000, 80)),
            GradientStop::new(1.0, rgb(0x000000, 0)),
        ];
        let mut shape = PathBuilder::new();
        shape.push_circle(c.x, c.y, r * SHADOW);
        if let Some(hole) = hole(toy.settings().design) {
            shape.push_circle(toy.ball().x, toy.ball().y, r * hole);
        }
        fill(pixmap, ts, shape.finish(), gradient(c, r * SHADOW, stops));

        if let Some(path) = rope_path(toy) {
            let colour = toy.settings().rope_colour;
            // A yo-yo hangs on a thin string.
            let width = if toy.settings().design == Design::YoYo { 0.55 } else { 1.0 };
            line(pixmap, ts, &path, 5.0 * width, rgb(darker(colour), 255));
            line(pixmap, ts, &path, 2.6 * width, rgb(colour, 255));
        }

        self.ball(pixmap, toy.settings().design, toy.ball() * scale, r * scale, toy.angle());

        // A yo-yo has its string on the axle, a balloon has a knot.
        let ringed = !matches!(toy.settings().design, Design::YoYo | Design::Balloon);
        if toy.settings().roped && ringed {
            let ring = circle(toy.ring(), 5.0);
            if let Some(ring) = ring {
                line(pixmap, ts, &ring, 4.0, rgb(0x6b4a12, 255));
                line(pixmap, ts, &ring, 2.2, rgb(0xf2c14e, 255));
            }
        }
    }

    /// In pixels of the buffer.
    fn ball(&mut self, pixmap: &mut PixmapMut, design: Design, at: Vec2, radius: f32, angle: f32) {
        if !matches!(&self.pattern, Some((d, r, _)) if *d == design && *r == radius) {
            self.pattern = pattern(design, radius).map(|p| (design, radius, p));
        }
        let Some((_, _, pattern)) = &self.pattern else { return };
        let middle = pattern.width() as f32 / 2.0;
        let turned = Transform::from_translate(at.x, at.y)
            .pre_rotate(angle.to_degrees())
            .pre_translate(-middle, -middle);
        let paint = PixmapPaint { quality: FilterQuality::Bilinear, ..PixmapPaint::default() };
        pixmap.draw_pixmap(0, 0, pattern.as_ref(), &paint, turned, None);

        // Light always comes from the upper left, however the ball is turned.
        let light = at + vec2(-0.35, -0.4) * radius;
        let stops = vec![
            GradientStop::new(0.0, rgb(0xffffff, 120)),
            GradientStop::new(0.35, rgb(0xffffff, 0)),
            GradientStop::new(0.6, rgb(0x3a0a1e, 0)),
            GradientStop::new(1.0, rgb(0x3a0a1e, 140)),
        ];
        let place = Transform::from_translate(at.x, at.y).pre_rotate(angle.to_degrees());
        let shape = outline(design, radius).and_then(|p| p.transform(place));
        fill(pixmap, Transform::identity(), shape, gradient(light, radius * 1.6, stops));
    }
}

/// Like the ones in quiz shows, seen from the side.
fn paint_buzzer(pixmap: &mut PixmapMut, ts: Transform, buzzer: &Buzzer) {
    let size = buzzer.size();
    if size <= 0.01 {
        return;
    }
    // Drawn as if it looked up; 0, 0 is the middle of the button.
    let (front, pos) = (buzzer.front, buzzer.pos);
    let ts = ts.pre_concat(Transform::from_row(
        -front.y * size,
        front.x * size,
        -front.x * size,
        -front.y * size,
        pos.x,
        pos.y,
    ));
    if buzzer.is_lit() {
        let middle = vec2(0.0, -6.0);
        let stops = vec![
            GradientStop::new(0.3, rgb(0xffe27a, 190)),
            GradientStop::new(1.0, rgb(0xffe27a, 0)),
        ];
        fill(pixmap, ts, circle(middle, 44.0), gradient(middle, 44.0, stops));
    }
    let plain = |colour| Shader::SolidColor(rgb(colour, 255));
    // The button, sunk into the housing by up to two thirds.
    let sunk = buzzer.pushed() * 14.0;
    let (dark, light) = if buzzer.is_lit() { (0xe07a00, 0xffd84a) } else { (0xa3141c, 0xf0383f) };
    let dome = |grow: f32| {
        let (half, top, base) = (BUTTON - 3.0 + grow, -20.0 - grow + sunk, 8.0);
        let mut path = PathBuilder::new();
        path.move_to(-half, base);
        path.cubic_to(-half, top - 2.0, -half * 0.6, top, 0.0, top);
        path.cubic_to(half * 0.6, top, half, top - 2.0, half, base);
        path.close();
        path.finish()
    };
    fill(pixmap, ts, dome(1.5), plain(0x3a0a0e));
    fill(pixmap, ts, dome(0.0), plain(dark));
    let shine = vec2(-7.0, -10.0 + sunk);
    let stops =
        vec![GradientStop::new(0.0, rgb(light, 255)), GradientStop::new(1.0, rgb(light, 0))];
    fill(pixmap, ts, dome(0.0), gradient(shine, 26.0, stops));
    let bar = |half: f32, top: f32, bottom: f32| {
        tiny_skia::Rect::from_ltrb(-half, top, half, bottom).map(PathBuilder::from_rect)
    };
    fill(pixmap, ts, bar(38.0, 3.0, DEPTH), plain(0x1f2126));
    fill(pixmap, ts, bar(36.0, 5.0, DEPTH - 2.0), plain(0xc9ccd3));
    fill(pixmap, ts, bar(36.0, 5.0, 9.0), plain(0xf1f2f5));
}

fn paint_piece(pixmap: &mut PixmapMut, ts: Transform, piece: &Piece) {
    let along = direction(piece.angle) * (piece.size.x / 2.0);
    // Never quite edge on, or it would flicker.
    let across = direction(piece.angle + PI / 2.0) * (piece.size.y / 2.0);
    let across = across * piece.tilt.abs().max(0.25);
    let mut path = PathBuilder::new();
    let p = piece.pos;
    for (i, c) in [along + across, along - across, (along + across) * -1.0, across - along]
        .into_iter()
        .enumerate()
    {
        let c = p + c;
        if i == 0 { path.move_to(c.x, c.y) } else { path.line_to(c.x, c.y) }
    }
    path.close();
    let alpha = (piece.alpha() * 255.0) as u8;
    fill(pixmap, ts, path.finish(), Shader::SolidColor(rgb(piece.colour, alpha)));
}

fn paint_label(pixmap: &mut PixmapMut, ts: Transform, label: &Label, width: f32) {
    let mut path = PathBuilder::new();
    for stroke in label_lines(label, width).0 {
        path.move_to(stroke[0].x, stroke[0].y);
        for p in &stroke[1..] {
            path.line_to(p.x, p.y);
        }
    }
    let Some(path) = path.finish() else { return };
    let alpha = label.alpha();
    line(pixmap, ts, &path, LABEL_EDGE, rgb(0x23232b, (alpha * 230.0) as u8));
    line(pixmap, ts, &path, LABEL_WIDTH, rgb(0xffffff, (alpha * 255.0) as u8));
}

/// A picture of a ball in usual RGBA, for buttons and the panel.
pub fn picture(design: Design, size: u32) -> Option<Pixmap> {
    let mut pixmap = Pixmap::new(size, size)?;
    let half = size as f32 / 2.0;
    Painter::default().ball(&mut pixmap.as_mut(), design, vec2(half, half), half - 1.0, 0.0);
    for p in pixmap.data_mut().as_chunks_mut::<4>().0 {
        p.swap(0, 2);
    }
    Some(pixmap)
}

/// The ball at rest without light and shade, in the middle of a small picture.
fn pattern(design: Design, radius: f32) -> Option<Pixmap> {
    let size = (radius * 2.0).ceil() as u32 + 4;
    let middle = size as f32 / 2.0;
    let mut pixmap = Pixmap::new(size, size)?;
    let mut mask = Mask::new(size, size)?;
    let place = Transform::from_translate(middle, middle);
    mask.fill_path(&outline(design, radius)?, FillRule::EvenOdd, true, place);
    let mut art = Art {
        pixmap,
        mask,
        // The drawings are made for a radius of 100.
        ts: Transform::from_translate(middle, middle).pre_scale(radius / 100.0, radius / 100.0),
    };
    match design {
        Design::TableTennis => {
            art.all(0xfaf6ea);
            art.path(0xd5cdb8, 4.0, circle(vec2(0.0, -150.0), 150.0));
            for x in [-42.0, 0.0, 42.0] {
                art.polygon(0x2c4a8a, &star(vec2(x, 32.0 - x.abs() * 0.12), 20.0));
            }
        }
        Design::Football => {
            let (white, black) = (0xf7f7f4, 0x25252b);
            art.all(white);
            let corner = |centre: Vec2, turn: f32, i: usize| {
                centre + direction(turn + i as f32 / 5.0 * TAU) * 34.0
            };
            let middle = vec2(0.0, 0.0);
            let outer = |i: usize| direction(i as f32 / 5.0 * TAU) * 100.0;
            for i in 0..5 {
                let turn = i as f32 / 5.0 * TAU;
                art.path(black, 4.0, straight(corner(middle, 0.0, i), direction(turn) * 66.0));
                art.polygon(black, &[0, 1, 2, 3, 4].map(|k| corner(outer(i), turn + PI, k)));
            }
            art.polygon(black, &[0, 1, 2, 3, 4].map(|k| corner(middle, 0.0, k)));
        }
        Design::Balloon => {
            art.all(0xe5383f);
            art.path(0xa81e2b, 5.0, straight(vec2(-7.0, -85.0), vec2(7.0, -85.0)));
        }
        Design::YoYo => {
            art.all(0xd8342f);
            art.path(0xfff3dc, 7.0, circle(vec2(0.0, 0.0), 82.0));
            art.path(0xffcf3f, 0.0, circle(vec2(0.0, 0.0), 62.0));
            art.polygon(0xd8342f, &star(vec2(0.0, 0.0), 50.0));
            art.path(0xe9ebef, 0.0, circle(vec2(0.0, 0.0), 12.0));
        }
        Design::Tyre => {
            art.all(0x37373d);
            for i in 0..36 {
                let out = direction(i as f32 / 36.0 * TAU);
                art.path(0x18181b, 6.0, straight(out * 90.0, out * 104.0));
            }
            art.path(0x505058, 2.5, circle(vec2(0.0, 0.0), 85.0));
            art.path(0x505058, 2.5, circle(vec2(0.0, 0.0), 60.0));
            for i in [0, 1, 2, 3, 4, 9, 10, 11, 12, 13] {
                // Something like the maker's name.
                let out = direction((i as f32 - 2.0) / 18.0 * TAU);
                art.path(0xd9d9dd, 5.0, straight(out * 68.0, out * 77.0));
            }
        }
        Design::Basketball => {
            art.all(0xe9822f);
            let dark = 0x3b2417;
            art.path(dark, 6.0, straight(vec2(0.0, -110.0), vec2(0.0, 110.0)));
            art.path(dark, 6.0, straight(vec2(-110.0, 0.0), vec2(110.0, 0.0)));
            art.path(dark, 6.0, circle(vec2(-128.0, 0.0), 88.0));
            art.path(dark, 6.0, circle(vec2(128.0, 0.0), 88.0));
        }
        Design::Tennis => {
            art.all(0xcfe53c);
            art.path(0xfbfdf0, 10.0, circle(vec2(-118.0, 0.0), 82.0));
            art.path(0xfbfdf0, 10.0, circle(vec2(118.0, 0.0), 82.0));
        }
        Design::Donut => {
            art.all(0xd99a52);
            let mut glaze = PathBuilder::new();
            for i in 0..=72 {
                let a = i as f32 / 72.0 * TAU;
                let r = 84.0 + 5.0 * (a * 7.0).sin() + 3.0 * (a * 4.0 + 1.0).sin();
                let (x, y) = (r * a.cos(), r * a.sin());
                if i == 0 { glaze.move_to(x, y) } else { glaze.line_to(x, y) }
            }
            glaze.close();
            art.path(0xf48fb7, 0.0, glaze.finish());
            art.path(0xd99a52, 6.0, circle(vec2(0.0, 0.0), DONUT_HOLE * 100.0 + 2.0));
            for i in 0..22 {
                // The golden angle spreads the sprinkles without a visible order.
                let a = i as f32 * 2.399_963;
                let r = 44.0 + 32.0 * ((i * 7 % 11) as f32 / 10.0);
                let at = vec2(r * a.cos(), r * a.sin());
                let to = vec2((a * 3.0).cos(), (a * 3.0).sin()) * 5.0;
                let colour = [0xffffff, 0x5bc8f2, 0xffe066, 0x8a5bd6][i % 4];
                art.path(colour, 5.0, straight(at - to, at + to));
            }
        }
        Design::Eight => {
            art.all(0x3d3d4b);
            art.path(0xfaf7ee, 0.0, circle(vec2(0.0, 0.0), 46.0));
            art.path(0x23232b, 8.0, circle(vec2(0.0, -12.5), 11.0));
            art.path(0x23232b, 8.0, circle(vec2(0.0, 12.5), 14.0));
        }
    }
    pixmap = art.pixmap;
    Some(pixmap)
}

struct Art {
    pixmap: Pixmap,
    mask: Mask,
    ts: Transform,
}

impl Art {
    fn all(&mut self, colour: u32) {
        self.path(colour, 0.0, circle(vec2(0.0, 0.0), 150.0));
    }

    /// Filled if `width` is 0, else only its line.
    fn path(&mut self, colour: u32, width: f32, path: Option<Path>) {
        let Some(path) = path else { return };
        let paint = paint(Shader::SolidColor(rgb(colour, 255)));
        let mask = Some(&self.mask);
        if width == 0.0 {
            self.pixmap.fill_path(&path, &paint, FillRule::Winding, self.ts, mask);
        } else {
            self.pixmap.stroke_path(&path, &paint, &round(width), self.ts, mask);
        }
    }

    fn polygon(&mut self, colour: u32, points: &[Vec2]) {
        let mut path = PathBuilder::new();
        path.move_to(points[0].x, points[0].y);
        for p in &points[1..] {
            path.line_to(p.x, p.y);
        }
        path.close();
        let path = path.finish();
        self.path(colour, 1.0, path.clone()); // no gaps between neighbours
        self.path(colour, 0.0, path);
    }
}

/// The edge of the toy around 0, 0; with `EvenOdd` donut and tyre get their holes.
fn outline(design: Design, radius: f32) -> Option<Path> {
    let mut path = PathBuilder::new();
    if design == Design::Balloon {
        path.move_to(-0.05, -0.86);
        path.cubic_to(-0.55, -0.80, -0.85, -0.40, -0.85, 0.10);
        path.cubic_to(-0.85, 0.62, -0.45, 1.0, 0.0, 1.0);
        path.cubic_to(0.45, 1.0, 0.85, 0.62, 0.85, 0.10);
        path.cubic_to(0.85, -0.40, 0.55, -0.80, 0.05, -0.86);
        path.line_to(0.13, -1.0);
        path.line_to(-0.13, -1.0);
        path.close();
        return path.finish()?.transform(Transform::from_scale(radius, radius));
    }
    path.push_circle(0.0, 0.0, radius);
    if let Some(hole) = hole(design) {
        path.push_circle(0.0, 0.0, radius * hole);
    }
    path.finish()
}

fn hole(design: Design) -> Option<f32> {
    match design {
        Design::Donut => Some(DONUT_HOLE),
        Design::Tyre => Some(TYRE_HOLE),
        _ => None,
    }
}

/// 0 is up, then clockwise.
fn direction(angle: f32) -> Vec2 {
    vec2(angle.sin(), -angle.cos())
}

fn star(centre: Vec2, radius: f32) -> [Vec2; 10] {
    std::array::from_fn(|i| {
        let r = if i % 2 == 0 { radius } else { radius * 0.42 };
        centre + direction(i as f32 / 10.0 * TAU) * r
    })
}

fn darker(colour: u32) -> u32 {
    let [_, r, g, b] = colour.to_be_bytes().map(|c| (c as f32 * 0.42) as u8);
    u32::from_be_bytes([0, r, g, b])
}

fn paint(shader: Shader<'_>) -> Paint<'_> {
    Paint { shader, anti_alias: true, ..Paint::default() }
}

fn round(width: f32) -> Stroke {
    Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() }
}

fn gradient(centre: Vec2, radius: f32, stops: Vec<GradientStop>) -> Shader<'static> {
    let c = Point::from_xy(centre.x, centre.y);
    RadialGradient::new(c, 0.0, c, radius, stops, SpreadMode::Pad, Transform::identity())
        .unwrap_or(Shader::SolidColor(Color::TRANSPARENT))
}

fn circle(centre: Vec2, radius: f32) -> Option<Path> {
    PathBuilder::from_circle(centre.x, centre.y, radius)
}

fn straight(a: Vec2, b: Vec2) -> Option<Path> {
    let mut path = PathBuilder::new();
    path.move_to(a.x, a.y);
    path.line_to(b.x, b.y);
    path.finish()
}

fn fill(pixmap: &mut PixmapMut, ts: Transform, path: Option<Path>, shader: Shader) {
    if let Some(path) = path {
        pixmap.fill_path(&path, &paint(shader), FillRule::EvenOdd, ts, None);
    }
}

fn line(pixmap: &mut PixmapMut, ts: Transform, path: &Path, width: f32, c: Color) {
    pixmap.stroke_path(path, &paint(Shader::SolidColor(c)), &round(width), ts, None);
}

/// A smooth curve through the middles between the rope's points.
fn rope_path(toy: &Toy) -> Option<Path> {
    let points: Vec<Vec2> = toy.rope().collect();
    let (first, last) = (points.first()?, points.last()?);
    if (*last - *first).length() < 0.5 {
        return None;
    }
    let mut path = PathBuilder::new();
    path.move_to(first.x, first.y);
    for pair in points[1..].windows(2) {
        let middle = (pair[0] + pair[1]) * 0.5;
        path.quad_to(pair[0].x, pair[0].y, middle.x, middle.y);
    }
    path.line_to(last.x, last.y);
    path.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;

    /// Pixels outside `area` would stay behind on the screen as smears.
    #[test]
    fn paints_only_inside_its_area_and_clears_all_of_it() {
        let (w, h) = (1050, 875);
        for (i, design) in Design::ALL.into_iter().enumerate() {
            let scale = [1.0, 1.75, 2.0][i % 3];
            let set = Settings { design, ..Settings::DEFAULT };
            let mut toy = Toy::new(w as f32 / scale, h as f32 / scale, set);
            let mut painter = Painter::default();
            for frame in 0..240 {
                toy.advance(1.0 / 60.0);
                if frame == 60 {
                    toy.grab(toy.ball(), 1.0);
                    toy.drag_to(vec2(60.0, 80.0), 1.01);
                    toy.let_go(1.02);
                }
                if frame == 120 {
                    toy.cut();
                }
                if frame % 7 != 0 {
                    continue;
                }
                let mut pixmap = Pixmap::new(w, h).unwrap();
                painter.paint(&mut pixmap.as_mut(), &toy, scale);
                let area = area(&toy, scale, w as i32, h as i32);
                clear(pixmap.data_mut(), w as i32 * 4, area);
                assert!(pixmap.data().iter().all(|b| *b == 0), "{design:?}, frame {frame}");
            }
        }
    }

    #[test]
    fn the_game_stays_inside_its_areas_too() {
        let (w, h) = (1900, 1100);
        for (n, scale) in [1.0, 1.5].into_iter().enumerate() {
            let set = Settings::DEFAULT;
            let mut toy = Toy::new(w as f32 / scale, h as f32 / scale, set);
            let mut course = Course::new(4 + n as u64);
            course.new_ball(&toy);
            assert_eq!(course.buzzers().count(), 2);
            let mut painter = Painter::default();
            let (mut confetti, mut labels) = (0, 0);
            for frame in 0..2400 {
                course.advance(Some(&mut toy), 1.0 / 60.0);
                if frame % 240 == 59 {
                    let mut aims = (0..2).filter_map(|i| course.aim(i));
                    if let Some((from, vel, _)) = aims.find(|a| a.2.is_none()) {
                        toy.shoot(from, vel);
                    }
                }
                if frame % 11 != 0 {
                    continue;
                }
                confetti += course.confetti().len();
                labels += course.label().is_some() as u32;
                let mut pixmap = Pixmap::new(w, h).unwrap();
                painter.scene(&mut pixmap.as_mut(), Some(&toy), &course, scale);
                for area in areas(Some(&toy), &course, scale, w as i32, h as i32) {
                    clear(pixmap.data_mut(), w as i32 * 4, area);
                }
                assert!(pixmap.data().iter().all(|b| *b == 0), "frame {frame} at {scale}");
            }
            assert!(confetti > 0 && labels > 0, "{confetti} {labels}: nothing was tested");
        }
    }

    /// The game for the README, see `preview`. LANG chooses the language.
    #[test]
    #[ignore]
    fn game_pictures() {
        let dir = std::env::var("PREVIEW_DIR").unwrap();
        let mut toy = Toy::new(1200.0, 640.0, Settings { rope_length: 200.0, ..Settings::DEFAULT });
        let mut course = Course::new(12);
        course.new_ball(&toy);
        let (mut shown, mut lit_for) = (0, 0);
        for frame in 0..9000 {
            course.advance(Some(&mut toy), 1.0 / 60.0);
            if frame % 240 == 59
                && let Some((from, vel, _)) =
                    (0..2).filter_map(|i| course.aim(i)).find(|a| a.2.is_none())
            {
                toy.shoot(from, vel);
            }
            let lit = course.buzzers().any(Buzzer::is_lit) && course.label().is_some();
            lit_for = if lit { lit_for + 1 } else { 0 };
            if shown < 4 && lit_for == 50 {
                let mut cell = Pixmap::new(1800, 960).unwrap();
                Painter::default().scene(&mut cell.as_mut(), Some(&toy), &course, 1.5);
                for p in cell.data_mut().as_chunks_mut::<4>().0 {
                    p.swap(0, 2);
                }
                let mut scene = backdrop(1800, 960);
                let (plain, ts) = (PixmapPaint::default(), Transform::identity());
                scene.draw_pixmap(0, 0, cell.as_ref(), &plain, ts, None);
                scene.save_png(format!("{dir}/game-{shown}.png")).unwrap();
                shown += 1;
            }
        }
    }

    #[test]
    fn after_a_shot_the_rope_can_be_cut_from_where_the_mouse_is() {
        let mut toy = Toy::new(1975.0, 1170.0, Settings::DEFAULT);
        let under = |toy: &Toy, p: Vec2| {
            grip(toy, 1.0).iter().any(|[x, y, w, h]| {
                let (px, py) = (p.x as i32, p.y as i32);
                (*x..x + w).contains(&px) && (*y..y + h).contains(&py)
            })
        };
        let mouse = vec2(500.0, 700.0);
        assert!(!under(&toy, mouse));
        toy.shoot(mouse, vec2(0.0, 0.0));
        toy.advance(0.05);
        for _ in 0..10 {
            toy.advance(0.05);
        }
        assert!((toy.ball() - mouse).length() > 200.0, "the ball is far away");
        assert!(under(&toy, mouse) && under(&toy, mouse + vec2(60.0, 0.0)));
        assert!(!under(&toy, mouse + vec2(120.0, 0.0)));
        for _ in 0..50 {
            toy.advance(0.05);
        }
        assert!(!under(&toy, mouse), "the click belongs to the windows again");
    }

    /// Pairs of buzzers and the way of the ball that hits both, see `preview`.
    #[test]
    #[ignore]
    fn pairs_picture() {
        let dir = std::env::var("PREVIEW_DIR").unwrap();
        let (w, h) = (1200, 710);
        let mut sheet = Pixmap::new(2 * w + 20, 2 * h + 20).unwrap();
        sheet.fill(Color::WHITE);
        let designs = [Design::Basketball, Design::Football, Design::Tennis, Design::YoYo];
        for (n, design) in designs.into_iter().enumerate() {
            let size = vec2(1975.0, 1170.0);
            let set = Settings { design, ..Settings::DEFAULT };
            let mut toy = Toy::new(size.x, size.y, set);
            let mut course = Course::new(n as u64 * 7 + 4);
            course.new_ball(&toy);
            for _ in 0..1200 {
                course.advance(Some(&mut toy), 1.0 / 60.0);
            }
            let scale = w as f32 / size.x;
            let mut cell = Pixmap::new(w, h).unwrap();
            Painter::default().scene(&mut cell.as_mut(), Some(&toy), &course, scale);
            let aim = course.double().next().unwrap();
            toy.shoot(aim.0, aim.1);
            let mut way = PathBuilder::new();
            way.move_to(aim.0.x, aim.0.y);
            for i in 0..600 {
                if aim.2.is_some_and(|cut| i as f32 / 120.0 >= cut) && !toy.is_leaving() {
                    toy.cut();
                    let dot = circle(toy.ball(), 11.0);
                    let white = Shader::SolidColor(Color::WHITE);
                    fill(&mut cell.as_mut(), Transform::from_scale(scale, scale), dot, white);
                }
                course.advance(Some(&mut toy), 1.0 / 120.0);
                way.line_to(toy.ball().x, toy.ball().y);
                if course.buzzers().filter(|b| b.is_lit()).count() == 2 {
                    break;
                }
            }
            let ts = Transform::from_scale(scale, scale);
            line(&mut cell.as_mut(), ts, &way.finish().unwrap(), 5.0, rgb(0xffe27a, 255));
            for p in cell.data_mut().as_chunks_mut::<4>().0 {
                p.swap(0, 2);
            }
            let (x, y) = ((n as u32 % 2 * (w + 20)) as i32, (n as u32 / 2 * (h + 20)) as i32);
            let (plain, ts) = (PixmapPaint::default(), Transform::identity());
            sheet.draw_pixmap(x, y, backdrop(w, h).as_ref(), &plain, ts, None);
            sheet.draw_pixmap(x, y, cell.as_ref(), &plain, ts, None);
        }
        sheet.save_png(format!("{dir}/pairs.png")).unwrap();
    }

    #[test]
    fn every_design_has_its_own_picture() {
        let all: Vec<_> = Design::ALL.iter().map(|d| picture(*d, 64).unwrap()).collect();
        for (i, a) in all.iter().enumerate() {
            assert!(all[..i].iter().all(|b| a.data() != b.data()));
        }
        // Red stays red: the basketball is orange, not blue.
        let p = all[2].pixel(24, 40).unwrap();
        assert!(p.red() > p.blue());
    }

    /// Something like a wallpaper.
    fn backdrop(width: u32, height: u32) -> Pixmap {
        let mut scene = Pixmap::new(width, height).unwrap();
        let (w, h) = (width as f32, height as f32);
        let back = tiny_skia::LinearGradient::new(
            Point::from_xy(0.0, 0.0),
            Point::from_xy(w, h),
            vec![
                GradientStop::new(0.0, Color::from_rgba8(43, 88, 118, 255)),
                GradientStop::new(1.0, Color::from_rgba8(118, 92, 140, 255)),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        );
        let all = tiny_skia::Rect::from_xywh(0.0, 0.0, w, h).unwrap();
        scene.fill_rect(all, &paint(back.unwrap()), Transform::identity(), None);
        scene
    }

    /// The picture for the README, see `preview`.
    #[test]
    #[ignore]
    fn screenshot() {
        let dir = std::env::var("PREVIEW_DIR").unwrap();
        let mut scene = backdrop(1800, 900);
        // Place of the rope and its length for every design.
        let places = [
            (70.0, 230.0),
            (150.0, 130.0),
            (250.0, 240.0),
            (350.0, 90.0),
            (430.0, 270.0),
            (520.0, 110.0),
            (600.0, 200.0),
            (665.0, 90.0),
            (780.0, 150.0),
        ];
        for (design, (x, rope_length)) in Design::ALL.into_iter().zip(places) {
            let set = Settings { design, rope_length, buzzers: false, ..Settings::DEFAULT };
            let mut toy = Toy::new(400.0, 450.0, set);
            for _ in 0..3600 {
                toy.advance(1.0 / 60.0);
            }
            let mut cell = Pixmap::new(800, 900).unwrap();
            Painter::default().paint(&mut cell.as_mut(), &toy, 2.0);
            for p in cell.data_mut().as_chunks_mut::<4>().0 {
                p.swap(0, 2);
            }
            let left = (x * 2.0) as i32 - 600; // the rope hangs at 3/4 of the width
            let (plain, ts) = (PixmapPaint::default(), Transform::identity());
            scene.draw_pixmap(left, 0, cell.as_ref(), &plain, ts, None);
        }
        scene.save_png(format!("{dir}/toys.png")).unwrap();
    }

    /// The yo-yo after a tap, see `preview`.
    #[test]
    #[ignore]
    fn yo_yo_film() {
        let dir = std::env::var("PREVIEW_DIR").unwrap();
        let set = Settings { design: Design::YoYo, buzzers: false, ..Settings::DEFAULT };
        let mut toy = Toy::new(500.0, 420.0, set);
        for _ in 0..3600 {
            toy.advance(1.0 / 60.0);
        }
        toy.grab(toy.ball(), 0.0);
        toy.let_go(0.1);
        let mut film = Pixmap::new(20 * 70, 310).unwrap();
        for i in 0..20 {
            for _ in 0..6 {
                toy.advance(1.0 / 60.0);
            }
            let mut screen = Pixmap::new(500, 310).unwrap();
            screen.fill(Color::from_rgba8(170, 150, 130, 255));
            Painter::default().paint(&mut screen.as_mut(), &toy, 1.0);
            let part = tiny_skia::IntRect::from_xywh(341, 0, 68, 310).unwrap();
            let cell = screen.as_ref().clone_rect(part).unwrap();
            let ts = Transform::identity();
            film.draw_pixmap(i * 70, 0, cell.as_ref(), &PixmapPaint::default(), ts, None);
        }
        for p in film.data_mut().as_chunks_mut::<4>().0 {
            p.swap(0, 2);
        }
        film.save_png(format!("{dir}/film-yoyo.png")).unwrap();
    }

    /// Writes pictures to look at: PREVIEW_DIR=/some/folder cargo test preview -- --ignored
    #[test]
    #[ignore]
    fn preview() {
        let dir = std::env::var("PREVIEW_DIR").unwrap();
        let mut sheet = Pixmap::new(9 * 160, 380).unwrap();
        sheet.fill(Color::from_rgba8(110, 130, 150, 255));
        let plain = PixmapPaint::default();
        for (i, design) in Design::ALL.into_iter().enumerate() {
            let x = i as i32 * 160;
            let ts = Transform::identity();
            let big = picture(design, 140).unwrap();
            sheet.draw_pixmap(x + 10, 10, big.as_ref(), &plain, ts, None);
            // In the size it has on the screen.
            let size = design.body().radius * 2.0;
            let real = picture(design, size as u32).unwrap();
            let left = x + 80 - size as i32 / 2;
            sheet.draw_pixmap(left, 350 - size as i32, real.as_ref(), &plain, ts, None);
        }
        sheet.save_png(format!("{dir}/designs.png")).unwrap();

        let set = Settings { design: Design::Tyre, rope_colour: 0x4aa3df, ..Settings::DEFAULT };
        let mut toy = Toy::new(500.0, 420.0, set);
        for _ in 0..1800 {
            toy.advance(1.0 / 60.0);
        }
        toy.cut();
        let mut painter = Painter::default();
        let mut film = Pixmap::new(6 * 250, 4 * 210).unwrap();
        film.fill(Color::from_rgba8(150, 130, 110, 255));
        for i in 0..24 {
            for _ in 0..5 {
                toy.advance(1.0 / 60.0);
            }
            let mut cell = Pixmap::new(248, 208).unwrap();
            cell.fill(Color::from_rgba8(170, 150, 130, 255));
            painter.paint(&mut cell.as_mut(), &toy, 0.5);
            let ts = Transform::identity();
            film.draw_pixmap(i % 6 * 250, i / 6 * 210, cell.as_ref(), &plain, ts, None);
        }
        for p in film.data_mut().as_chunks_mut::<4>().0 {
            p.swap(0, 2);
        }
        film.save_png(format!("{dir}/film-cut.png")).unwrap();
    }
}
