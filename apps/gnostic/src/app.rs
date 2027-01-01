//! The window: starts the GPU, feeds input to the controls, and draws one frame when something changed.
use crate::{
    gpu_check::GpuCheck,
    host,
    session::Session,
    style,
    ui::{Ask, Controls, Machine},
};
use gnostic_navigation::Viewport;
use gnostic_render::{Gpu, Scene};
use gnostic_rings::scene::{SHADER, Uniforms};
use gnostic_store::{Backend, Check};
use std::sync::Arc;
use web_time::{Duration, Instant};
use winit::{
    application::ApplicationHandler,
    event::{StartCause, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
    window::{Window, WindowId},
};

pub enum Event {
    Ready(Box<Result<Graphics, String>>),
    /// The text of a receipt someone chose or dropped.
    Opened(String),
}

pub struct Graphics {
    gpu: Gpu,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    scene: Scene,
    egui: egui_wgpu::Renderer,
}

pub struct App {
    proxy: EventLoopProxy<Event>,
    window: Option<Arc<Window>>,
    graphics: Option<Graphics>,
    input: Option<egui_winit::State>,
    ctx: egui::Context,
    pub session: Session,
    controls: Controls,
    check: Option<GpuCheck>,
    checks: Vec<Check>,
    check_note: Option<String>,
    said: String,
    last_frame: Option<Instant>,
    /// Text of a receipt to open once running.
    pending: Option<String>,
}

impl App {
    pub fn new(event_loop: &EventLoop<Event>, receipt: Option<String>) -> Self {
        let ctx = egui::Context::default();
        style::apply(&ctx);
        let mut session = Session::default();
        session.still = host::prefers_still();
        Self {
            proxy: event_loop.create_proxy(),
            window: None,
            graphics: None,
            input: None,
            ctx,
            session,
            controls: Controls::default(),
            check: None,
            checks: vec![],
            check_note: None,
            said: String::new(),
            last_frame: None,
            pending: receipt,
        }
    }

    fn backend(&self) -> Backend {
        let Some(g) = &self.graphics else { return Backend::host() };
        let r = g.gpu.report();
        Backend { api: r.api, adapter: r.name, driver: r.driver, ..Backend::host() }
    }

    fn open(&mut self, text: &str) {
        self.controls.receipt_note = Some(match self.session.reopen(text) {
            Ok(r) if r.recovered() => Ok(format!(
                "Recovered {} of {} readings. {}",
                r.readings,
                r.readings,
                if r.identical == r.readings {
                    "Every value is identical.".into()
                } else {
                    format!("The largest difference is {:.0e} of a value.", r.largest)
                }
            )),
            Ok(r) => Err(format!("Opened, but some readings did not repeat: {}", r.problems.join(". "))),
            Err(e) => Err(format!("Not opened: {}", e.reason)),
        });
        self.redraw();
    }

    fn redraw(&self) {
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }

    fn frame(&mut self, event_loop: &ActiveEventLoop) {
        let (Some(window), Some(input)) = (self.window.clone(), &mut self.input) else { return };
        let size = window.inner_size();
        if self.graphics.is_none() || size.width == 0 || size.height == 0 {
            return;
        }
        let now = Instant::now();
        // After an idle spell the first frame starts a motion, it does not skip ahead in it.
        let dt = self.last_frame.map_or(0.0, |t| (now - t).as_secs_f64()).min(0.05);

        if let (Some(check), Some(g)) = (&mut self.check, &self.graphics)
            && let Some(result) = check.poll(&g.gpu)
        {
            match result {
                Ok(checks) => self.checks = checks,
                Err(e) => self.check_note = Some(format!("The comparison with the reference failed: {e}")),
            }
            self.check = None;
        }

        let raw = input.take_egui_input(&window);
        let ratio = egui_winit::pixels_per_point(&self.ctx, &window);
        self.session.viewport =
            Viewport { width: size.width as f64, height: size.height as f64, ratio: ratio as f64 };
        let moving = self.session.tick(dt);
        let report = self.graphics.as_ref().expect("checked above").gpu.report();
        let machine = Machine {
            name: format!("{} through {}", report.name, report.api),
            checks: &self.checks,
            check_note: self.check_note.as_deref(),
        };
        let (session, controls) = (&mut self.session, &mut self.controls);
        let out = self.ctx.run_ui(raw, |ui| controls.show(ui, session, &machine));
        input.handle_platform_output(&window, out.platform_output);
        let jobs = self.ctx.tessellate(out.shapes, out.pixels_per_point);
        self.draw(&window, &jobs, out.textures_delta, [size.width, size.height], out.pixels_per_point);

        for ask in std::mem::take(&mut self.controls.asks) {
            match ask {
                Ask::Save => {
                    let sealed = self.session.receipt(self.backend(), &self.checks);
                    let name = format!("rings-{}.json", sealed.receipt_digest.short());
                    host::save(&name, &sealed.to_json());
                    self.controls.receipt_note = Some(Ok(format!("Saved {name} to {}.", host::SAVED_TO)));
                    self.redraw();
                }
                #[cfg(target_arch = "wasm32")]
                Ask::Open => {
                    let proxy = self.proxy.clone();
                    host::open(move |text| _ = proxy.send_event(Event::Opened(text)));
                }
                #[cfg(not(target_arch = "wasm32"))]
                Ask::Open => {
                    let text = "Drop a receipt onto this window, or pass its path to `gnostic open rings`.";
                    self.controls.receipt_note = Some(Ok(text.into()));
                    self.redraw();
                }
            }
        }

        let words = self.session.summary();
        if words != self.said && !self.session.is_moving() && !self.session.is_trying() {
            host::announce(&words);
            self.said = words;
        }
        #[cfg(target_arch = "wasm32")]
        self.publish();

        let wait =
            out.viewport_output.get(&egui::ViewportId::ROOT).map_or(Duration::MAX, |v| v.repaint_delay);
        let busy = moving || self.session.is_moving() || self.check.is_some() || wait.is_zero();
        self.last_frame = busy.then_some(now);
        if busy {
            window.request_redraw();
            event_loop.set_control_flow(ControlFlow::Wait);
        } else {
            let later = now.checked_add(wait);
            event_loop.set_control_flow(later.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
        }
    }

    fn draw(
        &mut self,
        window: &Window,
        jobs: &[egui::ClippedPrimitive],
        textures: egui::TexturesDelta,
        size: [u32; 2],
        ratio: f32,
    ) {
        use wgpu::CurrentSurfaceTexture as Now;
        let g = self.graphics.as_mut().expect("the caller checked");
        let most = g.gpu.device.limits().max_texture_dimension_2d;
        let [width, height] = size.map(|v| v.min(most));
        if (g.config.width, g.config.height) != (width, height) {
            (g.config.width, g.config.height) = (width, height);
            g.surface.configure(&g.gpu.device, &g.config);
        }
        for (id, delta) in &textures.set {
            for part in delta {
                g.egui.update_texture(&g.gpu.device, &g.gpu.queue, *id, part);
            }
        }
        let target = match g.surface.get_current_texture() {
            Now::Success(t) | Now::Suboptimal(t) => t,
            Now::Outdated | Now::Lost => {
                g.surface.configure(&g.gpu.device, &g.config);
                return window.request_redraw();
            }
            Now::Timeout | Now::Occluded | Now::Validation => return,
        };
        g.scene.prepare(&g.gpu, self.session.uniforms().bytes());
        let mut encoder = g.gpu.device.create_command_encoder(&Default::default());
        let screen = egui_wgpu::ScreenDescriptor { size_in_pixels: [width, height], pixels_per_point: ratio };
        let extra = g.egui.update_buffers(&g.gpu.device, &g.gpu.queue, &mut encoder, jobs, &screen);
        {
            let view = target.texture.create_view(&Default::default());
            let mut pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations::default(),
                    })],
                    ..Default::default()
                })
                .forget_lifetime();
            g.scene.draw(&mut pass);
            g.egui.render(&mut pass, jobs, &screen);
        }
        g.gpu.queue.submit(extra.into_iter().chain([encoder.finish()]));
        g.gpu.queue.present(target);
        for id in &textures.free {
            g.egui.free_texture(id);
        }
    }

    /// The state in numbers, for automated tests of the page.
    #[cfg(target_arch = "wasm32")]
    fn publish(&self) {
        use gnostic_world::Support;
        use serde_json::json;
        let s = &self.session;
        let f = s.film();
        let ratio = s.viewport.ratio;
        let place = |r: &egui::Rect| [r.center().x, r.center().y];
        let marks: Vec<_> = s
            .marks
            .iter()
            .map(|m| {
                let [x, y, _] = m.bookmark.point.at;
                let r = x.hypot(y);
                json!({"name": m.bookmark.name, "radius_m": r, "gap_m": f.gap(r), "reflected": f.reflected(r),
                       "at": s.view.project(s.viewport, m.bookmark.point.at).map(|v| v / ratio)})
            })
            .collect();
        let state = json!({
            "backend": self.backend(),
            "mode": s.mode, "moving": s.is_moving(), "trying": s.is_trying(),
            "view": s.view, "viewport": [s.viewport.width, s.viewport.height, ratio],
            "run": s.run, "runs": s.history.runs().len(),
            "wavelength_m": f.wavelength, "lift_m": f.lift,
            "selected": s.selected, "marks": marks,
            "tracked": s.tracked.map(|m| json!({"order": m, "radius_m": f.dark_radius(m)})),
            "divider": s.comparing().map(|(_, d)| d),
            "notice": s.notice, "receipt_note": self.controls.receipt_note.as_ref().map(|r| r.as_ref().unwrap_or_else(|e| e)),
            "check_note": self.check_note, "checks": self.checks,
            "readings": s.history.runs().iter().flat_map(|r| s.marks.iter().flat_map(|m| s.at_mark(r, m)))
                .map(|p| json!([p.run, p.observable, matches!(p.support, Support::Specimen), p.value.map(|q| q.si)]))
                .collect::<Vec<_>>(),
            "controls": self.controls.places.iter().map(|(n, r)| json!([n, place(r)])).collect::<Vec<_>>(),
        });
        STATE.with_borrow_mut(|s| *s = state.to_string());
    }
}

