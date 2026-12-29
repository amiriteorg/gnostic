//! Hands for a program: the same presses, drags and turns of the wheel that a person makes, on a desk in a window or
//! without one.
use super::{Desk, film::Shown, paint::Painter, ui::Controls};
use egui::{Event, PointerButton, Pos2, pos2, vec2};
use gnostic_reference::Camera;
use std::path::Path;

pub type Done<T = ()> = Result<T, String>;

pub trait Hands {
    /// One frame. A window goes by its own clock and takes no notice of `dt`.
    fn frame(&mut self, dt: f64, events: Vec<Event>) -> Done<Shown>;
    fn desk(&mut self) -> &mut Desk;
    fn controls(&mut self) -> &mut Controls;
    fn painter(&mut self) -> &mut Painter;
    /// Physical pixels, and how many make a point.
    fn size(&self) -> ([u32; 2], f32);
    fn resize(&mut self, size: [u32; 2]) -> Done;
    /// Three bytes for every pixel of the last frame.
    fn picture(&mut self) -> Done<Vec<u8>>;

    fn step(&mut self, events: Vec<Event>) -> Done<Shown> {
        self.frame(1.0 / 60.0, events)
    }
    /// Let flights end, bricks arrive and samples pile up.
    fn settle(&mut self, samples: u32) -> Done {
        while self.desk().flying() {
            self.frame(1.0 / 30.0, vec![])?;
        }
        for _ in 0..4000 {
            let out = self.frame(1.0 / 240.0, vec![])?;
            if self.painter().samples() >= samples && self.desk().bricks.pending() == 0 || !out.busy {
                break;
            }
        }
        Ok(())
    }
    /// Frames until `done` says so, for at most `seconds` of the desk's time.
    fn until(&mut self, seconds: f64, done: &mut dyn FnMut(&mut Desk) -> bool) -> Done<bool> {
        let clock = std::time::Instant::now();
        let mut gone = 0.0;
        while !done(self.desk()) {
            if gone > seconds && clock.elapsed().as_secs_f64() > seconds {
                return Ok(false);
            }
            self.step(vec![])?;
            gone += 1.0 / 60.0;
        }
        Ok(true)
    }
    fn button(&mut self, at: Pos2, button: PointerButton, down: bool) -> Done {
        let e = Event::PointerButton { pos: at, button, pressed: down, modifiers: Default::default() };
        self.step(vec![e]).map(|_| ())
    }
    fn click(&mut self, at: [f32; 2]) -> Done {
        let at = pos2(at[0], at[1]);
        // Long enough after the last one to be a click of its own.
        let clock = std::time::Instant::now();
        self.frame(0.5, vec![Event::PointerMoved(at)])?;
        while self.live() && clock.elapsed().as_secs_f64() < 0.35 {
            self.step(vec![])?;
        }
        self.button(at, PointerButton::Primary, true)?;
        self.button(at, PointerButton::Primary, false)?;
        self.step(vec![]).map(|_| ())
    }
    /// Whether real seconds pass between frames.
    fn live(&self) -> bool;
    fn place(&mut self, text: &str) -> Done<egui::Rect> {
        self.step(vec![])?;
        let all = &self.controls().places;
        let same = all.iter().find(|p| p.0 == text);
        same.or_else(|| all.iter().find(|p| p.0.starts_with(text))).map(|p| p.1).ok_or_else(|| {
            let all: Vec<_> = all.iter().map(|p| p.0.as_str()).collect();
            format!("no control says '{text}'; there are {}", all.join(", "))
        })
    }
    /// Press the control with this text.
    fn press(&mut self, text: &str) -> Done {
        let at = self.place(text)?.center();
        self.click([at.x, at.y])
    }
    fn drag(&mut self, from: [f32; 2], by: [f32; 2], button: PointerButton) -> Done {
        let a = pos2(from[0], from[1]);
        self.frame(0.5, vec![Event::PointerMoved(a)])?;
        self.button(a, button, true)?;
        for k in 1..=12 {
            self.step(vec![Event::PointerMoved(a + vec2(by[0], by[1]) * (k as f32 / 12.0))])?;
        }
        self.button(a + vec2(by[0], by[1]), button, false)?;
        self.step(vec![]).map(|_| ())
    }
    /// Turn the wheel over a place by `points` in small steps. Up goes in.
    fn scroll(&mut self, at: [f32; 2], points: f32) -> Done {
        self.step(vec![Event::PointerMoved(pos2(at[0], at[1]))])?;
        let n = (points.abs() / 60.0).ceil().max(1.0);
        for _ in 0..n as u32 {
            self.step(vec![Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0.0, points / n),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                modifiers: Default::default(),
            }])?;
        }
        // The wheel is smoothed over a few frames.
        for _ in 0..20 {
            self.step(vec![])?;
        }
        Ok(())
    }
    fn key(&mut self, key: egui::Key) -> Done {
        for pressed in [true, false] {
            let modifiers = Default::default();
            self.step(vec![Event::Key { key, physical_key: None, pressed, repeat: false, modifiers }])?;
        }
        Ok(())
    }
    /// Where a point of the assembly is in the window, in points.
    fn spot(&mut self, at: [f64; 3]) -> [f32; 2] {
        let (size, ratio) = self.size();
        let p = seen(&self.desk().camera(), at);
        [0, 1].map(|k| ((0.5 + 0.5 * p[k] * [1.0, -1.0][k]) * size[k] as f64) as f32 / ratio)
    }
    fn save(&mut self, path: &Path) -> Done {
        let ([w, h], _) = self.size();
        gnostic_render::png(path, w as usize, h as usize, &self.picture()?)
    }
}
/// Where the eye sees a point, from -1 to 1 right and up.
pub fn seen(c: &Camera, at: [f64; 3]) -> [f64; 2] {
    use gnostic_frames::{dot, sub};
    let to = sub(at, c.eye);
    // The camera's axes are as long as the picture is wide.
    let deep = dot(to, c.into) / dot(c.into, c.into);
    [c.right, c.up].map(|a| dot(to, a) / dot(a, a) / deep)
}
