//! How likely somebody wants each thing, going by what it looks like.
//!
//! A very small network, trained on 47,603 real taps that Google Research
//! published ("Android in the Wild", CC BY 4.0). It knows seven numbers about
//! a thing, all of them compared with the other things on the screen, and it
//! never sees a word or a picture. It is only a first guess for programs that
//! nobody has used here yet: the person's own clicks soon weigh more.
//! `tools/training` makes `likely.txt` and says how well it does.

use model::{Area, Target, TargetKind};
use std::sync::LazyLock;

const FACTS: usize = 7;
const HIDDEN: usize = 8;
/// More things than this are not compared, so that it stays quick.
const MOST: usize = 400;

struct Net {
    middle: [f32; FACTS],
    spread: [f32; FACTS],
    into: [[f32; FACTS]; HIDDEN],
    bias: [f32; HIDDEN],
    out: [f32; HIDDEN],
}

fn numbers<const N: usize>(line: Option<&str>) -> Option<[f32; N]> {
    let all: Vec<f32> = line?.split(' ').map(|word| word.parse().ok()).collect::<Option<_>>()?;
    all.try_into().ok()
}

fn read(text: &str) -> Option<Net> {
    let mut lines = text.lines();
    let (middle, spread) = (numbers(lines.next())?, numbers(lines.next())?);
    let mut into = [[0.0; FACTS]; HIDDEN];
    for row in &mut into {
        *row = numbers(lines.next())?;
    }
    Some(Net { middle, spread, into, bias: numbers(lines.next())?, out: numbers(lines.next())? })
}

/// Without a network everything is as likely as anything else.
static NET: LazyLock<Option<Net>> = LazyLock::new(|| read(include_str!("likely.txt")));

/// Seven numbers about each thing, compared with all the others.
fn facts(areas: &[Area]) -> Vec<[f32; FACTS]> {
    let boxes: Vec<(f32, f32, f32, f32, f32)> = areas
        .iter()
        .map(|a| {
            let (size, middle) = (a.size(), a.middle());
            (middle.x, middle.y, size.x.max(2.0), size.y.max(2.0), a.min.x)
        })
        .collect();
    let mut heights: Vec<f32> = boxes.iter().map(|b| b.3).collect();
    heights.sort_by(f32::total_cmp);
    let usual = heights.get(heights.len() / 2).copied().unwrap_or(1.0);
    let of = |(i, (x, y, w, h, left)): (usize, &(f32, f32, f32, f32, f32))| {
        let (mut gap, mut row, mut column, mut same) = (f32::MAX, 0.0_f32, 0.0_f32, 0.0_f32);
        for (j, (ox, oy, ow, oh, other_left)) in boxes.iter().enumerate() {
            if i == j {
                continue;
            }
            let dx = ((x - ox).abs() - (w + ow) / 2.0).max(0.0);
            let dy = ((y - oy).abs() - (h + oh) / 2.0).max(0.0);
            gap = gap.min(dx * dx + dy * dy);
            row += f32::from(u8::from((y - oy).abs() < usual * 0.5));
            column += f32::from(u8::from((left - other_left).abs() < usual * 0.25));
            same += f32::from(u8::from((h - oh).abs() < usual * 0.15));
        }
        [
            (h / usual).ln(),
            (w / h).ln(),
            (w * h / (usual * usual)).ln() / 2.0,
            (gap.sqrt() / usual).min(50.0).ln_1p(),
            row.ln_1p(),
            column.ln_1p(),
            same.ln_1p(),
        ]
    };
    boxes.iter().enumerate().map(of).collect()
}

/// Fills in [`Target::likely`]. Zero is the usual share; one more is about
/// three times as likely.
pub fn judge(targets: &mut [Target]) {
    let Some(net) = NET.as_ref() else { return };
    // Whole pages were no choice in the training data.
    let mut things: Vec<&mut Target> = targets.iter_mut().filter(|t| t.kind != TargetKind::Scroll).collect();
    if things.len() < 2 || things.len() > MOST {
        return;
    }
    let areas: Vec<Area> = things.iter().map(|t| t.area).collect();
    let scores: Vec<f32> = facts(&areas).iter().map(|facts| net.score(facts)).collect();
    let usual = (scores.iter().map(|s| s.exp()).sum::<f32>() / scores.len() as f32).ln();
    for (thing, score) in things.iter_mut().zip(scores) {
        thing.likely = score - usual;
    }
}

impl Net {
    fn score(&self, facts: &[f32; FACTS]) -> f32 {
        let scaled = facts.iter().zip(self.middle.iter().zip(&self.spread));
        let scaled: Vec<f32> = scaled.map(|(v, (middle, spread))| (v - middle) / spread).collect();
        let hidden = self.into.iter().zip(&self.bias).map(|(row, bias)| {
            let sum: f32 = row.iter().zip(&scaled).map(|(a, b)| a * b).sum();
            (sum + bias).tanh()
        });
        hidden.zip(&self.out).map(|(a, b)| a * b).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thing(x: f32, y: f32, wide: f32, high: f32) -> Target {
        Target::new(Area::new(x, y, x + wide, y + high), TargetKind::Click)
    }

    #[test]
    fn the_file_is_read_and_all_shares_together_are_one() {
        assert!(NET.is_some());
        let mut row: Vec<Target> = (0..12).map(|i| thing(i as f32 * 60.0, 0.0, 40.0, 40.0)).collect();
        row.push(thing(0.0, 200.0, 300.0, 60.0));
        judge(&mut row);
        let shares: f32 = row.iter().map(|t| t.likely.exp()).sum::<f32>() / row.len() as f32;
        assert!((shares - 1.0).abs() < 1e-3, "{shares}");
        assert!(row.iter().any(|t| t.likely.abs() > 0.05), "{row:?}");
    }

    #[test]
    fn odd_places_give_plain_numbers() {
        let mut odd = vec![thing(0.0, 0.0, 0.0, 0.0), thing(0.0, 0.0, 0.0, 0.0), thing(1e6, -1e6, 1e6, 1.0)];
        judge(&mut odd);
        assert!(odd.iter().all(|t| t.likely.is_finite()), "{odd:?}");
        judge(&mut []);
        judge(&mut [thing(0.0, 0.0, 1.0, 1.0)]);
    }

    #[test]
    fn a_damaged_file_is_not_used() {
        assert!(read("1 2 3").is_none());
        assert!(read(&include_str!("likely.txt").replace('.', "x")).is_none());
    }

    #[test]
    fn a_full_screen_takes_well_under_a_blink() {
        let mut full: Vec<Target> =
            (0..400).map(|i| thing((i % 20) as f32 * 90.0, (i / 20) as f32 * 50.0, 80.0, 30.0)).collect();
        let start = std::time::Instant::now();
        (0..10).for_each(|_| judge(&mut full));
        let each = start.elapsed() / 10;
        println!("400 things: {each:?}");
        assert!(each.as_millis() < 20, "{each:?}");
    }
}
