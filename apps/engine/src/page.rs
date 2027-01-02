//! The engine in a page.
use crate::{materials, status};
use gnostic_engine::{World, choir::*, desk::*, gpu::*};
use std::sync::{Arc, Mutex};
use wasm_bindgen::prelude::*;
use web_sys::js_sys;

#[wasm_bindgen]
pub struct Engine {
    desk: Desk,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    probe: Option<Spot>,
    /// What the graphics card complained about first.
    trouble: Arc<Mutex<Option<String>>>,
}
#[wasm_bindgen(js_name = materials)]
pub fn all_materials() -> String {
    materials().to_string()
}
/// The ears of the page. It runs beside the bench, so that neither waits for the other.
#[wasm_bindgen]
pub struct Listener {
    choir: Choir,
    out: Vec<[f32; 2]>,
}
#[wasm_bindgen]
impl Listener {
    /// For the bench with this description and a sound card that plays this many samples a second.
    #[wasm_bindgen(constructor)]
    pub fn new(text: &str, rate: f64) -> Result<Listener, String> {
        console_error_panic_hook::set_once();
        Ok(Self { choir: Choir::new(&World::read(text)?, rate), out: vec![] })
    }
    /// Another bench. What is known of things that are there again stays known.
    pub fn again(&mut self, text: &str) -> Result<(), String> {
        self.choir.again(&World::read(text)?);
        Ok(())
    }
    /// Work out one more piece of what has to be known; whether there is more to do.
    pub fn work(&mut self) -> bool {
        self.choir.work()
    }
    pub fn hear(&mut self, news: &[f64]) {
        if let Some(n) = News::unpack(news) {
            self.choir.hear(n);
        }
    }
    /// The next samples in Pa, left and right in turns.
    pub fn play(&mut self, samples: usize) -> Vec<f32> {
        self.out.resize(samples, [0.0; 2]);
        self.choir.play(&mut self.out);
        self.out.iter().flatten().copied().collect()
    }
    /// Another sound card.
    pub fn rate(&mut self, rate: f64) {
        self.choir.rate(rate);
    }
    /// Keep a tone of a body going, so that the place that moves most goes this many metres to each side; 0 lets it fade.
    pub fn drive(&mut self, body: usize, tone: usize, far: f64) {
        self.choir.drive((far > 0.0).then_some(Drive { body, tone, far }));
    }
    /// What swings farthest just now, for [`Engine::swing`]: six numbers for each tone.
    pub fn swings(&mut self) -> Vec<f64> {
        let one =
            |s: Swing| [s.body as f64, s.tone as f64, s.ways[0][0], s.ways[0][1], s.ways[1][0], s.ways[1][1]];
        self.choir.swings(TONES).into_iter().flat_map(one).collect()
    }
    /// How a tone of a body swings, for [`Engine::shape`].
    pub fn shape(&self, body: usize, tone: usize) -> Vec<f32> {
        self.choir.pattern(body, tone).unwrap_or_default().into_iter().flatten().collect()
    }
    /// Pa of the loudest sound just now.
    pub fn loud(&self) -> f64 {
        self.choir.loud
    }
    /// The pitches of every body in Hz.
    pub fn tones(&self) -> String {
        let one = |i| self.choir.tones(i).iter().map(|t| t.0.round()).collect::<Vec<_>>();
        serde_json::json!((0..self.choir.count()).map(one).collect::<Vec<_>>()).to_string()
    }
}
#[wasm_bindgen]
impl Engine {
    /// On this canvas, with this world on the bench. `ready` gives a promise that is kept once the card has understood
    /// everything it was asked to; nothing is worked out before that.
    pub async fn open(
        canvas: web_sys::HtmlCanvasElement,
        text: String,
        ready: js_sys::Function,
    ) -> Result<Engine, String> {
        console_error_panic_hook::set_once();
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::BROWSER_WEBGPU,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let size = [canvas.width().max(1), canvas.height().max(1)];
        let surface =
            instance.create_surface(wgpu::SurfaceTarget::Canvas(canvas)).map_err(|e| e.to_string())?;
        let gpu = Gpu::open(&instance, Some(&surface)).await?;
        // Without this a browser drops such errors, and the bench would go on with some of its laws missing.
        let trouble = Arc::new(Mutex::new(None));
        let hear = trouble.clone();
        gpu.device.on_uncaptured_error(Arc::new(move |e: wgpu::Error| {
            hear.lock().expect("one thread").get_or_insert_with(|| e.to_string());
        }));
        let mut config = surface
            .get_default_config(&gpu.adapter, size[0], size[1])
            .ok_or("The page got no picture surface.")?;
        // The last step writes screen values by itself.
        config.format = config.format.remove_srgb_suffix();
        surface.configure(&gpu.device, &config);
        let laws = Laws::new(&gpu, config.format);
        let kept = ready.call0(&JsValue::NULL).map_err(|e| format!("{e:?}"))?;
        wasm_bindgen_futures::JsFuture::from(js_sys::Promise::resolve(&kept))
            .await
            .map_err(|e| format!("{e:?}"))?;
        let mut desk = Desk::with(gpu, laws, &text)?;
        desk.resize(size);
        Ok(Self { desk, surface, config, probe: None, trouble })
    }
    /// What went wrong on the graphics card since this was asked last.
    pub fn trouble(&mut self) -> Option<String> {
        self.trouble.lock().ok()?.take()
    }
    pub fn read(&mut self, text: &str) -> Result<(), String> {
        self.desk.read(text)?;
        self.probe = None;
        Ok(())
    }
    pub fn fit(&mut self) {
        self.desk.fit();
    }
    /// Look at this place, in millimetres.
    pub fn aim(&mut self, x: f64, y: f64, z: f64) {
        self.desk.aim([x, y, z].map(|v| 1e-3 * v));
    }
    /// Close a shutter before the sun, or open it again.
    pub fn shut(&mut self, closed: bool) {
        self.desk.shut(closed);
    }
    pub fn go_round(&mut self, by: f64) {
        self.desk.go_round(by);
    }
    /// Shares of the picture's height that the controls cover, below and above.
    pub fn cover(&mut self, low: f64, high: f64) {
        self.desk.cover(low, high);
    }
    pub fn size(&mut self, w: u32, h: u32) {
        (self.config.width, self.config.height) = (w.max(1), h.max(1));
        self.surface.configure(&self.desk.gpu.device, &self.config);
        self.desk.resize([self.config.width, self.config.height]);
        self.desk.done = false;
    }
    /// The next picture, if the card is ready and something would change.
    pub fn frame(&mut self) -> bool {
        use wgpu::CurrentSurfaceTexture as Now;
        if self.desk.done || !self.desk.ready() {
            return false;
        }
        let target = match self.surface.get_current_texture() {
            Now::Success(t) | Now::Suboptimal(t) => t,
            _ => {
                self.surface.configure(&self.desk.gpu.device, &self.config);
                return false;
            }
        };
        let drawn = self
            .desk
            .frame(&target.texture.create_view(&Default::default()), [self.config.width, self.config.height]);
        self.desk.gpu.queue.present(target);
        drawn
    }
    pub fn status(&self) -> String {
        status(&self.desk, self.probe).to_string()
    }
    pub fn run(&mut self, on: bool) {
        self.desk.running = on;
        self.desk.done = false;
    }
    pub fn speed(&mut self, times: f64) {
        self.desk.speed = times.clamp(1e-3, 3600.0);
        self.desk.done = false;
    }
    pub fn light(&mut self) {
        self.desk.look_with(Band::Light);
    }
    pub fn heat_camera(&mut self) {
        self.desk.look_with(Band::Heat);
    }
    pub fn xray(&mut self, kev: f64) {
        self.desk.look_with(Band::Xray(kev.clamp(10.0, 1000.0)));
    }
    /// By the light of a laser, averaged over many swings.
    pub fn laser(&mut self) {
        self.desk.look_with(Band::Laser);
    }
    /// The air around things, by how it bends light.
    pub fn air(&mut self) {
        self.desk.look_with(Band::Air);
    }
    /// Stress in clear things, by what it does to light.
    pub fn stress(&mut self) {
        self.desk.look_with(Band::Stress);
    }
    /// A finger presses on what is there with this many newtons; 0 takes it away.
    pub fn press(&mut self, x: f64, y: f64, newton: f64) -> bool {
        self.desk.press((newton > 0.0).then_some((x, y)), newton)
    }
    /// What a [`Listener`] says of what swings.
    pub fn swing(&mut self, rows: &[f64]) {
        let one = |r: &[f64; 6]| Swing {
            body: r[0] as usize,
            tone: r[1] as usize,
            ways: [[r[2], r[3]], [r[4], r[5]]],
        };
        self.desk.swing(rows.as_chunks().0.iter().map(one).collect());
    }
    pub fn shape(&mut self, body: usize, tone: usize, rows: &[f32]) {
        self.desk.shape(body, tone, rows.as_chunks().0.to_vec());
    }
    /// Share of the way from the middle to the nearest edge; anything that is not a number closes the bodies again.
    pub fn cut(&mut self, share: f64) {
        self.desk.cut(share.is_finite().then_some(share));
    }
    pub fn turn(&mut self, dx: f64, dy: f64) {
        self.desk.turn(dx, dy);
    }
    pub fn zoom(&mut self, by: f64) {
        self.desk.zoom(by);
    }
    pub fn shift(&mut self, dx: f64, dy: f64) {
        self.desk.shift(dx, dy);
    }
    /// Put the thermometer on what is there.
    pub fn touch(&mut self, x: f64, y: f64) -> bool {
        self.probe = self.desk.pick(x, y);
        self.desk.feel(self.probe);
        self.probe.is_some()
    }
    /// Put the thermometer on a place of a body, in metres in the body's own directions.
    pub fn probe_at(&mut self, body: usize, x: f64, y: f64, z: f64) {
        self.probe =
            (body < self.desk.world.bodies.len()).then_some(Spot { body, at: [x, y, z], room: false });
        self.desk.feel(self.probe);
    }
    /// Whether the last body stands inside another one.
    pub fn crowded(&self) -> bool {
        let n = self.desk.world.bodies.len();
        n > 1 && (0..n - 1).any(|i| touching(&self.desk.world, i, n - 1))
    }
    pub fn over(&self, x: f64, y: f64) -> i32 {
        self.desk.pick(x, y).filter(|s| s.body < self.desk.world.bodies.len()).map_or(-1, |s| s.body as i32)
    }
    /// Heat what is there with this many watts; 0 ends it.
    pub fn torch(&mut self, x: f64, y: f64, watts: f64) -> bool {
        let spot = if watts > 0.0 { self.desk.pick(x, y) } else { None };
        self.desk.heat(spot, watts);
        spot.is_some()
    }
    pub fn grab(&mut self, x: f64, y: f64) -> bool {
        self.desk.grab(x, y)
    }
    pub fn drag(&mut self, x: f64, y: f64) {
        self.desk.drag(x, y);
    }
    /// Raise what a hand holds by this many metres.
    pub fn lift(&mut self, by: f64) -> bool {
        self.desk.lift(by)
    }
    /// Which body has another place to start from now, or -1.
    pub fn drop_it(&mut self) -> i32 {
        self.desk.drop().map_or(-1, |i| i as i32)
    }
    /// How many degrees it has been turned.
    pub fn spun(&self) -> f64 {
        self.desk.spun()
    }
    /// Knock on what is there. Which body it was, or -1.
    pub fn rap(&mut self, x: f64, y: f64) -> i32 {
        self.desk.rap(x, y).map_or(-1, |i| i as i32)
    }
    /// Ink will be wanted: see [`Desk::open_ink`].
    pub fn open_ink(&self) {
        self.desk.open_ink();
    }
    /// A drop of ink where the pointer shows water: so many metres wide, with so many milligrams in a litre.
    pub fn ink(&mut self, x: f64, y: f64, wide: f64, strength: f64) -> bool {
        self.desk.ink(x, y, wide, strength)
    }
    /// Knock on a body from above.
    pub fn tap(&mut self, body: usize) {
        self.desk.tap(body);
    }
    /// What has happened since the last time, for a [`Listener`].
    pub fn news(&mut self) -> Vec<f64> {
        self.desk.news().pack()
    }
    pub fn stops(&mut self, by: f32) {
        self.desk.stops = by;
        self.desk.done = false;
    }
}
