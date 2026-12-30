//! How long it takes from an input until the screen shows what it did. The times come from outside: when the system got
//! the input, and when it showed the frame. This puts them together. All are in seconds of one clock.
use super::measure::Spread;
use egui::{Color32, Rect, pos2, vec2};
use serde::{Deserialize, Serialize};
use std::fmt::Write;

/// A press, move or turn of the wheel that has to change the picture.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Input {
    /// When the system got it, and when the window heard of it.
    pub at: f64,
    pub came: f64,
    /// The frame that took it in.
    pub frame: usize,
    /// Where the pointer was, in pixels from the left side of the window.
    pub x: f64,
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Frame {
    /// It began, had a picture to draw on, was handed over.
    pub begun: f64,
    pub taken: f64,
    pub handed: f64,
    /// The card had finished it.
    pub done: Option<f64>,
    /// The system showed it. None if it never did.
    pub shown: Option<f64>,
    /// Its view is another than that of the frame before.
    pub moved: bool,
    /// The picture in it was traced for its view. A card that is behind may leave that to a later frame.
    pub traced: bool,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Log {
    pub inputs: Vec<Input>,
    pub frames: Vec<Frame>,
}

/// Where the time of one input went, in milliseconds. They follow each other and add up to the whole.
pub const PARTS: [&str; 6] = [
    "the window hears of it",
    "the frame begins",
    "a picture is free",
    "the program is done",
    "the card is done",
    "the screen shows it",
];
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Lag {
    pub at: f64,
    /// Nothing moved for a while before.
    pub first: bool,
    /// Until the screen showed it, or, if the system never tells that, until the card was done.
    pub whole: f64,
    pub parts: [f64; 6],
}
/// So long without a change of view makes the next input the first of a movement, in seconds.
const REST: f64 = 0.1;

impl Log {
    /// Whether the system told when it showed a picture. Without a real screen it may never do that.
    pub fn screen(&self) -> bool {
        self.frames.iter().any(|f| f.shown.is_some())
    }
    /// Fill in what was seen from outside: `sent` says when an input was given to the system and where it put the
    /// pointer. The system may hand over only the last of several inputs. The others then came with it.
    pub fn join(&mut self, sent: &[(f64, f64)], seen: &[Sight]) {
        for s in seen {
            if let Some(f) = s.mark.and_then(|frame| self.frames.get_mut(frame)) {
                f.shown = Some(f.shown.map_or(s.at, |at| at.min(s.at)));
            }
        }
        let (mut from, mut all) = (0, vec![]);
        for i in &self.inputs {
            let same = |s: &(f64, f64)| s.0 <= i.came && (s.1 - i.x).abs() < 1.5;
            if let Some(k) = sent[from..].iter().rposition(same) {
                all.extend(sent[from..=from + k].iter().map(|s| Input { at: s.0, ..*i }));
                from += k + 1;
            }
        }
        self.inputs = all;
    }
    /// Every input that changed the view and got to the end, and how many did not.
    pub fn lags(&self) -> (Vec<Lag>, usize) {
        let all = self.inputs.iter().map(|i| self.lag(i));
        let (some, none): (Vec<_>, Vec<_>) = all.partition(Option::is_some);
        (some.into_iter().flatten().collect(), none.len())
    }
    fn lag(&self, i: &Input) -> Option<Lag> {
        let took = self.frames.get(i.frame).filter(|f| f.moved)?;
        // The first picture that has it in and got to the end.
        let screen = self.screen();
        let end = |f: &Frame| if screen { f.shown } else { f.done };
        let f = self.frames[i.frame..].iter().find(|f| f.traced && f.done.is_some() && end(f).is_some())?;
        let last = end(f)?;
        // A frame may begin again when the screen gave no picture. What counts is when the input was there.
        let ends = [i.came, took.begun.max(i.came), took.taken, f.handed, f.done?, last];
        let mut from = i.at;
        let parts = ends.map(|t| (t - std::mem::replace(&mut from, t)) * 1e3);
        let before = self.frames[..i.frame].iter().rev().take_while(|f| i.at - f.handed < REST);
        Some(Lag { at: i.at, first: !before.into_iter().any(|f| f.moved), whole: (last - i.at) * 1e3, parts })
    }
    /// Milliseconds by which the time between two pictures is off a whole number of refreshes, the 95th percentile.
    /// A system that tells when it really showed them does so in step with the screen.
    pub fn off_beat(&self, refresh: f64) -> f64 {
        let shown: Vec<f64> = self.frames.iter().filter_map(|f| f.shown).collect();
        let off = shown.windows(2).map(|w| {
            let n = (w[1] - w[0]) * 1e3 / refresh;
            (n - n.round()).abs() * refresh
        });
        Spread::of(off.collect()).p95
    }
}

/// A new picture of the desktop, seen from outside the window.
#[derive(Clone, Copy, Debug)]
pub struct Sight {
    pub at: f64,
    /// The frame that its mark names. None if the mark could not be read.
    pub mark: Option<usize>,
    /// So many pictures of the system are in it. With more than one it was fetched late, and only the last one's time is
    /// known.
    pub of: u32,
}
/// How well the desktop was seen while the inputs came that count.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Tally {
    pub pictures: usize,
    pub marks_not_read: usize,
    pub more_than_one: usize,
    /// False if more than one mark in a hundred could not be read, or there was no picture at all.
    pub valid: bool,
}
impl Tally {
    /// Of what was seen from one moment to another. Before and after that the window may not be there.
    pub fn of(seen: &[Sight], [from, to]: [f64; 2]) -> Self {
        let during = || seen.iter().filter(|s| (from..=to).contains(&s.at));
        let pictures = during().count();
        let marks_not_read = during().filter(|s| s.mark.is_none()).count();
        let more_than_one = during().filter(|s| s.of > 1).count();
        Self {
            pictures,
            marks_not_read,
            more_than_one,
            valid: pictures > 0 && 100 * marks_not_read <= pictures,
        }
    }
}

