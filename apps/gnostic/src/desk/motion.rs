//! E05: a picture in motion has few samples and fewer pixels. How far is it from the picture at rest, and does it hold
//! still while the eye hardly moves?
use super::{
    Look,
    film::Film,
    hands::{Done, Hands},
    trips::luminance,
};
use gnostic_experiments::stage::{
    across,
    stops::{ARRAY, BOARD, CELL, CHIP, CONTACT, EDGE, PLANE, SUPPLY, VIA},
};
use gnostic_world::Gate;
use serde::Serialize;
use std::path::Path;

/// Pixels of a block, and frames that are compared.
const BLOCK: usize = 40;
const FRAMES: usize = 24;
const CAPTION: usize = 100;
/// Pixels of a small block, and the range on the scale L* within which seven by seven of them count as an even area.
const FINE: usize = 8;
const EVEN: f64 = 3.0;
/// Every stop, and the array from as far as electrons still draw it: there many cells share a pixel.
const VIEWS: [(usize, Option<f64>, &str); 10] = [
    (CHIP, None, "chip"),
    (EDGE, None, "edge"),
    (SUPPLY, None, "supply"),
    (VIA, None, "via"),
    (BOARD, None, "board"),
    (PLANE, None, "plane"),
    (CONTACT, None, "contact"),
    (ARRAY, None, "array"),
    (ARRAY, Some(0.25e-3), "array-wide"),
    (CELL, None, "cell"),
];
/// Samples a pixel for the picture that counts as at rest. A block has 1600 pixels, so its mean is known to about 0.1 %.
const REST: u32 = 256;
/// About as many samples as the window has after 1, 3 and 10 seconds at rest.
const AT_REST: [u32; 3] = [16, 48, 160];
/// Radians that the eye turns from frame to frame: a tenth of a pixel or less, so that only noise and lost detail
/// change; and at the speed of a hand, 20 degrees in a second.
const CREEP: f64 = 1e-5;
const TURN: f64 = 0.006;
/// Times that it turns to the same place. Specks are a matter of chance, and once is not enough to know.
const THROWS: usize = 3;