#[cfg(target_arch = "wasm32")]
thread_local!(pub static STATE: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) });

impl Graphics {
    async fn new(window: Arc<Window>, mut descriptor: wgpu::InstanceDescriptor) -> Result<Self, String> {
        if host::forces_webgl() {
            descriptor.backends.remove(wgpu::Backends::BROWSER_WEBGPU);
        }
        let instance = wgpu::util::new_instance_with_webgpu_detection(descriptor).await;
        let surface = instance
            .create_surface(window.clone())
            .map_err(|e| format!("This needs WebGPU or WebGL 2, and neither could start here. {e}"))?;
        let gpu = Gpu::open(&instance, Some(&surface)).await?;
        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&gpu.adapter, size.width.max(1), size.height.max(1))
            .ok_or("this GPU cannot draw to this window")?;
        // The shader and egui both write sRGB-encoded values, so the surface must not encode them again.
        let formats = surface.get_capabilities(&gpu.adapter).formats;
        config.format = formats.into_iter().find(|f| !f.is_srgb()).unwrap_or(config.format);
        surface.configure(&gpu.device, &config);
        let scene = Scene::new(&gpu, SHADER, size_of::<Uniforms>(), config.format);
        let egui = egui_wgpu::Renderer::new(&gpu.device, config.format, Default::default());
        Ok(Self { gpu, surface, config, scene, egui })
    }
}

