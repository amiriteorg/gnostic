//! The desk in a window.
use super::{
    Desk,
    film::{self, Shown},
    hands::{Done, Hands},
    paint::Painter,
    ui::{Ask, Controls},
};
use crate::style;
use gnostic_render::Gpu;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    event::{StartCause, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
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
struct Graphics {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    painter: Painter,
}
pub struct Shell {
    desk: Desk,
    controls: Controls,
    ctx: egui::Context,
    window: Option<Arc<Window>>,
    input: Option<egui_winit::State>,
    graphics: Option<Graphics>,
    last: Option<Instant>,
    size: [u32; 2],
    failed: Option<String>,
    /// Show pictures as fast as they come instead of with the screen, to see how long they really take.
    free: bool,
    /// A program has its hands on it: its events, and what came of the last frame.
    operated: bool,
    events: Vec<egui::Event>,
    shown: Option<Shown>,
    pub beats: Vec<Beat>,
    /// Copy the next frame before it goes to the screen.
    copy: bool,
    copied: Option<Vec<u8>>,
}

impl Shell {
    pub fn new(desk: Desk, size: [u32; 2]) -> Self {
        let ctx = egui::Context::default();
        style::apply(&ctx);
        Self {
            desk,
            controls: Controls::default(),
            ctx,
            window: None,
            input: None,
            graphics: None,
            last: None,
            size,
            failed: None,
            free: false,
            operated: false,
            events: vec![],
            shown: None,
            beats: vec![],
            copy: false,
            copied: None,
        }
    }
    pub fn run(mut self) -> Result<(), String> {
        let events = EventLoop::new().map_err(|e| format!("no event loop: {e}"))?;
        events.run_app(&mut self).map_err(|e| e.to_string())?;
        self.failed.map_or(Ok(()), Err)
    }
    /// Milliseconds between two refreshes of the screen the window is on.
    pub fn refresh(&self) -> Option<f64> {
        let m = self.window.as_ref()?.current_monitor()?;
        m.refresh_rate_millihertz().map(|r| 1e6 / r as f64)
    }
    fn start(&mut self, event_loop: &ActiveEventLoop) -> Result<(), String> {
        // A window that a program works in leaves the keyboard where it is.
        let look = Window::default_attributes().with_title("gnostic").with_active(!self.operated);
        let look = look.with_inner_size(winit::dpi::LogicalSize::new(self.size[0], self.size[1]));
        let window =
            Arc::new(event_loop.create_window(look).map_err(|e| format!("no window could be opened: {e}"))?);
        let handle = Box::new(event_loop.owned_display_handle());
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_with_display_handle(handle));
        let surface = instance.create_surface(window.clone()).map_err(|e| e.to_string())?;
        let gpu = pollster::block_on(Gpu::open_full(&instance, Some(&surface)))?;
        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&gpu.adapter, size.width.max(1), size.height.max(1))
            .ok_or("this graphics card cannot draw to this window")?;
        // The shaders and egui write encoded values, so the surface must not encode them again.
        let formats = surface.get_capabilities(&gpu.adapter).formats;
        config.format = formats.into_iter().find(|f| !f.is_srgb()).unwrap_or(config.format);
        config.usage |= wgpu::TextureUsages::RENDER_ATTACHMENT;
        if self.operated {
            config.usage |= wgpu::TextureUsages::COPY_SRC;
        }
        config.present_mode =
            if self.free { wgpu::PresentMode::AutoNoVsync } else { wgpu::PresentMode::AutoVsync };
        surface.configure(&gpu.device, &config);
        let mut input = egui_winit::State::new(
            self.ctx.clone(),
            egui::ViewportId::ROOT,
            &*window,
            Some(window.scale_factor() as f32),
            None,
            None,
        );
        input.set_max_texture_side(gpu.device.limits().max_texture_dimension_2d as usize);
        let mut painter = Painter::new(gpu, config.format, &self.desk);
        let rate = window.current_monitor().and_then(|m| m.refresh_rate_millihertz());
        // Nobody sees more than 120 pictures a second, and nobody should wait longer than 60 give.
        painter.refresh = rate.map_or(16.7, |r| 1e6 / r as f32).clamp(8.3, 16.7);
        self.graphics = Some(Graphics { surface, config, painter });
        self.input = Some(input);
        window.request_redraw();
        self.window = Some(window);
        Ok(())
    }
    fn frame(&mut self, event_loop: &ActiveEventLoop) {
        use wgpu::CurrentSurfaceTexture as Now;
        let (Some(window), Some(g), Some(input)) = (self.window.clone(), &mut self.graphics, &mut self.input)
        else {
            return;
        };
        let size = window.inner_size();
        if size.width == 0 || size.height == 0 {
            return;
        }
        if (g.config.width, g.config.height) != (size.width, size.height) {
            (g.config.width, g.config.height) = (size.width, size.height);
            g.surface.configure(&g.painter.gpu.device, &g.config);
        }
        let target = match g.surface.get_current_texture() {
            Now::Success(t) | Now::Suboptimal(t) => t,
            Now::Outdated | Now::Lost => {
                g.surface.configure(&g.painter.gpu.device, &g.config);
                return window.request_redraw();
            }
            Now::Timeout | Now::Occluded | Now::Validation => {
                // Nobody can see it. Look again later instead of spinning.
                let later = Instant::now() + Duration::from_millis(200);
                return event_loop.set_control_flow(ControlFlow::WaitUntil(later));
            }
        };
        let now = Instant::now();
        let gone = self.last.map_or(0.0, |t| (now - t).as_secs_f64());
        // After an idle spell the first frame starts a motion, it does not skip ahead in it.
        let dt = gone.min(0.05);
        let mut raw = input.take_egui_input(&window);
        raw.events.append(&mut self.events);
        raw.focused |= self.operated;
        let view = target.texture.create_view(&Default::default());
        let extent = [g.config.width, g.config.height];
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
        if self.operated {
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
                g.config.format,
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
impl ApplicationHandler for Shell {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_none()
            && let Err(e) = self.start(event_loop)
        {
            self.failed = Some(e);
            event_loop.exit();
        }
    }
    fn new_events(&mut self, _: &ActiveEventLoop, cause: StartCause) {
        if let (StartCause::ResumeTimeReached { .. }, Some(w)) = (cause, &self.window) {
            w.request_redraw();
        }
    }
    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let (Some(window), Some(input)) = (&self.window, &mut self.input) else { return };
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

/// The desk in a real window with a program at the controls.
pub struct Live {
    pub shell: Shell,
    events: EventLoop<()>,
}
impl Live {
    pub fn new(desk: Desk, size: [u32; 2], free: bool) -> Done<Self> {
        let events = EventLoop::new().map_err(|e| format!("no event loop: {e}"))?;
        let mut out = Self { shell: Shell { operated: true, free, ..Shell::new(desk, size) }, events };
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
        let size =
            self.shell.graphics.as_ref().map_or(self.shell.size, |g| [g.config.width, g.config.height]);
        (size, self.shell.window.as_ref().map_or(1.0, |w| egui_winit::pixels_per_point(&self.shell.ctx, w)))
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