#[derive(Clone, Debug, Serialize)]
pub struct Row {
    pub stop: String,
    /// Pixels traced for a frame in motion.
    pub drawn: [u32; 2],
    /// Milliseconds a million samples took, in motion and at rest.
    pub cost: [f32; 2],
    /// Luminance in motion over that at rest: of the whole picture, and the worst of all blocks.
    pub whole: f64,
    pub block: f64,
    /// From frame to frame: the spread of a block's luminance, over all blocks and in the worst.
    pub flicker: f64,
    pub flicker_block: f64,
    /// While the eye turns at the speed of a hand: luminance over that at rest from the same place, and the RMS
    /// difference of the blocks.
    pub turning: f64,
    pub turning_blocks: f64,
    /// In areas that are even at rest: how far a small block lies off those around it while the eye turns, on the scale
    /// L*, less what it does at rest. All but one place in a thousand stay below. Stripes and specks show here. The
    /// worst of [`THROWS`].
    pub specks: f64,
    /// After it stopped: largest change of a block's lightness between one frame and the next, on the scale L* from 0
    /// to 100, on which a step of 1 is about the least that an eye can tell.
    pub stopping: f64,
}
fn lightness(y: f64) -> f64 {
    if y > 0.008856 { 116.0 * y.cbrt() - 16.0 } else { 903.3 * y }
}
/// Both pictures by small blocks, row after row.
fn specks(turned: &[f64], rest: &[f64], wide: usize) -> f64 {
    let [a, b] = [turned, rest].map(|v| v.iter().map(|y| lightness(*y)).collect::<Vec<_>>());
    let mut off = vec![];
    for y in 3..(b.len() / wide).saturating_sub(3) {
        for x in 3..wide - 3 {
            let around = || (y - 3..=y + 3).flat_map(|j| (x - 3..=x + 3).map(move |i| j * wide + i));
            let low = around().fold(f64::MAX, |l, k| l.min(b[k]));
            let high = around().fold(f64::MIN, |l, k| l.max(b[k]));
            if high - low < EVEN {
                let apart = |v: &[f64]| v[y * wide + x] - around().map(|k| v[k]).sum::<f64>() / 49.0;
                off.push((apart(&a) - apart(&b)).abs());
            }
        }
    }
    off.sort_by(f64::total_cmp);
    off.get(off.len().saturating_sub(1 + off.len() / 1000)).copied().unwrap_or(0.0)
}
/// Frames that are timed one after the other.
const TIMED: usize = 120;
/// The window's size in motion rests on the card's own clock. Does every frame get marks of its own, though the next
/// one is handed over before it is finished?
fn marks(h: &mut Film) -> Done<Option<Gate>> {
    if !h.painter.gpu.device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
        return Ok(None);
    }
    h.desk.go(BOARD);
    h.desk.land();
    let all = h.stream(TIMED, CREEP)?;
    let missing = all.done.len().saturating_sub(all.laps.len());
    let twice = all.laps.windows(2).filter(|w| w[1].began <= w[0].began).count();
    // Both lists begin with the first frame, so without gaps they belong together.
    let pairs = all.laps.iter().zip(&all.done).filter(|_| missing == 0);
    let longer = pairs.filter(|(l, done)| f64::from(l.work) > **done + 0.5).count();
    Ok(Some(Gate::at_most(
        "E05 clock of the graphics card",
        "frames without marks of their own",
        "",
        0.0,
        (missing + twice + longer) as f64,
        &format!(
            "{TIMED} frames, up to three at once: {missing} without marks or with some that do not fit together, {twice} not after the frame before, {longer} longer than until the card was done"
        ),
    )))
}
/// `only`: the views of one stop, to try something out.
pub fn verify(h: &mut Film, out: &Path, only: Option<usize>) -> Done<(Vec<Row>, Vec<Gate>)> {
    let ([w, high], _) = h.size();
    // The caption below the picture and the scale beside it are not part of the light.
    let all: Vec<[usize; 2]> = (0..(high as usize - CAPTION) / BLOCK)
        .flat_map(|y| (0..w as usize / BLOCK).map(move |x| [x, y]))
        .collect();
    let grid: Vec<[usize; 2]> = (0..(high as usize - CAPTION) / FINE)
        .flat_map(|y| (0..w as usize / FINE).map(move |x| [x, y]))
        .collect();
    let (mut rows, mut gates) = (vec![], vec![]);
    // The smallest that the window typically gets to on this machine; see bench/E05/window.
    h.painter().held = Some(4);
    for (stop, wide, file) in VIEWS.into_iter().filter(|v| only.is_none_or(|o| o == v.0)) {
        let d = h.desk();
        (d.look, d.picked) = (Look::Plain, None);
        d.go(stop);
        d.land();
        let mut name = d.stops()[stop].name.to_string();
        if let Some(w) = wide {
            d.orbit.distance *= w / across(&d.orbit);
            name = format!("{name}, {:.2} mm of it", w * 1e3);
        }
        h.controls().bare = true;
        // Until the size of the picture has settled.
        for _ in 0..40 {
            h.desk().orbit.turn += CREEP;
            h.step(vec![])?;
        }
        let mut seen = vec![];
        for _ in 0..FRAMES {
            h.desk().orbit.turn += CREEP;
            h.step(vec![])?;
            seen.push(luminance(&h.picture()?, w as usize, BLOCK, &all));
        }
        let (drawn, cost) = (h.painter().drawn, h.painter().view.cost());
        h.settle(REST)?;
        let rest = luminance(&h.picture()?, w as usize, BLOCK, &all);
        // The same from an eye that turns.
        let from = h.desk().orbit.turn;
        let (mut last, mut small) = (vec![], vec![]);
        for _ in 0..THROWS {
            for k in 1..=2 * FRAMES {
                h.desk().orbit.turn = from + k as f64 * TURN;
                h.step(vec![])?;
            }
            let rgb = h.picture()?;
            last = luminance(&rgb, w as usize, BLOCK, &all);
            small.push(luminance(&rgb, w as usize, FINE, &grid));
        }
        h.save(&out.join(format!("motion-{file}.png")))?;
        let (turned, mut stopping) = (last.clone(), 0f64);
        for n in 0..2 * FRAMES {
            h.step(vec![])?;
            let now = luminance(&h.picture()?, w as usize, BLOCK, &all);
            let change = now.iter().zip(&last).map(|(a, b)| (lightness(*a) - lightness(*b)).abs());
            stopping = change.fold(stopping, f64::max);
            last = now;
            if n == 8 {
                h.save(&out.join(format!("stopped-{file}.png")))?;
            }
        }
        for n in AT_REST {
            h.settle(n)?;
            h.save(&out.join(format!("after-{n}-{file}.png")))?;
        }
        h.settle(REST)?;
        let rgb = h.picture()?;
        let there = luminance(&rgb, w as usize, BLOCK, &all);
        let small_there = luminance(&rgb, w as usize, FINE, &grid);
        h.save(&out.join(format!("rest-{file}.png")))?;
        let sum = |v: &[f64]| v.iter().sum::<f64>();
        let off: f64 = turned.iter().zip(&there).map(|(a, b)| (a - b).powi(2)).sum();
        let n = FRAMES as f64;
        let mean: Vec<f64> = (0..all.len()).map(|b| seen.iter().map(|s| s[b]).sum::<f64>() / n).collect();
        let spread: Vec<f64> = (0..all.len())
            .map(|b| (seen.iter().map(|s| (s[b] - mean[b]).powi(2)).sum::<f64>() / n).sqrt() / rest[b])
            .collect();
        let most = |v: &mut dyn Iterator<Item = f64>| v.fold(0f64, f64::max);
        rows.push(Row {
            stop: name,
            drawn,
            cost,
            whole: mean.iter().sum::<f64>() / rest.iter().sum::<f64>(),
            block: most(&mut mean.iter().zip(&rest).map(|(m, r)| (m / r - 1.0).abs())),
            flicker: (spread.iter().map(|s| s * s).sum::<f64>() / spread.len() as f64).sqrt(),
            flicker_block: most(&mut spread.iter().copied()),
            turning: sum(&turned) / sum(&there),
            turning_blocks: (off / all.len() as f64).sqrt() / (sum(&there) / all.len() as f64),
            specks: most(&mut small.iter().map(|s| specks(s, &small_there, w as usize / FINE))),
            stopping,
        });
        h.controls().bare = false;
    }
    h.painter().held = None;
    gates.extend(marks(h)?);
    for r in &rows {
        let case = format!("E05 {} in motion", r.stop);
        let basis = format!(
            "{} frames, blocks of {BLOCK}x{BLOCK} pixels; drawn at {}x{}",
            FRAMES, r.drawn[0], r.drawn[1]
        );
        gates.push(Gate::within(
            &case,
            "luminance in motion over that at rest",
            "",
            1.0,
            r.whole,
            0.02,
            &basis,
        ));
        gates.push(Gate::at_most(
            &case,
            "flicker of blocks while the eye creeps, RMS",
            "",
            0.02,
            r.flicker,
            &basis,
        ));
        gates.push(Gate::within(
            &case,
            "luminance while the eye turns over that at rest from the same place",
            "",
            1.0,
            r.turning,
            0.02,
            &basis,
        ));
        gates.push(Gate::at_most(
            &case,
            "specks and stripes in even areas while the eye turns, all but 1 in 1000",
            "L*",
            5.0,
            r.specks,
            &format!(
                "blocks of {FINE}x{FINE} pixels against the 49 around them, the worst of {THROWS} turns; drawn at {}x{}",
                r.drawn[0], r.drawn[1]
            ),
        ));
        gates.push(Gate::at_most(
            &case,
            "largest change of a block from frame to frame after the eye stopped",
            "L*",
            5.0,
            r.stopping,
            &basis,
        ));
    }
    Ok((rows, gates))
}