impl ApplicationHandler<Event> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attributes = Window::default_attributes().with_title("Gnostic");
        #[cfg(target_arch = "wasm32")]
        let attributes = {
            use wasm_bindgen::JsCast;
            use winit::platform::web::WindowAttributesExtWebSys;
            let canvas = web_sys::window().and_then(|w| w.document()?.get_element_by_id("view"));
            attributes.with_canvas(canvas.and_then(|c| c.dyn_into().ok()))
        };
        #[cfg(not(target_arch = "wasm32"))]
        let attributes =
            crate::mark::sign(attributes.with_inner_size(winit::dpi::LogicalSize::new(1280.0, 800.0)));
        #[cfg(target_os = "macos")]
        crate::mark::dock();
        let window = match event_loop.create_window(attributes) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                host::fail(&format!("No window could be opened: {e}"));
                return event_loop.exit();
            }
        };
        let ratio = Some(window.scale_factor() as f32);
        let root = egui::ViewportId::ROOT;
        self.input = Some(egui_winit::State::new(self.ctx.clone(), root, &*window, ratio, None, None));
        self.window = Some(window.clone());
        let descriptor =
            wgpu::InstanceDescriptor::new_with_display_handle(Box::new(event_loop.owned_display_handle()));
        let proxy = self.proxy.clone();
        let start = async move {
            let result = Graphics::new(window, descriptor).await;
            _ = proxy.send_event(Event::Ready(Box::new(result)));
        };
        #[cfg(target_arch = "wasm32")]
        {
            let proxy = self.proxy.clone();
            host::listen_for_drops(move |text| _ = proxy.send_event(Event::Opened(text)));
            wasm_bindgen_futures::spawn_local(start);
        }
        #[cfg(not(target_arch = "wasm32"))]
        pollster::block_on(start);
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: Event) {
        match event {
            Event::Opened(text) => self.open(&text),
            Event::Ready(result) => match *result {
                Ok(g) => {
                    let most = g.gpu.device.limits().max_texture_dimension_2d as usize;
                    if let Some(i) = &mut self.input {
                        i.set_max_texture_side(most);
                    }
                    match GpuCheck::start(&g.gpu, &g.scene) {
                        Ok(c) => self.check = Some(c),
                        Err(why) => self.check_note = Some(why),
                    }
                    self.graphics = Some(g);
                    host::ready();
                    if let Some(text) = self.pending.take() {
                        self.open(&text);
                    }
                    self.redraw();
                }
                Err(why) => {
                    host::fail(&why);
                    event_loop.exit();
                }
            },
        }
    }

    fn new_events(&mut self, _: &ActiveEventLoop, cause: StartCause) {
        if matches!(cause, StartCause::ResumeTimeReached { .. }) {
            self.redraw();
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let (Some(window), Some(input)) = (&self.window, &mut self.input) else { return };
        match &event {
            WindowEvent::RedrawRequested => self.frame(event_loop),
            WindowEvent::CloseRequested => event_loop.exit(),
            #[cfg(not(target_arch = "wasm32"))]
            WindowEvent::DroppedFile(path) => match std::fs::read_to_string(path) {
                Ok(text) => self.open(&text),
                Err(e) => self.controls.receipt_note = Some(Err(format!("Not opened: {e}"))),
            },
            _ => {
                let resized = matches!(event, WindowEvent::Resized(_));
                if input.on_window_event(window, &event).repaint || resized {
                    window.request_redraw();
                }
            }
        }
    }
}
