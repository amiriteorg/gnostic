//! The desk in a window.
use super::{
    Desk,
    film::{self, Shown},
    hands::{Done, Hands},
    paint::{self, Painter},
    ui::{self, Ask, Controls},
};
use crate::{mark, style};
use gnostic_reference::Camera;
use gnostic_render::{Gpu, State};
use std::{
    mem::ManuallyDrop,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    dpi::{PhysicalSize, Size},
    event::{StartCause, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
    platform::pump_events::{EventLoopExtPumpEvents, PumpStatus},
    window::{Window, WindowId},
};

/// What one frame in the window took, in milliseconds.
#[derive(Clone, Copy, Debug)]
pub struct Beat {
    /// Since the frame before was handed to the screen.
    pub between: f64,
    /// Of this program's own time, without waiting for the screen.
    pub work: f64,
    /// Pixels traced for this frame.
    pub drawn: [u32; 2],
}
/// What happens in the window, for somebody who measures how soon it answers. Told on the window's thread.
pub enum Moment<'a> {
    /// The desk is in the window.
    There { window: &'a Window, ctx: &'a egui::Context, painter: &'a Painter },
    /// The system brought an event.
    Came(&'a WindowEvent),
    /// A frame begins. It may have to wait until the screen gives a picture back.
    Begun,
    /// Whatever came until now is in this frame.
    Taken,
    /// It was handed over to be shown. `moved` says that its view is not the one of the frame before.
    Handed { moved: bool, painter: &'a Painter },
}
pub type Watch = Box<dyn FnMut(Moment)>;
/// How the window is opened.
#[derive(Default)]
pub struct How {
    /// A program has its hands on it: its frames are counted and can be copied.
    pub operated: bool,
    /// Show pictures as fast as they come instead of with the screen, to see how long they really take.
    pub free: bool,
    /// The keyboard stays where it is.
    pub aside: bool,
    pub watch: Option<Watch>,
}
/// A picture to draw on that the screen has given back, and since when.
type Free = (wgpu::SurfaceTexture, Instant);
/// The window and what is drawn on in it.
/// The surface and the painter are never given back. A driver may still be translating the light shaders, the first or a
/// faster version of them, and giving the card back waits until that is done, a minute and more. The program ends right
/// after its window, and the system tidies up.
struct Sheet {
    surface: ManuallyDrop<wgpu::Surface<'static>>,
    config: wgpu::SurfaceConfiguration,
    window: Arc<Window>,
    /// What the next frame is drawn on, once the screen has given it back, and when that was.
    free: Option<Free>,
}
impl Drop for Sheet {
    /// Out of sight first, whatever is still to be put away.
    fn drop(&mut self) {
        self.window.set_visible(false);
        std::mem::forget(self.free.take());
    }
}
impl Sheet {
    fn new(
        window: Arc<Window>,
        surface: ManuallyDrop<wgpu::Surface<'static>>,
        config: wgpu::SurfaceConfiguration,
    ) -> Self {
        Self { surface, config, window, free: None }
    }
    /// The next frame, as large as the window is now. None if nobody could see it, and when to try again.
    fn next(&mut self, gpu: &Gpu) -> Result<Free, Option<Duration>> {
        use wgpu::CurrentSurfaceTexture as Now;
        let size = self.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return Err(None);
        }
        if (self.config.width, self.config.height) != (size.width, size.height) {
            (self.config.width, self.config.height) = (size.width, size.height);
            // Too small or too large by now, and nothing may be left of it when the size changes.
            self.free = None;
            self.surface.configure(&gpu.device, &self.config);
        }
        if let Some(t) = self.free.take() {
            return Ok(t);
        }
        match self.surface.get_current_texture() {
            Now::Success(t) | Now::Suboptimal(t) => Ok((t, Instant::now())),
            Now::Outdated | Now::Lost => {
                self.surface.configure(&gpu.device, &self.config);
                self.window.request_redraw();
                Err(None)
            }
            // Look again later instead of spinning.
            Now::Timeout | Now::Occluded | Now::Validation => Err(Some(Duration::from_millis(200))),
        }
    }
    fn size(&self) -> [u32; 2] {
        [self.config.width, self.config.height]
    }
}
struct Graphics {
    sheet: Sheet,
    painter: ManuallyDrop<Painter>,
}
pub struct Shell {
    desk: Desk,
    controls: Controls,
    ctx: egui::Context,
    window: Option<Arc<Window>>,
    input: Option<egui_winit::State>,
    graphics: Option<Graphics>,
    last: Option<Instant>,
    /// Asked for, in points or in pixels.
    size: Size,
    failed: Option<String>,
    how: How,
    /// The view of the last frame, if somebody watches.
    seen: Option<Camera>,
    /// Of the program that operates it, and what came of the last frame.
    events: Vec<egui::Event>,
    shown: Option<Shown>,
    pub beats: Vec<Beat>,
    /// Copy the next frame before it goes to the screen.
    copy: bool,
    copied: Option<Vec<u8>>,
}

impl Shell {
    /// Go on in a window that is there.
    fn new(
        (window, sheet, ctx, input): (Arc<Window>, Sheet, egui::Context, egui_winit::State),
        (desk, mut painter): Ready,
        size: Size,
        mut how: How,
    ) -> Self {
        let rate = window.current_monitor().and_then(|m| m.refresh_rate_millihertz());
        // Nobody sees more than 120 pictures a second, and nobody should wait longer than 60 give.
        painter.refresh = rate.map_or(16.7, |r| 1e6 / r as f32).clamp(8.3, 16.7);
        painter.screen = Some(rate.map_or(16.7, |r| 1e6 / r as f32).max(painter.refresh));
        window.request_redraw();
        if let Some(w) = &mut how.watch {
            w(Moment::There { window: &window, ctx: &ctx, painter: &painter });
        }
        Self {
            desk,
            controls: Controls::default(),
            ctx,
            window: Some(window),
            input: Some(input),
            graphics: Some(Graphics { sheet, painter }),
            last: None,
            size,
            failed: None,
            how,
            seen: None,
            events: vec![],
            shown: None,
            beats: vec![],
            copy: false,
            copied: None,
        }
    }
    /// The whole program, from its window to the end. `read` runs beside the window that opens.
    pub fn run(read: impl FnOnce() -> Done<Desk> + Send + 'static, size: Size, how: How) -> Done {
        let events = EventLoop::new().map_err(|e| format!("no event loop: {e}"))?;
        let mut all = Opening::new(&events, read, size, how);
        events.run_app(&mut all).map_err(|e| e.to_string())?;
        if let Some(State::Failed(e)) = all.shell.as_ref().and_then(Shell::state) {
            return Err(e);
        }
        all.failed.map_or(Ok(()), Err)
    }
    /// How far the programs for the graphics card are. None without a window.
    pub fn state(&self) -> Option<State> {
        self.graphics.as_ref().map(|g| g.painter.state())
    }
    /// Milliseconds between two refreshes of the screen the window is on.
    pub fn refresh(&self) -> Option<f64> {
        let m = self.window.as_ref()?.current_monitor()?;
        m.refresh_rate_millihertz().map(|r| 1e6 / r as f64)
    }
    fn frame(&mut self, event_loop: &ActiveEventLoop) {
        let (Some(window), Some(g), Some(input)) = (self.window.clone(), &mut self.graphics, &mut self.input)
        else {
            return;
        };
        // The window hears nothing while it waits for the screen. So a frame first waits until there is something to draw
        // on, then lets in what was done meanwhile, and only then draws. Otherwise that would have to wait for the next.
        let waits = g.sheet.free.is_none();
        if let (Some(w), true) = (&mut self.how.watch, waits) {
            w(Moment::Begun);
        }
        // The time from frame to frame is the beat of the screen, whatever was let in meanwhile.
        let (target, now) = match g.sheet.next(&g.painter.gpu) {
            Ok(t) if waits => {
                g.sheet.free = Some(t);
                return window.request_redraw();
            }
            Ok(t) => t,
            Err(Some(d)) => {
                return event_loop.set_control_flow(ControlFlow::WaitUntil(Instant::now() + d));
            }
            Err(None) => return,
        };
        let gone = self.last.map_or(0.0, |t| (now - t).as_secs_f64());
        g.painter.gap = self.last.map(|_| gone as f32 * 1e3);
        // After an idle spell the first frame starts a motion, it does not skip ahead in it.
        let dt = gone.min(0.05);
        let mut raw = input.take_egui_input(&window);
        raw.events.append(&mut self.events);
        raw.focused |= self.how.operated;
        if let Some(w) = &mut self.how.watch {
            w(Moment::Taken);
        }
        let view = target.texture.create_view(&Default::default());
        let extent = g.sheet.size();
        let ratio = egui_winit::pixels_per_point(&self.ctx, &window);
        let out = film::frame(
            &self.ctx,
            raw,
            &mut self.desk,
            &mut self.controls,
            &mut g.painter,
            &view,
            extent,
            dt,
        );
        input.handle_platform_output(&window, out.platform.clone());
        if std::mem::take(&mut self.copy) {
            self.copied = film::pixels(&g.painter.gpu, &target.texture).ok();
        }
        let work = now.elapsed().as_secs_f64() * 1e3;
        g.painter.gpu.queue.present(target);
        if let Some(w) = &mut self.how.watch {
            let seen = Some(self.desk.camera());
            let moved = std::mem::replace(&mut self.seen, seen) != seen;
            w(Moment::Handed { moved, painter: &g.painter });
        }
        if self.how.operated {
            self.beats.push(Beat { between: gone * 1e3, work, drawn: g.painter.drawn });
        }
        for ask in std::mem::take(&mut self.controls.asks) {
            let Ask::Export = ask;
            let folder = film::exports(&self.desk);
            let made = film::export(
                &self.ctx,
                &mut self.desk,
                &mut self.controls,
                &mut g.painter,
                (extent, ratio),
                g.sheet.config.format,
                &folder,
            );
            self.controls.said = Some(made);
            window.request_redraw();
        }
        let busy = out.busy;
        self.last = busy.then_some(now);
        if busy {
            window.request_redraw();
            event_loop.set_control_flow(ControlFlow::Wait);
        } else {
            let later = now.checked_add(out.wait);
            event_loop.set_control_flow(later.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
        }
        self.shown = Some(out);
    }
}
/// So long the window may wait for its first picture without a word.
const SOON: Duration = Duration::from_millis(150);
impl ApplicationHandler for Shell {
    /// There is a window already.
    fn resumed(&mut self, _: &ActiveEventLoop) {}
    /// One more part is ready.
    fn user_event(&mut self, _: &ActiveEventLoop, (): ()) {
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }
    fn new_events(&mut self, _: &ActiveEventLoop, cause: StartCause) {
        if let (StartCause::ResumeTimeReached { .. }, Some(w)) = (cause, &self.window) {
            w.request_redraw();
        }
    }
    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let (Some(window), Some(input)) = (&self.window, &mut self.input) else { return };
        if let Some(w) = &mut self.how.watch {
            w(Moment::Came(&event));
        }
        match &event {
            WindowEvent::RedrawRequested => self.frame(event_loop),
            WindowEvent::CloseRequested => event_loop.exit(),
            _ => {
                let resized = matches!(event, WindowEvent::Resized(_));
                if input.on_window_event(window, &event).repaint || resized {
                    window.request_redraw();
                }
            }
        }
    }
}

/// Wakes the window from any thread.
fn rouse(wake: &EventLoopProxy<()>) -> impl Fn() + Send + Sync + 'static {
    let wake = wake.clone();
    move || _ = wake.send_event(())
}
/// Do something slow beside the window, and wake it when that is done. `wrong` is what to say if it breaks down.
fn beside<T: Send + 'static>(
    wake: impl Fn() + Send + 'static,
    wrong: &'static str,
    make: impl FnOnce() -> Done<T> + Send + 'static,
) -> Beside<T> {
    let (tell, made) = mpsc::channel();
    std::thread::spawn(move || {
        let made = catch_unwind(AssertUnwindSafe(make)).unwrap_or_else(|_| Err(wrong.into()));
        match tell.send(made) {
            Ok(()) => wake(),
            // The window was closed meanwhile. What there is of the card is not given back; see `Sheet`.
            Err(left) => std::mem::forget(left),
        }
    });
    Beside(made)
}
struct Beside<T>(mpsc::Receiver<Done<T>>);
impl<T> Beside<T> {
    fn done(&self) -> Option<Done<T>> {
        self.0.try_recv().ok()
    }
}
/// Whether the size of what is drawn on is first set by the window's own thread too. One driver on Windows takes a quarter
/// of a second for that, and the window hears nothing meanwhile. On the Mac it takes 0.2 ms, and there it changes a layer
/// of the window: what another thread changes in one is only sure to be seen once that thread hands it over itself.
const OWN: bool = cfg!(target_os = "macos");
/// The card as it comes from the thread that opens it, with what draws in the window.
struct Opened {
    gpu: Gpu,
    surface: ManuallyDrop<wgpu::Surface<'static>>,
    config: wgpu::SurfaceConfiguration,
    panels: egui_wgpu::Renderer,
}
impl Opened {
    fn new(
        instance: &wgpu::Instance,
        surface: wgpu::Surface<'static>,
        size: PhysicalSize<u32>,
        (operated, free): (bool, bool),
    ) -> Done<Self> {
        // Not given back on any way out of here either.
        let surface = ManuallyDrop::new(surface);
        #[cfg(feature = "slow-start")]
        gnostic_render::slow_card()?;
        let gpu = pollster::block_on(Gpu::open_full(instance, Some(&surface)))?;
        let mut config = surface
            .get_default_config(&gpu.adapter, size.width.max(1), size.height.max(1))
            .ok_or("this graphics card cannot draw to this window")?;
        // The shaders and egui write encoded values, so the surface must not encode them again.
        let formats = surface.get_capabilities(&gpu.adapter).formats;
        config.format = formats.into_iter().find(|f| !f.is_srgb()).unwrap_or(config.format);
        config.usage |= wgpu::TextureUsages::RENDER_ATTACHMENT;
        if operated {
            config.usage |= wgpu::TextureUsages::COPY_SRC;
        }
        config.present_mode =
            if free { wgpu::PresentMode::AutoNoVsync } else { wgpu::PresentMode::AutoVsync };
        if !OWN {
            surface.configure(&gpu.device, &config);
        }
        let panels = paint::panels(&gpu, config.format);
        Ok(Self { gpu, surface, config, panels })
    }
}
/// How far the card is.
enum Card {
    /// The system looks for its drivers.
    Sought(Beside<wgpu::Instance>),
    /// The driver opens the card.
    Opening(Beside<Opened>),
    There(Box<Sheet>, Gpu),
}
/// The desk and what draws it.
type Ready = (Desk, ManuallyDrop<Painter>);
const TITLE: &str = "Gnostic";
const NO_CARD: &str = "the graphics card could not be opened";
const NO_RUN: &str = "the run could not be read";
const NO_DESK: &str = "the run could not be brought to the graphics card";