/// The button of somebody's mouse while a program holds it down. It has to come up on every way out.
#[derive(Debug, Default)]
pub struct Hand {
    held: bool,
    over: Option<String>,
}
impl Hand {
    pub const fn new() -> Self {
        Self { held: false, over: None }
    }
    pub fn held(&self) -> bool {
        self.held
    }
    /// Give the system one input, after which the button is down or not. Once stopped, nothing is given any more.
    pub fn give(&mut self, down: bool, input: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
        if let Some(why) = &self.over {
            return Err(why.clone());
        }
        // If the system says no, nobody knows. To let go once too often does no harm.
        self.held |= down;
        input()?;
        self.held = down;
        Ok(())
    }
    /// For good. Lets go of the button if it may be down.
    pub fn stop(&mut self, why: &str, let_go: impl FnOnce()) {
        self.over.get_or_insert_with(|| why.into());
        if std::mem::take(&mut self.held) {
            let_go();
        }
    }
}
/// Why the button must come up at once, if it must: from whether the window's process has ended, whether the window is
/// under the pointer, and whether the screen is still being watched.
pub fn halt(ended: bool, under: bool, watched: bool) -> Option<&'static str> {
    match (ended, under, watched) {
        (true, ..) => Some("the window ended"),
        (_, false, _) => Some("the window is no longer under the pointer"),
        (.., false) => Some("the screen is no longer being watched"),
        _ => None,
    }
}

/// For a file: the seconds since the first input and the parts in milliseconds, all to 10 microseconds.
pub fn plain(lags: &[Lag]) -> Vec<Vec<f64>> {
    let short = |v: f64, by: f64| (v * by).round() / by;
    let from = lags.first().map_or(0.0, |l| l.at);
    let one = |l: &Lag| {
        let parts = l.parts.iter().map(|p| short(*p, 1e2));
        [short(l.at - from, 1e5)].into_iter().chain(parts).collect()
    };
    lags.iter().map(one).collect()
}

