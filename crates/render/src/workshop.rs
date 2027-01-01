//! Programs for the card, made in threads beside the window. A driver that sees one of them for the first time can take
//! a minute over it, and nothing else should have to wait for that.
// In a browser these are only ever used by the one thread there is.
#![cfg_attr(target_arch = "wasm32", expect(clippy::arc_with_non_send_sync))]
use crate::Gpu;
use std::{
    any::Any,
    collections::VecDeque,
    panic::{AssertUnwindSafe, catch_unwind},
    pin::pin,
    sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError},
    task::{Context, Poll, Waker},
    time::Instant,
};
use wgpu::{WasmNotSend, WasmNotSendSync};

/// How far the parts are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    Preparing {
        ready: usize,
        of: usize,
    },
    Ready,
    /// Which part it was, and what is wrong with it.
    Failed(String),
}

/// A part that a thread is still at work on, or that is there, or that never will be.
pub struct Soon<T>(Arc<OnceLock<Result<T, String>>>);
impl<T> Clone for Soon<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}
impl<T> Soon<T> {
    pub fn ready(&self) -> bool {
        matches!(self.0.get(), Some(Ok(_)))
    }
    /// Waits if it has to. Who must not wait asks [`Soon::ready`] first.
    ///
    /// # Panics
    /// If the part could not be made. Without it nothing can be drawn.
    pub fn wait(&self) -> &T {
        self.0.wait().as_ref().unwrap_or_else(|e| panic!("{e}"))
    }
}

/// Makes a part, or if nobody wants it any more only says so.
#[cfg(not(target_arch = "wasm32"))]
type Job = Box<dyn FnOnce(bool) -> Result<(), String> + Send>;
/// In a browser nothing that belongs to the card may go to another thread.
#[cfg(target_arch = "wasm32")]
type Job = Box<dyn FnOnce(bool) -> Result<(), String>>;
#[derive(Default)]
struct Board {
    waiting: VecDeque<Job>,
    threads: usize,
    ready: usize,
    of: usize,
    failed: Option<String>,
}
struct Shared {
    board: Mutex<Board>,
    changed: Condvar,
    /// Called whenever a part is ready or has failed.
    tell: Box<dyn Fn() + Send + Sync>,
    /// Threads at the same time.
    most: usize,
}
/// Takes parts to make and has several threads make them, the first ones first.
#[derive(Clone)]
pub struct Workshop(Arc<Shared>);
/// More threads than this only take memory from each other.
const MOST: usize = 8;

