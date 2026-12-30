//! What every cell of the array holds at one moment of a run. The coupled run opens one row and follows its columns;
//! all other rows are only refreshed, so their voltage follows from the leakage law and their age. That is a reduced
//! model beside the run, not a part of it.
use crate::timeline::Moment;
use gnostic_dram::design::{Design, Timing};
use gnostic_workers::Stop;

/// Cells along one side of a brick.
pub const SIDE: u32 = 64;
pub const LEVELS: u8 = 8;
/// The row that the workload opens. The experiment names none, so this is a choice: the middle one.
pub const OPEN: u32 = 512;

/// Which cells hold a one. Every row holds the same number of them, as the workload says, in an order of its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pattern {
    pub rows: u32,
    pub columns: u32,
    pub ones: u32,
}
impl Pattern {
    pub fn one(&self, row: u32, column: u32) -> bool {
        // A shuffle of the columns: every step can be undone, so each column appears once.
        let mask = self.columns - 1;
        let mut key = row.wrapping_mul(0x9e37_79b9) ^ 0x5bd1_e995;
        key = (key ^ key >> 15).wrapping_mul(0x85eb_ca6b);
        key ^= key >> 13;
        let half = self.columns.trailing_zeros() / 2 + 1;
        let mut c = (column ^ key) & mask;
        for k in [0x2c1b_3c6d_u32, 0x297a_2d39, 0x1b56_c4e9] {
            c = c.wrapping_mul(k) & mask;
            c ^= c >> half;
            c = c.wrapping_add(key >> 9) & mask;
        }
        c < self.ones
    }
}

/// Everything that decides the voltages, frozen for one moment of one run.
#[derive(Clone, Debug)]
pub struct Cells {
    pub pattern: Pattern,
    pub supply_v: f64,
    pub die_k: f64,
    /// Volts of a cell that held a one and of one that held a zero, by row, and seconds since the last refresh.
    pub volts: Vec<[f64; 2]>,
    pub age_s: Vec<f64>,
    design: Design,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    pub one: bool,
    pub volts: f64,
    pub age_s: f64,
    /// Between the bit lines if it were read now.
    pub margin_v: f64,
}
impl Cells {
    pub fn of(design: &Design, timing: &Timing, pattern: Pattern, m: &Moment) -> Self {
        // Rows are refreshed one after another, evenly spread over the refresh time. The open row was just restored.
        let age = |row: u32| {
            if row == OPEN {
                return 0.0;
            }
            let turn = (row as u64 * 389 % pattern.rows as u64) as f64 / pattern.rows as f64;
            turn * timing.refresh_s
        };
        // Leakage is smooth in time, so a curve through 65 points is enough.
        const POINTS: usize = 64;
        let curve = |start: f64| -> Vec<f64> {
            let from = Design { supply_v: design.supply_v, ..design.clone() };
            (0..=POINTS)
                .map(|k| from.idle(start, timing.refresh_s * k as f64 / POINTS as f64, m.die_k))
                .collect()
        };
        let curves = [curve(m.cell_v), curve(0.0)];
        let read = |c: &[f64], age: f64| {
            let x = age / timing.refresh_s * POINTS as f64;
            let k = (x as usize).min(POINTS - 1);
            c[k] + (c[k + 1] - c[k]) * (x - k as f64)
        };
        let age_s: Vec<f64> = (0..pattern.rows).map(age).collect();
        Self {
            volts: age_s.iter().map(|a| [read(&curves[0], *a), read(&curves[1], *a)]).collect(),
            age_s,
            supply_v: design.supply_v,
            die_k: m.die_k,
            pattern,
            design: design.clone(),
        }
    }
    pub fn at(&self, [row, column]: [u32; 2]) -> Cell {
        let one = self.pattern.one(row, column);
        let volts = self.volts[row as usize][!one as usize];
        Cell { one, volts, age_s: self.age_s[row as usize], margin_v: self.design.margin(volts) }
    }
    /// Bricks at a level, along rows and along columns.
    pub fn bricks(&self, level: u8) -> [u32; 2] {
        [self.pattern.rows, self.pattern.columns].map(|n| n.div_ceil(1 << level).div_ceil(SIDE))
    }
    /// Means over 2^level by 2^level cells, as shares of the supply. `None` when told to stop.
    pub fn brick(&self, level: u8, at: [u16; 2], stop: &Stop) -> Option<Vec<f32>> {
        let n = 1u32 << level;
        let low = [0, 1].map(|k| at[k] as u32 * SIDE * n);
        let mut out = vec![0f32; (SIDE * SIDE) as usize];
        let mut sums = vec![[0f64; 2]; (SIDE * SIDE) as usize];
        for row in low[0]..(low[0] + SIDE * n).min(self.pattern.rows) {
            if stop.asked() {
                return None;
            }
            let x = (row - low[0]) >> level;
            let v = self.volts[row as usize];
            for column in low[1]..(low[1] + SIDE * n).min(self.pattern.columns) {
                let y = (column - low[1]) >> level;
                let s = &mut sums[(y * SIDE + x) as usize];
                s[0] += v[!self.pattern.one(row, column) as usize];
                s[1] += 1.0;
            }
        }
        for (o, s) in out.iter_mut().zip(&sums) {
            *o = if s[1] > 0.0 { (s[0] / s[1] / self.supply_v) as f32 } else { 0.0 };
        }
        Some(out)
    }
}