/// The window before there is a desk to show in it: it answers from its first moment and says what it waits for.
/// Whatever takes long is done beside it. What it draws on is made by its own thread, because on Windows no other gets
/// its handle and on the Mac no other may touch it.
struct Front {
    window: Arc<Window>,
    card: Card,
    ctx: egui::Context,
    input: egui_winit::State,
    /// Draws the text, until the desk goes on with it and with the letters that it has.
    panels: Option<egui_wgpu::Renderer>,
    /// Since when it is there, and when to say something if nothing else happens.
    began: Instant,
    again: Option<Instant>,
    /// The run once it is read, then on its way to the card, then ready to be drawn and since when.
    desk: Option<Desk>,
    making: Option<Beside<Ready>>,
    next: Option<(Ready, Instant)>,
}
impl Front {
    fn new(event_loop: &ActiveEventLoop, wake: &EventLoopProxy<()>, size: Size, aside: bool) -> Done<Self> {
        let look = Window::default_attributes().with_title(TITLE).with_active(!aside);
        let look = mark::sign(look.with_inner_size(size));
        let window =
            Arc::new(event_loop.create_window(look).map_err(|e| format!("no window could be opened: {e}"))?);
        #[cfg(target_os = "macos")]
        mark::dock();
        let began = Instant::now();
        let handle = Box::new(event_loop.owned_display_handle());
        let card = Card::Sought(beside(rouse(wake), NO_CARD, move || {
            #[cfg(feature = "slow-start")]
            gnostic_render::slow_card()?;
            Ok(wgpu::Instance::new(wgpu::InstanceDescriptor::new_with_display_handle(handle)))
        }));
        let ctx = egui::Context::default();
        style::apply(&ctx);
        let ratio = Some(window.scale_factor() as f32);
        let input = egui_winit::State::new(ctx.clone(), egui::ViewportId::ROOT, &*window, ratio, None, None);
        let again = Some(began + SOON);
        let (panels, desk, making, next) = (None, None, None, None);
        Ok(Self { window, card, ctx, input, panels, began, again, desk, making, next })
    }
    /// One step further with the card, if there is one to take.
    fn card(&mut self, wake: &EventLoopProxy<()>, how: (bool, bool)) -> Done {
        match &self.card {
            Card::There(..) => {}
            Card::Sought(made) => {
                let Some(instance) = made.done() else { return Ok(()) };
                let instance = instance?;
                let surface = instance.create_surface(self.window.clone()).map_err(|e| e.to_string())?;
                let size = self.window.inner_size();
                let open = move || Opened::new(&instance, surface, size, how);
                self.card = Card::Opening(beside(rouse(wake), NO_CARD, open));
            }
            Card::Opening(made) => {
                let Some(opened) = made.done() else { return Ok(()) };
                let Opened { gpu, surface, mut config, panels } = opened?;
                let size = self.window.inner_size();
                let size = (size.width.max(1), size.height.max(1));
                if OWN || (config.width, config.height) != size {
                    (config.width, config.height) = size;
                    surface.configure(&gpu.device, &config);
                }
                self.input.set_max_texture_side(gpu.device.limits().max_texture_dimension_2d as usize);
                self.panels = Some(panels);
                self.card = Card::There(Box::new(Sheet::new(self.window.clone(), surface, config)), gpu);
                self.window.set_title(TITLE);
                self.window.request_redraw();
            }
        }
        Ok(())
    }
    /// Usually everything is there at once, and nothing has to be said about it. Without a card only the system can
    /// write, in the title.
    fn speak(&self) {
        match self.card {
            Card::There(..) => self.window.request_redraw(),
            _ => self.window.set_title("Gnostic: opening the graphics card"),
        }
    }
    fn frame(&mut self) {
        let (Card::There(sheet, gpu), Some(panels)) = (&mut self.card, &mut self.panels) else { return };
        let target = match sheet.next(gpu) {
            Ok((t, _)) => t,
            Err(d) => return self.again = d.map(|d| Instant::now() + d),
        };
        let raw = self.input.take_egui_input(&self.window);
        let says = self.began.elapsed() >= SOON;
        let out = self.ctx.run_ui(raw, |ui| {
            if says {
                ui::reads(ui);
            }
        });
        self.input.handle_platform_output(&self.window, out.platform_output);
        let jobs = self.ctx.tessellate(out.shapes, out.pixels_per_point);
        for (id, parts) in &out.textures_delta.set {
            for part in parts {
                panels.update_texture(&gpu.device, &gpu.queue, *id, part);
            }
        }
        let view = target.texture.create_view(&Default::default());
        paint::alone(gpu, panels, &view, sheet.size(), out.pixels_per_point, &jobs);
        out.textures_delta.free.iter().for_each(|id| panels.free_texture(id));
        gpu.queue.present(target);
    }
    /// When to look again whether it goes on.
    fn until(&self) -> ControlFlow {
        let over = self.next.as_ref().map(|n| n.1 + SOON);
        self.again.into_iter().chain(over).min().map_or(ControlFlow::Wait, ControlFlow::WaitUntil)
    }
}
/// The program until there is a run to show. The run is read by a thread of its own beside the window that opens.
struct Opening {
    clock: Instant,
    /// Wakes the window from a thread.
    wake: EventLoopProxy<()>,
    size: Size,
    how: How,
    read: Beside<Desk>,
    /// Since when there is a window.
    shown: Option<Instant>,
    front: Option<Front>,
    shell: Option<Shell>,
    failed: Option<String>,
}
impl Opening {
    fn new(
        events: &EventLoop<()>,
        read: impl FnOnce() -> Done<Desk> + Send + 'static,
        size: Size,
        how: How,
    ) -> Self {
        let (clock, wake) = (Instant::now(), events.create_proxy());
        let read = beside(rouse(&wake), NO_RUN, read);
        Self { clock, wake, size, how, read, shown: None, front: None, shell: None, failed: None }
    }
    /// One step further if what it waits for is there.
    fn go_on(&mut self) -> Done {
        let Some(front) = &mut self.front else { return Ok(()) };
        let since =
            |what: &str| log::info!("{what} after {:.0} ms", self.clock.elapsed().as_secs_f64() * 1e3);
        // A run that cannot be read is no reason to wait for the card first.
        if let Some(desk) = self.read.done() {
            front.desk = Some(desk?);
            since("run");
        }
        let was = std::mem::discriminant(&front.card);
        front.card(&self.wake, (self.how.operated, self.how.free))?;
        if was != std::mem::discriminant(&front.card) {
            since(if let Card::There(..) = front.card { "graphics card" } else { "drivers" });
        }
        if let Card::There(sheet, gpu) = &front.card
            && let Some(desk) = front.desk.take()
            && let Some(panels) = front.panels.take()
        {
            let (gpu, format, tell) = (gpu.clone(), sheet.config.format, rouse(&self.wake));
            front.making = Some(beside(rouse(&self.wake), NO_DESK, move || {
                let painter = Painter::over(gpu, format, panels, &desk, tell);
                Ok((desk, ManuallyDrop::new(painter)))
            }));
        }
        if let Some(ready) = front.making.as_ref().and_then(Beside::done) {
            (front.making, front.next) = (None, Some((ready?, Instant::now())));
            since("programs begun");
        }
        // Usually the driver knows the programs from last time. Then nothing has to be said about them either.
        let ready = |((desk, p), since): &(Ready, Instant)| {
            p.ready(desk) || matches!(p.state(), State::Failed(_)) || since.elapsed() >= SOON
        };
        if front.next.as_ref().is_some_and(ready)
            && let Some(Front {
                window, card: Card::There(sheet, _), ctx, input, next: Some((ready, _)), ..
            }) = self.front.take()
        {
            self.shell = Some(Shell::new(
                (window, *sheet, ctx, input),
                ready,
                self.size,
                std::mem::take(&mut self.how),
            ));
        }
        Ok(())
    }
    /// The window goes first, whatever is still under way beside it.
    fn end(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(f) = self.front.take() {
            f.window.set_visible(false);
        }
        event_loop.exit();
    }
}
impl ApplicationHandler for Opening {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.front.is_some() || self.shell.is_some() {
            return;
        }
        match Front::new(event_loop, &self.wake, self.size, self.how.aside) {
            Ok(f) => {
                self.shown = Some(f.began);
                self.front = Some(f);
            }
            Err(e) => {
                self.failed = Some(e);
                return self.end(event_loop);
            }
        }
        log::info!("window after {:.0} ms", self.clock.elapsed().as_secs_f64() * 1e3);
    }
    fn user_event(&mut self, event_loop: &ActiveEventLoop, (): ()) {
        if let Some(s) = &mut self.shell {
            s.user_event(event_loop, ());
        }
    }
    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
        if let Some(s) = &mut self.shell {
            s.new_events(event_loop, cause);
        }
    }
    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if let Some(s) = &mut self.shell {
            return s.window_event(event_loop, id, event);
        }
        let Some(f) = &mut self.front else { return };
        match &event {
            WindowEvent::RedrawRequested => f.frame(),
            WindowEvent::CloseRequested => self.end(event_loop),
            _ => {
                // The desk goes on with the same input, so it knows whether the keyboard is with this window.
                _ = f.input.on_window_event(&f.window, &event);
                if matches!(event, WindowEvent::Resized(_)) {
                    f.window.request_redraw();
                }
            }
        }
    }
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.front.is_none() {
            return;
        }
        if let Err(e) = self.go_on() {
            self.failed = Some(e);
            return self.end(event_loop);
        }
        if let Some(f) = &mut self.front {
            if f.again.is_some_and(|t| t <= Instant::now()) {
                f.again = None;
                f.speak();
            }
            event_loop.set_control_flow(f.until());
        }
    }
}