#[derive(Clone, Debug, Serialize)]
pub struct Row {
    pub stop: String,
    /// Single inputs from rest, or inputs in the middle of a movement.
    pub first: bool,
    /// False if the system never told when it showed a picture. All times then end when the card was done.
    pub shown: bool,
    pub inputs: usize,
    pub whole: Spread,
    /// Mean of every part. They add up to the mean of the whole.
    pub mean: f64,
    pub parts: [f64; 6],
    /// Share of the inputs that took less than [`LIMIT`].
    pub within: f64,
}
/// Milliseconds that 95 of 100 inputs may take.
pub const LIMIT: f64 = 50.0;
pub fn row(stop: &str, first: bool, shown: bool, lags: &[Lag]) -> Option<Row> {
    let of: Vec<&Lag> = lags.iter().filter(|l| l.first == first).collect();
    let n = of.len() as f64;
    let mean = |f: &dyn Fn(&Lag) -> f64| of.iter().map(|l| f(l)).sum::<f64>() / n;
    (!of.is_empty()).then(|| Row {
        stop: stop.into(),
        first,
        shown,
        inputs: of.len(),
        whole: Spread::of(of.iter().map(|l| l.whole).collect()),
        mean: mean(&|l| l.whole),
        parts: std::array::from_fn(|k| mean(&|l| l.parts[k])),
        within: of.iter().filter(|l| l.whole < LIMIT).count() as f64 / n,
    })
}
pub fn table(rows: &[Row]) -> String {
    let mut out = String::from("| Stop | Inputs | Median / 95 % / 99 % ms | Under 50 ms | Mean ms |");
    PARTS.iter().for_each(|p| _ = write!(out, " … until {p} |"));
    out += "\n|";
    out += &"---|".repeat(5 + PARTS.len());
    for r in rows {
        let how = if r.first { "from rest" } else { "moving" };
        let Spread { p50, p95, p99 } = r.whole;
        _ = write!(out, "\n| {} | {} {how} | {p50:.1} / {p95:.1} / {p99:.1} |", r.stop, r.inputs);
        if r.shown {
            _ = write!(out, " {:.0} % | {:.1} |", r.within * 100.0, r.mean);
            r.parts.iter().for_each(|p| _ = write!(out, " {p:.1} |"));
        } else {
            _ = write!(out, " not known | {:.1} |", r.mean);
            r.parts[..5].iter().for_each(|p| _ = write!(out, " {p:.1} |"));
            out += " not known |";
        }
    }
    out += "\n";
    if rows.iter().any(|r| !r.shown) {
        out +=
            "\nThe system did not tell when it showed a picture. These times end when the card was done.\n";
    }
    out
}

/// Pixels along one square of the mark, squares of it, and how many of them hold the number.
const SQUARE: usize = 8;
const BITS: usize = 16;
/// How large the mark is, in pixels.
pub const MARK: [usize; 2] = [(BITS + 3) * SQUARE, SQUARE];
/// Paint the number of a frame into the upper left corner, so that whoever sees the screen knows which frame it is.
/// White and black come first, then the number, then whether it has an odd number of ones.
pub fn mark(ctx: &egui::Context, frame: usize) {
    let side = SQUARE as f32 / ctx.pixels_per_point();
    let painter = ctx.debug_painter();
    for (k, on) in squares(frame).into_iter().enumerate() {
        let square = Rect::from_min_size(pos2(k as f32 * side, 0.0), vec2(side, side));
        painter.rect_filled(square, 0.0, if on { Color32::WHITE } else { Color32::BLACK });
    }
}
fn squares(frame: usize) -> [bool; BITS + 3] {
    let mut out = [false; BITS + 3];
    out[0] = true;
    (0..BITS).for_each(|k| out[2 + k] = frame >> k & 1 == 1);
    out[BITS + 2] = out[2..BITS + 2].iter().fold(false, |odd, on| odd ^ on);
    out
}
/// The number in a mark, from how bright (0 to 255) a pixel of it is. None if there is no mark or it is damaged.
pub fn read_mark(bright: impl Fn(usize, usize) -> u8) -> Option<usize> {
    let mut seen = [false; BITS + 3];
    for (k, on) in seen.iter_mut().enumerate() {
        *on = match bright(k * SQUARE + SQUARE / 2, SQUARE / 2) {
            0..64 => false,
            192.. => true,
            _ => return None,
        };
    }
    let frame = (0..BITS).map(|k| usize::from(seen[2 + k]) << k).sum();
    (squares(frame) == seen).then_some(frame)
}

