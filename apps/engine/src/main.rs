//! The engine in a window: `gnostic-bench [WORLD.txt]`.
//!
//! Drag turns, scroll zooms, right drag carries a body while scrolling lifts it, middle drag shifts. 1 light, 2 heat
//! camera, 3 X-rays, C cuts, T held heats the place under the pointer, space stops time, + and - change its speed, R
//! starts again.
#[cfg(not(target_arch = "wasm32"))]
mod window {
    use gnostic_engine::{desk::*, gpu::*};
    use gnostic_matter::Material;
    use std::sync::Arc;
    use winit::{
        application::ApplicationHandler,
        event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent},
        event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
        keyboard::{Key, NamedKey},
        window::{Window, WindowId},
    };

    const FIRST: &str = "light 500 lux\nball 20 mm iron 1100 C at -26 0 skin magnetite finish matte\n\
        ball 20 mm iron 800 C at 0 0 skin magnetite finish matte\nball 20 mm iron at 26 0 finish satin";

    struct Open {
        window: Arc<Window>,
        surface: wgpu::Surface<'static>,
        config: wgpu::SurfaceConfiguration,
        desk: Desk,
    }
    struct App {
        text: String,
        open: Option<Open>,
        at: [f64; 2],
        held: Option<MouseButton>,
        torch: bool,
        cut: Option<f64>,
        told: std::time::Instant,
        trouble: Option<String>,
    }
    impl App {
        fn start(&mut self, el: &ActiveEventLoop) -> Result<Open, String> {
            let size = winit::dpi::LogicalSize::new(1280.0, 800.0);
            let window = el
                .create_window(Window::default_attributes().with_title("Gnostic").with_inner_size(size))
                .map_err(|e| e.to_string())?;
            let window = Arc::new(window);
            let instance = Gpu::way();
            let surface = instance.create_surface(window.clone()).map_err(|e| e.to_string())?;
            let gpu = pollster::block_on(Gpu::open(&instance, Some(&surface)))?;
            let size = window.inner_size();
            let mut config = surface
                .get_default_config(&gpu.adapter, size.width.max(1), size.height.max(1))
                .ok_or("The window got no picture surface.")?;
            config.format = config.format.remove_srgb_suffix();
            config.present_mode = wgpu::PresentMode::AutoVsync;
            surface.configure(&gpu.device, &config);
            let desk = Desk::new(gpu, config.format, &self.text)?;
            Ok(Open { window, surface, config, desk })
        }
        fn heat(&mut self) {
            let Some(o) = &mut self.open else { return };
            let spot = if self.torch { o.desk.pick(self.at[0], self.at[1]) } else { None };
            o.desk.heat(spot, 500.0);
        }
        fn draw(&mut self) {
            use wgpu::CurrentSurfaceTexture as Now;
            let Some(o) = &mut self.open else { return };
            o.window.request_redraw();
            if !o.desk.ready() || o.desk.done {
                return std::thread::sleep(std::time::Duration::from_millis(2));
            }
            let target = match o.surface.get_current_texture() {
                Now::Success(t) | Now::Suboptimal(t) => t,
                Now::Outdated | Now::Lost => return o.surface.configure(&o.desk.gpu.device, &o.config),
                _ => return std::thread::sleep(std::time::Duration::from_millis(100)),
            };
            o.desk.frame(&target.texture.create_view(&Default::default()), [o.config.width, o.config.height]);
            o.window.pre_present_notify();
            o.desk.gpu.queue.present(target);
            if self.told.elapsed().as_secs_f64() > 0.25 {
                self.told = std::time::Instant::now();
                let what = o.desk.pick(self.at[0], self.at[1]).map(|s| {
                    let b = o.desk.world.bodies.get(s.body);
                    let t = o.desk.kelvin(s);
                    format!(
                        ": {} {:.0} °C, {}",
                        b.map_or("Bench", |b| b.name.as_str()),
                        celsius(t),
                        phase(b.map_or(Material::stone(), |b| b.part.material), t, o.desk.world.air)
                    )
                });
                let title = format!(
                    "Gnostic, {:.1} s, {:.2} times as fast as life{}",
                    o.desk.time,
                    o.desk.pace,
                    what.unwrap_or_default()
                );
                o.window.set_title(&title);
            }
        }
    }
    impl ApplicationHandler for App {
        fn resumed(&mut self, el: &ActiveEventLoop) {
            if self.open.is_none() {
                match self.start(el) {
                    Ok(o) => self.open = Some(o),
                    Err(e) => {
                        self.trouble = Some(e);
                        el.exit();
                    }
                }
            }
        }
        fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, e: WindowEvent) {
            let Some(o) = &mut self.open else { return };
            let d = &mut o.desk;
            match e {
                WindowEvent::CloseRequested => el.exit(),
                WindowEvent::RedrawRequested => self.draw(),
                WindowEvent::Resized(s) => {
                    (o.config.width, o.config.height) = (s.width.max(1), s.height.max(1));
                    o.surface.configure(&d.gpu.device, &o.config);
                    d.done = false;
                }
                WindowEvent::CursorMoved { position, .. } => {
                    let new = [position.x / o.config.width as f64, position.y / o.config.height as f64];
                    let [dx, dy] = [new[0] - self.at[0], new[1] - self.at[1]];
                    self.at = new;
                    match self.held {
                        Some(MouseButton::Left) => d.turn(5.0 * dx, 3.0 * dy),
                        Some(MouseButton::Right) => d.drag(new[0], new[1]),
                        Some(MouseButton::Middle) => d.shift(dx, dy),
                        _ => {}
                    }
                    if self.torch {
                        self.heat();
                    }
                }
                WindowEvent::MouseInput { state, button, .. } => {
                    self.held = (state == ElementState::Pressed).then_some(button);
                    if self.held == Some(MouseButton::Right) {
                        d.grab(self.at[0], self.at[1]);
                    } else {
                        d.drop();
                    }
                }
                WindowEvent::MouseWheel { delta, .. } => {
                    let by = match delta {
                        MouseScrollDelta::LineDelta(_, y) => 0.1 * y as f64,
                        MouseScrollDelta::PixelDelta(p) => 0.002 * p.y,
                    };
                    if !d.lift(0.1 * by) {
                        d.zoom((-by).exp());
                    }
                }
                WindowEvent::KeyboardInput { event, .. } => {
                    let down = event.state == ElementState::Pressed;
                    match event.logical_key.as_ref() {
                        Key::Character("t" | "T") if !event.repeat => {
                            self.torch = down;
                            self.heat();
                        }
                        _ if !down => {}
                        Key::Named(NamedKey::Space) => {
                            d.running ^= true;
                            d.done = false;
                        }
                        Key::Character("1") => d.look_with(Band::Light),
                        Key::Character("2") => d.look_with(Band::Heat),
                        Key::Character("3") => d.look_with(Band::Xray(80.0)),
                        Key::Character("4") => d.look_with(Band::Laser),
                        Key::Character("5") => d.look_with(Band::Air),
                        Key::Character("6") => d.look_with(Band::Stress),
                        Key::Character("c" | "C") => {
                            self.cut = if self.cut.is_some() { None } else { Some(0.0) };
                            d.cut(self.cut);
                        }
                        Key::Character("+" | "=") => d.speed *= 2.0,
                        Key::Character("-") => d.speed *= 0.5,
                        Key::Character("r" | "R") => _ = d.read(&self.text.clone()),
                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }
    pub fn run() -> Result<(), String> {
        let text = match std::env::args().nth(1) {
            Some(f) => std::fs::read_to_string(&f).map_err(|e| format!("{f}: {e}"))?,
            None => FIRST.to_owned(),
        };
        let el = EventLoop::new().map_err(|e| e.to_string())?;
        el.set_control_flow(ControlFlow::Wait);
        let mut app = App {
            text,
            open: None,
            at: [0.5; 2],
            held: None,
            torch: false,
            cut: None,
            told: std::time::Instant::now(),
            trouble: None,
        };
        el.run_app(&mut app).map_err(|e| e.to_string())?;
        app.trouble.map_or(Ok(()), Err)
    }
}
#[cfg(not(target_arch = "wasm32"))]
fn main() -> std::process::ExitCode {
    match window::run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            std::process::ExitCode::FAILURE
        }
    }
}
#[cfg(target_arch = "wasm32")]
fn main() {}