/// The desk in a real window with a program at the controls.
pub struct Live {
    pub shell: Shell,
    events: EventLoop<()>,
    /// How soon there was a window, and the longest that it did not answer from then until the desk was in it.
    pub opened: [Duration; 2],
}
impl Live {
    /// Comes back when everything is ready.
    pub fn new(desk: Desk, size: Size, free: bool) -> Done<Self> {
        let mut out = Self::open(move || Ok(desk), size, free)?;
        while let State::Preparing { .. } = out.painter().state() {
            out.step(vec![])?;
        }
        out.painter().finish()?;
        out.step(vec![])?;
        Ok(out)
    }
    /// Comes back after the first frame, whatever that shows. `read` runs beside the window that opens.
    pub fn open(read: impl FnOnce() -> Done<Desk> + Send + 'static, size: Size, free: bool) -> Done<Self> {
        let mut events = EventLoop::new().map_err(|e| format!("no event loop: {e}"))?;
        // A window that a program works in leaves the keyboard where it is.
        let how = How { operated: true, free, aside: true, watch: None };
        let mut all = Opening::new(&events, read, size, how);
        let (clock, mut longest) = (Instant::now(), Duration::ZERO);
        let shell = loop {
            let begun = Instant::now();
            let state = events.pump_app_events(Some(Duration::from_millis(5)), &mut all);
            // The window may have come in the middle of this, and from then on somebody may wait for an answer.
            if let Some(shown) = all.shown {
                longest = longest.max(shown.max(begun).elapsed());
            }
            if let Some(e) = all.failed.take() {
                return Err(e);
            }
            if let Some(s) = all.shell.take() {
                break s;
            }
            if let PumpStatus::Exit(_) = state {
                return Err("the window was closed".into());
            }
        };
        let there = all.shown.map_or(Duration::ZERO, |t| t - clock);
        let mut out = Self { shell, events, opened: [there, longest] };
        out.step(vec![])?;
        Ok(out)
    }
}
impl Hands for Live {
    fn frame(&mut self, _: f64, events: Vec<egui::Event>) -> Done<Shown> {
        self.shell.events.extend(events);
        let begun = Instant::now();
        loop {
            if let Some(w) = &self.shell.window {
                w.request_redraw();
            }
            let state = self.events.pump_app_events(Some(Duration::from_millis(5)), &mut self.shell);
            if let Some(e) = self.shell.failed.take() {
                return Err(e);
            }
            if let PumpStatus::Exit(_) = state {
                return Err("the window was closed".into());
            }
            if let Some(out) = self.shell.shown.take() {
                return Ok(out);
            }
            if begun.elapsed().as_secs() > 20 {
                return Err("the window drew nothing for 20 s; something may cover it".into());
            }
        }
    }
    fn desk(&mut self) -> &mut Desk {
        &mut self.shell.desk
    }
    fn controls(&mut self) -> &mut Controls {
        &mut self.shell.controls
    }
    fn painter(&mut self) -> &mut Painter {
        // There is one: the first frame has been drawn.
        &mut self.shell.graphics.as_mut().expect("a window that has drawn").painter
    }
    fn size(&self) -> ([u32; 2], f32) {
        let ratio =
            self.shell.window.as_ref().map_or(1.0, |w| egui_winit::pixels_per_point(&self.shell.ctx, w));
        let asked = || self.shell.size.to_physical::<u32>(f64::from(ratio)).into();
        (self.shell.graphics.as_ref().map_or_else(asked, |g| g.sheet.size()), ratio)
    }
    fn resize(&mut self, size: [u32; 2]) -> Done {
        if let Some(w) = &self.shell.window {
            _ = w.request_inner_size(winit::dpi::PhysicalSize::new(size[0], size[1]));
        }
        for _ in 0..30 {
            self.step(vec![])?;
        }
        Ok(())
    }
    fn picture(&mut self) -> Done<Vec<u8>> {
        self.shell.copy = true;
        self.step(vec![])?;
        self.shell.copied.take().ok_or_else(|| "the frame could not be copied".into())
    }
    fn live(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

    fn until(what: impl Fn() -> bool) {
        let clock = Instant::now();
        while !what() {
            assert!(clock.elapsed() < Duration::from_secs(20), "it never came");
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    #[test]
    fn wakes_the_window_when_it_is_done() {
        let woken = Arc::new(AtomicUsize::new(0));
        let (w, (go, wait)) = (woken.clone(), mpsc::channel::<()>());
        let slow = beside(
            move || _ = w.fetch_add(1, SeqCst),
            "",
            move || {
                wait.recv().map_err(|e| e.to_string())?;
                Ok(7)
            },
        );
        assert!(slow.done().is_none());
        go.send(()).unwrap();
        until(|| woken.load(SeqCst) == 1);
        assert_eq!(slow.done(), Some(Ok(7)));
    }
    #[test]
    fn says_so_when_it_breaks_down() {
        let woken = Arc::new(AtomicUsize::new(0));
        let w = woken.clone();
        let slow = beside(move || _ = w.fetch_add(1, SeqCst), "no card", || -> Done { panic!("on purpose") });
        until(|| woken.load(SeqCst) == 1);
        assert_eq!(slow.done(), Some(Err("no card".into())));
    }
    /// A driver can take a minute to take a card back, so nobody gives it back after the window was closed.
    #[test]
    fn leaves_what_nobody_waits_for() {
        struct Heavy(Arc<AtomicUsize>);
        impl Drop for Heavy {
            fn drop(&mut self) {
                self.0.fetch_add(1, SeqCst);
            }
        }
        let (dropped, over) = (Arc::new(AtomicUsize::new(0)), Arc::new(()));
        let (heavy, alive) = (Heavy(dropped.clone()), over.clone());
        let (go, wait) = mpsc::channel::<()>();
        // `alive` goes when the thread ends.
        let slow = beside(
            move || drop(alive.clone()),
            "",
            move || {
                wait.recv().map_err(|e| e.to_string())?;
                Ok(heavy)
            },
        );
        drop(slow);
        go.send(()).unwrap();
        until(|| Arc::strong_count(&over) == 1);
        assert_eq!(dropped.load(SeqCst), 0);
    }
}