impl Workshop {
    pub fn new(tell: impl Fn() + Send + Sync + 'static) -> Self {
        Self::with(std::thread::available_parallelism().map_or(4, |n| n.get().clamp(2, MOST)), tell)
    }
    fn with(most: usize, tell: impl Fn() + Send + Sync + 'static) -> Self {
        let (board, changed) = (Mutex::default(), Condvar::new());
        Self(Arc::new(Shared { board, changed, tell: Box::new(tell), most }))
    }
    pub fn state(&self) -> State {
        let b = self.0.board();
        match &b.failed {
            Some(e) => State::Failed(e.clone()),
            None if b.ready == b.of => State::Ready,
            None => State::Preparing { ready: b.ready, of: b.of },
        }
    }
    /// Until every part is ready or one has failed.
    pub fn finish(&self) -> Result<(), String> {
        let mut b = self.0.board();
        while b.ready < b.of && b.failed.is_none() {
            b = self.0.changed.wait(b).unwrap_or_else(PoisonError::into_inner);
        }
        b.failed.clone().map_or(Ok(()), Err)
    }
    /// Have a program for the card made. `name` is for people.
    pub(crate) fn program<T: WasmNotSendSync + 'static>(
        &self,
        gpu: &Gpu,
        name: impl Into<String>,
        make: impl FnOnce(&Gpu) -> Result<T, String> + WasmNotSend + 'static,
    ) -> Soon<T> {
        let gpu = gpu.clone();
        self.make(name.into(), move || checked(&gpu, make)?)
    }
    fn make<T: WasmNotSendSync + 'static>(
        &self,
        name: String,
        make: impl FnOnce() -> Result<T, String> + WasmNotSend + 'static,
    ) -> Soon<T> {
        let soon = Soon(Arc::default());
        let to = soon.clone();
        let job: Job = Box::new(move |wanted| {
            // A browser has no such clock, and nobody there asks.
            let clock = log::log_enabled!(log::Level::Info).then(Instant::now);
            let made = if wanted {
                // Whatever goes wrong in there, somebody waits for an answer.
                #[cfg(feature = "slow-start")]
                hinder(&name);
                catch_unwind(AssertUnwindSafe(make)).unwrap_or_else(|e| Err(said(&*e)))
            } else {
                Err("Another part failed before it.".into())
            };
            let made = made.map_err(|e| format!("The part \"{name}\" could not be prepared. {e}"));
            let failed = made.as_ref().err().cloned();
            _ = to.0.set(made);
            if let Some(clock) = clock {
                let how = if failed.is_none() { "ready" } else { "failed" };
                log::info!("{name}: {how} after {:.2} s", clock.elapsed().as_secs_f64());
            }
            failed.map_or(Ok(()), Err)
        });
        let mut b = self.0.board();
        b.waiting.push_back(job);
        b.of += 1;
        if b.threads < self.0.most {
            if self.0.clone().begin() {
                b.threads += 1;
            } else if b.threads == 0 {
                // There is nobody else to do it.
                b.threads = 1;
                drop(b);
                self.0.work();
            }
        }
        soon
    }
}
impl Shared {
    fn board(&self) -> MutexGuard<'_, Board> {
        self.board.lock().unwrap_or_else(PoisonError::into_inner)
    }
    /// One more thread that makes parts. Nobody waits for it, so the program can end at any time.
    #[cfg(not(target_arch = "wasm32"))]
    fn begin(self: Arc<Self>) -> bool {
        std::thread::Builder::new().name("programs".into()).spawn(move || self.work()).is_ok()
    }
    /// A browser has none.
    #[cfg(target_arch = "wasm32")]
    fn begin(self: Arc<Self>) -> bool {
        false
    }
    /// Make parts until none are left.
    fn work(&self) {
        let mut b = self.board();
        while let Some(job) = b.waiting.pop_front() {
            let wanted = b.failed.is_none();
            drop(b);
            let made = job(wanted);
            b = self.board();
            match made {
                Ok(()) => b.ready += 1,
                Err(e) => _ = b.failed.get_or_insert(e),
            }
            drop(b);
            self.changed.notify_all();
            (self.tell)();
            b = self.board();
        }
        b.threads -= 1;
    }
}
/// Some seconds of nothing, other ones for every part.
#[cfg(feature = "slow-start")]
fn hinder(name: &str) {
    let slow = std::env::var("GNOSTIC_SLOW").ok().and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);
    std::thread::sleep(std::time::Duration::from_secs_f64(slow * (1 + name.len() % 5) as f64));
}
/// As long again as `GNOSTIC_CARD` says in seconds for each of the two steps in which the graphics card is opened. It
/// cannot be opened at all if `GNOSTIC_BREAK` is `card`.
#[cfg(feature = "slow-start")]
pub fn slow_card() -> Result<(), String> {
    let slow = std::env::var("GNOSTIC_CARD").ok().and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);
    std::thread::sleep(std::time::Duration::from_secs_f64(slow));
    let broken = std::env::var("GNOSTIC_BREAK").is_ok_and(|b| b == "card");
    if broken { Err("No usable GPU: GNOSTIC_BREAK asked for that".into()) } else { Ok(()) }
}
/// What `make` made, or in words what the card or its driver has against it.
fn checked<T>(gpu: &Gpu, make: impl FnOnce(&Gpu) -> T) -> Result<T, String> {
    use wgpu::ErrorFilter::{Internal, OutOfMemory, Validation};
    let scopes = [OutOfMemory, Internal, Validation].map(|f| gpu.device.push_error_scope(f));
    let made = make(gpu);
    let mut wrong = None;
    for s in scopes.into_iter().rev() {
        wrong = at_once(s.pop()).flatten().map(|e| e.to_string()).or(wrong);
    }
    wrong.map_or(Ok(made), Err)
}
/// The answer of something that waits for nobody.
fn at_once<T>(f: impl Future<Output = T>) -> Option<T> {
    match pin!(f).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(x) => Some(x),
        Poll::Pending => None,
    }
}
/// What a panic had to say.
fn said(e: &(dyn Any + Send)) -> String {
    let text = e.downcast_ref::<String>().map(String::as_str).or_else(|| e.downcast_ref::<&str>().copied());
    text.unwrap_or("The driver gave no reason.").into()
}