/// What a hand does, for a program that has none: when to move next, in seconds, and where the pointer then is, in
/// points to the right of where the button was pressed. First a movement to warm up, then a pause, then what counts.
pub struct Moves {
    single: bool,
    left: usize,
    warm: usize,
    n: usize,
    dice: u64,
}
/// Moves to warm up. The size of the picture in motion finds its level meanwhile.
pub const WARM: usize = 190;
/// So many times more inputs in a movement than single ones: they follow each other at once, and some share a frame.
pub const MOVING: usize = 5;
impl Moves {
    pub fn new(single: bool, inputs: usize) -> Self {
        Self { single, left: if single { inputs } else { MOVING * inputs }, warm: WARM, n: 0, dice: 1 }
    }
    /// From 0 to 1, evenly. The same every time.
    fn roll(&mut self) -> f64 {
        self.dice = self.dice.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.dice >> 33) as f64 / (1u64 << 31) as f64
    }
}
impl Iterator for Moves {
    type Item = (f64, f64);
    fn next(&mut self) -> Option<(f64, f64)> {
        let roll = self.roll();
        self.n += 1;
        // To and fro over 200 points, 4 at a time, as a mouse tells it about 125 times a second.
        let sweep = |n: usize| (n % 100).abs_diff(50) as f64 * 4.0;
        let drag = (0.006 + 0.004 * roll, 200.0 - sweep(self.n));
        if self.warm > 0 {
            self.warm -= 1;
            return Some(drag);
        }
        self.left = self.left.checked_sub(1)?;
        Some(match (self.single, self.n == WARM + 1) {
            (_, true) => (1.0, drag.1),
            // At any moment between two refreshes.
            (true, _) => (0.25 + 0.2 * roll, if self.n.is_multiple_of(2) { 60.0 } else { 90.0 }),
            (false, _) => drag,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame every 10 ms: 1 ms until it may draw, 2 ms of work, 4 ms on the card, shown 8 ms later.
    fn frames(n: usize) -> Vec<Frame> {
        let t = |k: usize, ms: f64| (k as f64 * 10.0 + ms) * 1e-3;
        let each = |k| Frame {
            begun: t(k, 0.0),
            taken: t(k, 1.0),
            handed: t(k, 3.0),
            done: Some(t(k, 7.0)),
            shown: Some(t(k, 15.0)),
            moved: true,
            traced: true,
        };
        (0..n).map(each).collect()
    }
    #[test]
    fn the_parts_add_up() {
        let log = Log { inputs: vec![Input { at: 0.015, came: 0.017, frame: 2, x: 0.0 }], frames: frames(4) };
        let (lags, without) = log.lags();
        assert_eq!((lags.len(), without), (1, 0));
        // From 15 ms to 35 ms, by hand.
        assert!((lags[0].whole - 20.0).abs() < 1e-9);
        for (got, want) in lags[0].parts.into_iter().zip([2.0, 3.0, 1.0, 2.0, 4.0, 8.0]) {
            assert!((got - want).abs() < 1e-9, "{:?}", lags[0]);
        }
    }
    #[test]
    fn only_a_picture_that_has_it_in_counts() {
        let input = vec![Input { at: 0.0, came: 0.0, frame: 0, x: 0.0 }];
        let mut f = frames(4);
        // The card was behind, so the first frame still shows the old view. The next was never shown.
        f[0].traced = false;
        f[1].shown = None;
        assert!((Log { inputs: input.clone(), frames: f.clone() }.lags().0[0].whole - 35.0).abs() < 1e-9);
        // It changed nothing.
        f[0].moved = false;
        let (lags, without) = Log { inputs: input, frames: f }.lags();
        assert_eq!((lags.len(), without), (0, 1));
    }
    #[test]
    fn tells_the_first_of_a_movement() {
        let mut f = frames(40);
        f[10..30].iter_mut().for_each(|f| f.moved = false);
        let at = |k: usize| Input { at: k as f64 * 0.01, came: k as f64 * 0.01, frame: k, x: 0.0 };
        f[30].moved = true;
        let firsts: Vec<bool> =
            Log { inputs: vec![at(9), at(30), at(31)], frames: f }.lags().0.iter().map(|l| l.first).collect();
        assert_eq!(firsts, [false, true, false]);
    }
    #[test]
    fn without_a_screen_it_ends_at_the_card() {
        let mut f = frames(4);
        f.iter_mut().for_each(|f| f.shown = None);
        let log = Log { inputs: vec![Input { at: 0.015, came: 0.017, frame: 2, x: 0.0 }], frames: f };
        assert!(!log.screen() && (log.lags().0[0].whole - 12.0).abs() < 1e-9);
        let said = table(&[row("Board", false, false, &log.lags().0).unwrap()]);
        assert!(said.contains("not known") && said.contains("end when the card was done"), "{said}");
    }
    #[test]
    fn inputs_that_came_together_all_count() {
        let mut f = frames(4);
        f.iter_mut().for_each(|f| f.shown = None);
        let came = |came: f64, frame, x| Input { at: came, came, frame, x };
        // The second and third were handed over as one. Somebody else's mouse came in between.
        let inputs = vec![came(0.009, 1, 14.0), came(0.017, 2, 99.0), came(0.018, 2, 22.3)];
        let mut log = Log { inputs, frames: f };
        let sent = [(0.008, 14.0), (0.012, 18.0), (0.016, 22.0), (0.030, 18.0)];
        // Frame 1 was seen twice, frame 3 was overtaken.
        let seen = |at, mark| Sight { at, mark, of: 1 };
        log.join(
            &sent,
            &[seen(0.020, Some(1)), seen(0.022, None), seen(0.025, Some(1)), seen(0.036, Some(2))],
        );
        let got: Vec<_> = log.inputs.iter().map(|i| (i.at, i.frame)).collect();
        assert_eq!(got, [(0.008, 1), (0.012, 2), (0.016, 2)]);
        let shown: Vec<_> = log.frames.iter().map(|f| f.shown).collect();
        assert_eq!(shown, [None, Some(0.020), Some(0.036), None]);
        let whole: Vec<f64> = log.lags().0.iter().map(|l| (l.whole * 1e6).round() / 1e6).collect();
        assert_eq!(whole, [12.0, 24.0, 20.0]);
    }
    #[test]
    fn marks_that_cannot_be_read_are_counted() {
        let seen = |n: usize, bad: usize| -> Vec<Sight> {
            let one =
                |k| Sight { at: k as f64, mark: (k >= bad).then_some(k), of: 1 + u32::from(k % 50 == 7) };
            (0..n).map(one).collect()
        };
        let tally = |n, bad| Tally::of(&seen(n, bad), [0.0, 1e9]);
        let all = Tally { pictures: 200, marks_not_read: 2, more_than_one: 4, valid: true };
        assert_eq!(tally(200, 2), all);
        assert_eq!(tally(200, 3), Tally { marks_not_read: 3, valid: false, ..all });
        // The window was not there yet, or not any more.
        assert_eq!(
            Tally::of(&seen(200, 3), [3.0, 102.0]),
            Tally { pictures: 100, marks_not_read: 0, more_than_one: 2, valid: true }
        );
        assert!(!tally(0, 0).valid);
    }
    #[test]
    fn the_button_comes_up_once_and_nothing_follows() {
        let mut ups = 0;
        let mut hand = Hand::new();
        // Nothing was pressed, so there is nothing to let go of.
        hand.give(false, || Ok(())).unwrap();
        assert!(!hand.held());
        hand.give(true, || Ok(())).unwrap();
        assert!(hand.held());
        hand.stop("the window ended", || ups += 1);
        hand.stop("interrupted", || ups += 1);
        for down in [true, false] {
            let more = hand.give(down, || panic!("given after the end"));
            assert_eq!(more, Err("the window ended".into()));
        }
        assert_eq!((ups, hand.held()), (1, false));

        // After a normal end the button is up already.
        let mut hand = Hand::new();
        hand.give(true, || Ok(())).unwrap();
        hand.give(false, || Ok(())).unwrap();
        hand.stop("the window ended", || panic!("it was up"));

        // The system refused, before or after it had acted.
        for kinds in [&[true][..], &[true, false]] {
            let (mut hand, mut ups) = (Hand::new(), 0);
            let last = kinds.len() - 1;
            for (k, down) in kinds.iter().enumerate() {
                _ = hand.give(*down, || if k == last { Err("no".into()) } else { Ok(()) });
            }
            hand.stop("no", || ups += 1);
            assert_eq!(ups, 1);
        }
    }
    #[test]
    fn knows_when_to_let_go() {
        assert_eq!(halt(false, true, true), None);
        assert!(halt(true, true, true).unwrap().contains("ended"));
        assert!(halt(false, false, true).unwrap().contains("under the pointer"));
        assert!(halt(false, true, false).unwrap().contains("watched"));
        // A window that ended is not under the pointer either.
        assert_eq!(halt(true, false, false), halt(true, true, true));
    }
    #[test]
    fn hears_whether_the_times_are_the_screens() {
        let shown = |t: &dyn Fn(usize) -> f64| Log {
            inputs: vec![],
            frames: (0..100).map(|k| Frame { shown: Some(t(k)), ..Frame::default() }).collect(),
        };
        assert!(shown(&|k| (k + k / 7) as f64 / 60.0).off_beat(1e3 / 60.0) < 1e-6);
        assert!(shown(&|k| k as f64 * 0.0207).off_beat(1e3 / 60.0) > 3.9);
    }
    #[test]
    fn a_mark_is_read_as_it_was_painted() {
        for n in [0, 1, 2, 3, 1000, 40_000, 65_535] {
            let s = squares(n);
            let at = |x: usize, _: usize| if s[x / SQUARE] { 255 } else { 0 };
            assert_eq!(read_mark(at), Some(n));
            // One square wrong is noticed.
            for bad in 0..s.len() {
                assert_eq!(read_mark(|x, y| if x / SQUARE == bad { 255 - at(x, y) } else { at(x, y) }), None);
            }
        }
        assert_eq!(read_mark(|_, _| 128), None);
    }
    #[test]
    fn single_moves_are_apart_and_every_move_moves() {
        for single in [true, false] {
            let all: Vec<_> = Moves::new(single, 240).collect();
            assert_eq!(all.len(), WARM + 240 * if single { 1 } else { MOVING });
            assert!(all.windows(2).all(|w| (w[0].1 - w[1].1).abs() >= 4.0), "{single}");
            assert!(all.iter().all(|m| (0.0..=200.0).contains(&m.1)));
            if single {
                assert!(all[WARM..].iter().all(|m| m.0 >= 0.25));
            }
        }
    }
}
