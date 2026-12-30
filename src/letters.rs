//! A few letters made of lines, just enough for "3 in a row" and "3 in Folge".
//! Capitals are 10 high, y points down, 10 is the base line.

use crate::physics::{Vec2, vec2};

pub const GAP: f32 = 2.4;

/// The lines of a text and how wide it is.
pub fn write(text: &str) -> (Vec<Vec<Vec2>>, f32) {
    let (mut lines, mut x) = (Vec::new(), 0.0);
    for c in text.chars() {
        let (width, strokes) = letter(c);
        for stroke in strokes {
            lines.push(stroke.into_iter().map(|p| p + vec2(x, 0.0)).collect());
        }
        x += width + GAP;
    }
    (lines, (x - GAP).max(0.0))
}

/// Of an ellipse, in degrees: 0 is right, 90 is down.
fn arc(x: f32, y: f32, across: f32, down: f32, from: f32, to: f32) -> Vec<Vec2> {
    let steps = ((to - from).abs() / 15.0).ceil() as usize;
    let at = |i: usize| (from + (to - from) * i as f32 / steps as f32).to_radians();
    (0..=steps).map(|i| vec2(x + across * at(i).cos(), y + down * at(i).sin())).collect()
}

fn letter(c: char) -> (f32, Vec<Vec<Vec2>>) {
    let path = |points: &[(f32, f32)]| points.iter().map(|p| vec2(p.0, p.1)).collect::<Vec<_>>();
    let round = |x, y, across, down| arc(x, y, across, down, 0.0, 360.0);
    match c {
        '0' => (6.0, vec![round(3.0, 5.0, 3.0, 5.0)]),
        '1' => (2.4, vec![path(&[(0.0, 2.4), (2.4, 0.0), (2.4, 10.0)])]),
        '2' => {
            let top = arc(3.0, 3.0, 3.0, 3.0, 190.0, 395.0);
            (6.0, vec![[top, path(&[(0.0, 10.0), (6.0, 10.0)])].concat()])
        }
        '3' => {
            let (top, low) =
                (arc(2.7, 2.5, 2.6, 2.5, 205.0, 450.0), arc(2.7, 7.4, 3.0, 2.6, 270.0, 515.0));
            (5.7, vec![top, low])
        }
        '4' => (6.2, vec![path(&[(4.6, 10.0), (4.6, 0.0), (0.0, 7.0), (6.2, 7.0)])]),
        '5' => {
            let low = arc(2.8, 6.8, 3.1, 3.2, 225.0, 505.0);
            (5.9, vec![[path(&[(5.4, 0.0), (1.0, 0.0)]), low].concat()])
        }
        '6' => (6.0, vec![path(&[(4.4, 0.0), (0.5, 5.6)]), round(3.0, 7.0, 3.0, 3.0)]),
        '7' => (6.0, vec![path(&[(0.0, 0.0), (6.0, 0.0), (2.0, 10.0)])]),
        '8' => (6.0, vec![round(3.0, 2.4, 2.4, 2.4), round(3.0, 7.4, 3.0, 2.6)]),
        '9' => (6.0, vec![round(3.0, 3.0, 3.0, 3.0), path(&[(5.5, 4.4), (1.6, 10.0)])]),
        'F' => (
            5.0,
            vec![path(&[(5.0, 0.0), (0.0, 0.0), (0.0, 10.0)]), path(&[(0.0, 4.9), (4.2, 4.9)])],
        ),
        'a' => (5.4, vec![round(2.7, 7.0, 2.7, 3.0), path(&[(5.4, 4.0), (5.4, 10.0)])]),
        'e' => {
            let bow = arc(2.8, 7.0, 2.8, 3.0, 360.0, 45.0);
            (5.6, vec![[path(&[(0.1, 7.0)]), bow].concat()])
        }
        'g' => {
            let hook = arc(2.8, 11.0, 2.6, 2.4, 0.0, 145.0);
            (5.4, vec![round(2.7, 7.0, 2.7, 3.0), [path(&[(5.4, 4.0)]), hook].concat()])
        }
        'i' => (0.0, vec![path(&[(0.0, 4.0), (0.0, 10.0)]), path(&[(0.0, 1.0), (0.0, 1.05)])]),
        'l' => (0.0, vec![path(&[(0.0, 0.0), (0.0, 10.0)])]),
        'n' => {
            let bow = arc(2.5, 6.5, 2.5, 2.5, 180.0, 360.0);
            (5.0, vec![path(&[(0.0, 4.0), (0.0, 10.0)]), [bow, path(&[(5.0, 10.0)])].concat()])
        }
        'o' => (5.6, vec![round(2.8, 7.0, 2.8, 3.0)]),
        'r' => {
            let bow = arc(2.7, 6.8, 2.7, 2.8, 180.0, 300.0);
            (3.8, vec![path(&[(0.0, 4.0), (0.0, 10.0)]), bow])
        }
        'w' => {
            let points = [(0.0, 4.0), (1.8, 10.0), (3.6, 4.6), (5.4, 10.0), (7.2, 4.0)];
            (7.2, vec![path(&points)])
        }
        _ => (2.0, Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words;

    #[test]
    fn has_all_letters_it_needs() {
        let both = words::both("in a row").map(str::to_owned).concat();
        for c in both.chars().chain('0'..='9').filter(|c| *c != ' ') {
            assert!(!letter(c).1.is_empty(), "no {c:?}");
        }
    }
}