/// A shader. The first thread that needs it reads it, and the others get the same answer.
pub(crate) struct Text {
    label: &'static str,
    text: &'static str,
    module: OnceLock<Result<wgpu::ShaderModule, String>>,
}
impl Text {
    pub fn new(label: &'static str, text: &'static str) -> Arc<Self> {
        #[cfg(feature = "slow-start")]
        if std::env::var("GNOSTIC_BREAK").is_ok_and(|b| b == label) {
            let text = format!("{text}\nfn mistake() -> f32 {{ return nowhere; }}").leak();
            return Arc::new(Self { label, text, module: OnceLock::new() });
        }
        Arc::new(Self { label, text, module: OnceLock::new() })
    }
    pub fn module(&self, gpu: &Gpu) -> Result<&wgpu::ShaderModule, String> {
        let read = |gpu: &Gpu| {
            gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(self.label),
                source: wgpu::ShaderSource::Wgsl(self.text.into()),
            })
        };
        self.module.get_or_init(|| checked(gpu, read)).as_ref().map_err(Clone::clone)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        sync::{
            atomic::{AtomicUsize, Ordering::Relaxed},
            mpsc,
        },
        time::Duration,
    };

    /// Until a state is reached. A test that would wait for ever fails instead.
    fn until(w: &Workshop, want: &State) {
        let clock = Instant::now();
        while w.state() != *want {
            assert!(clock.elapsed() < Duration::from_secs(20), "{:?} instead of {want:?}", w.state());
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    #[test]
    fn counts_the_parts_that_are_ready() {
        let told = Arc::new(AtomicUsize::new(0));
        let count = told.clone();
        let w = Workshop::with(2, move || _ = count.fetch_add(1, Relaxed));
        assert_eq!(w.state(), State::Ready);
        let (go, wait) = mpsc::channel::<()>();
        let slow = w.make("slow".into(), move || wait.recv().map(|()| 7).map_err(|e| e.to_string()));
        let quick = [1, 2].map(|k| w.make("quick".into(), move || Ok(k)));
        // The slow one holds up nobody else.
        until(&w, &State::Preparing { ready: 2, of: 3 });
        assert!(!slow.ready() && quick.iter().all(Soon::ready));
        assert_eq!(quick.map(|q| *q.wait()), [1, 2]);
        go.send(()).unwrap();
        assert_eq!((w.finish(), *slow.wait(), w.state()), (Ok(()), 7, State::Ready));
        // Something new to make, later on.
        assert_eq!(*w.make("late".into(), || Ok(3)).wait(), 3);
        until(&w, &State::Ready);
        // It counts a part first and tells of it a moment later.
        let clock = Instant::now();
        while told.load(Relaxed) < 4 && clock.elapsed() < Duration::from_secs(20) {
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(told.load(Relaxed), 4);
    }
    #[test]
    fn makes_several_parts_at_once() {
        // Each waits for the other, so one after the other they would never end.
        let both = Arc::new(std::sync::Barrier::new(2));
        let w = Workshop::with(2, || ());
        for _ in 0..2 {
            let both = both.clone();
            w.make("half".into(), move || Ok(_ = both.wait()));
        }
        until(&w, &State::Ready);
    }
    #[test]
    fn says_what_failed_and_stops() {
        let w = Workshop::with(1, || ());
        let bad = w.make("light".into(), || Err::<u8, _>("The driver ran out of memory.".into()));
        let after = w.make("outline".into(), || Ok(1));
        let text = "The part \"light\" could not be prepared. The driver ran out of memory.";
        assert_eq!(w.finish(), Err(text.into()));
        until(&w, &State::Failed(text.into()));
        // Nobody waits for ever for a part that will not come.
        let panics = catch_unwind(AssertUnwindSafe(|| *after.wait()));
        assert!(!bad.ready() && panics.is_err() && !after.ready());
    }
    /// A card that checks what it is given and does nothing with it.
    fn idle() -> Gpu {
        let mut d = wgpu::InstanceDescriptor::new_without_display_handle();
        d.backends = wgpu::Backends::NOOP;
        d.backend_options.noop.enable = true;
        let instance = wgpu::Instance::new(d);
        let gpu = at_once(Gpu::open_full(&instance, None));
        gpu.expect("no waiting").expect("a card that does nothing")
    }
    fn program(
        w: &Workshop,
        gpu: &Gpu,
        text: &Arc<Text>,
        entry: &'static str,
    ) -> Soon<wgpu::ComputePipeline> {
        let text = text.clone();
        w.program(gpu, entry, move |gpu| {
            Ok(gpu.device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: None,
                module: text.module(gpu)?,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            }))
        })
    }
    #[test]
    fn a_shader_that_does_not_compile_ends_in_a_message() {
        let gpu = idle();
        let good = "@compute @workgroup_size(1) fn paint() {}";
        let w = Workshop::with(2, || ());
        let there = program(&w, &gpu, &Text::new("good", good), "paint");
        assert_eq!((w.finish(), there.ready()), (Ok(()), true));
        // What the shader's text has wrong, and where.
        let text = Text::new("bad", "@compute @workgroup_size(1)\nfn paint() { let x = nowhere; }");
        for entry in ["paint", "names"] {
            program(&w, &gpu, &text, entry);
        }
        let said = w.finish().expect_err("a shader with a mistake");
        assert!(
            said.contains("could not be prepared") && said.contains("nowhere") && said.contains("2:"),
            "{said}"
        );
        // A program that is not in it.
        let w = Workshop::with(2, || ());
        program(&w, &gpu, &Text::new("good", good), "light");
        let said = w.finish().expect_err("no such program");
        assert!(said.starts_with("The part \"light\" could not be prepared."), "{said}");
    }
    #[test]
    fn survives_a_panic() {
        let w = Workshop::with(1, || ());
        w.make::<u8>("light".into(), || panic!("lost the card"));
        assert_eq!(w.finish(), Err("The part \"light\" could not be prepared. lost the card".into()));
    }
}