/// Which level to read, given the pixels that one cell covers across. Finer once a value spreads over more than 1.25
/// pixels, coarser below 0.55. The docket suggests 0.65, but levels are a factor of two apart, so 1.25 becomes 0.625
/// and the choice would flip back at once.
pub fn level(now: u8, cell_px: f64) -> u8 {
    let mut l = now.min(LEVELS - 1);
    while l > 0 && cell_px * (1u32 << l) as f64 > 1.25 {
        l -= 1;
    }
    while l < LEVELS - 1 && cell_px * ((1u32 << l) as f64) < 0.55 {
        l += 1;
    }
    l
}
/// How much of the next coarser level to mix in: none while a value covers 1.1 pixels or more, all below 0.625. Both
/// ways the change of level falls where the picture already is the coarser one, so nothing jumps.
pub fn fade(level: u8, cell_px: f64) -> f64 {
    if level + 1 >= LEVELS {
        return 0.0;
    }
    ((1.1 - cell_px * (1u32 << level) as f64) / (1.1 - 0.625)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    const P: Pattern = Pattern { rows: 1024, columns: 8192, ones: 4096 };
    fn moment() -> Moment {
        Moment {
            tick: 0,
            seconds: 0.0,
            board_k: 300.0,
            package_k: 300.0,
            die_k: 314.0,
            pad_least_v: 0.9,
            die_least_v: 0.8,
            die_mean_v: 0.9,
            sensed_ps: None,
            restored_ps: None,
            margin_mv: 40.0,
            cell_v: 0.93,
            read_ok: true,
            sent: crate::out::Sent {
                bit: Some(true),
                received: Some(true),
                leaves_ps: 31500.0,
                arrives_ps: 31873.0,
                level_v: 0.29,
            },
            holds_s: 1.0,
            margin_after_refresh_mv: 40.0,
            cycle_j: 0.0,
        }
    }
    #[test]
    fn every_row_holds_as_many_ones_as_the_workload_says() {
        for row in (0..P.rows).step_by(37).chain([OPEN]) {
            assert_eq!((0..P.columns).filter(|c| P.one(row, *c)).count(), 4096, "{row}");
        }
        // No columns or rows that look alike.
        for (a, b) in [(1, 2), (511, 512), (0, 1023)] {
            let same = (0..P.columns).filter(|c| P.one(a, *c) == P.one(b, *c)).count() as f64;
            assert!((same - 4096.0).abs() < 300.0, "rows {a} and {b}: {same}");
        }
        let runs = (1..P.columns).filter(|c| P.one(9, *c) != P.one(9, c - 1)).count() as f64;
        assert!((runs - 4096.0).abs() < 300.0, "{runs}");
    }
    #[test]
    fn a_coarse_brick_is_the_mean_of_the_fine_ones() {
        let c = Cells::of(&Design::default(), &Timing::default(), P, &moment());
        let make = |l, at| c.brick(l, at, &Stop::default()).unwrap();
        let coarse = make(1, [2, 30]);
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let fine = make(0, [4 + dx, 60 + dy]);
            for y in 0..32usize {
                for x in 0..32usize {
                    let f = |i: usize, j: usize| fine[(2 * y + j) * 64 + 2 * x + i];
                    let mean = 0.25 * (f(0, 0) + f(1, 0) + f(0, 1) + f(1, 1));
                    let got = coarse[(y + 32 * dy as usize) * 64 + x + 32 * dx as usize];
                    assert!((mean - got).abs() < 1e-6);
                }
            }
        }
        // And a brick says what a probe of the cell says.
        let fine = make(0, [8, 64]);
        let cell = c.at([8 * 64 + 5, 64 * 64 + 9]);
        assert_eq!(fine[9 * 64 + 5], (cell.volts / c.supply_v) as f32);
    }
    #[test]
    fn the_level_does_not_flicker() {
        let mut l = 0;
        let mut changes = 0;
        // Out and back in, with a trembling hand.
        for k in 0..4000 {
            let far = if k < 2000 { k } else { 4000 - k } as f64 / 2000.0;
            let px = 40.0 * 2f64.powf(-13.0 * far) * (1.0 + 0.04 * ((k * 7919) % 13) as f64 / 13.0);
            let next = level(l, px);
            changes += (next != l) as u32;
            l = next;
            let spacing = px * (1u32 << l) as f64;
            assert!(l == 0 || spacing <= 1.25);
            assert!(l == LEVELS - 1 || spacing >= 0.55);
        }
        assert_eq!((l, changes), (0, 2 * (LEVELS as u32 - 1)));
    }
    #[test]
    fn told_to_stop_it_stops() {
        let c = Cells::of(&Design::default(), &Timing::default(), P, &moment());
        let (tx, rx) = std::sync::mpsc::channel();
        let make: gnostic_workers::Make = std::sync::Arc::new(move |k, s| {
            _ = tx.send(());
            c.brick(k.level, k.at, s)
        });
        let mut b = gnostic_workers::Bricks::new(1, 1 << 20, make);
        let top = gnostic_workers::Key { state: 1, level: 7, at: [0, 0] };
        b.want(vec![top], vec![]);
        rx.recv().unwrap();
        b.want(vec![], vec![]);
        assert_eq!(b.counts.cancelled, 1);
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert!(b.take().is_empty() && b.get(&top).is_none());
    }
    #[test]
    fn a_change_of_level_does_not_show() {
        // What the picture is made of: the level, and how far on to the next.
        let shown = |l: u8, px: f64| l as f64 + fade(l, px);
        let (mut now, mut px, mut changes) = (0, 3.0, 0);
        for step in 0..4000 {
            px *= if step < 2000 { 0.997 } else { 1.0 / 0.997 };
            let next = level(now, px);
            if next != now {
                // One step of 0.3 % past the change itself moves the blend by less than 0.01.
                assert!((shown(now, px) - shown(next, px)).abs() < 0.01, "{now} to {next} at {px}");
                changes += 1;
            }
            now = next;
        }
        assert!(changes >= 12, "{changes}");
    }
}
