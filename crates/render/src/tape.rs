//! A drawing just as the graphics card gets it: the program, its buffers and one eye after another. Kept in a file, it
//! can be timed against another version of the program, a frame of each in turn.
use crate::{Canvas, Gpu, Tracer, wait};

pub struct Tape {
    pub name: String,
    shader: String,
    constants: Vec<(String, f64)>,
    /// What bindings 1 to 5 and 8 read.
    buffers: Vec<Vec<u8>>,
    pub runs: Vec<Run>,
}
/// Pictures of one size. In blocks of `side` pixels one is lit, and all get their names.
pub struct Run {
    pub size: [u32; 2],
    pub side: u32,
    frames: Vec<Vec<u8>>,
}
impl Run {
    pub fn frames(&self) -> usize {
        self.frames.len()
    }
}
impl Tape {
    pub(crate) fn new(name: &str, shader: &str, constants: &[(&str, f64)], buffers: Vec<Vec<u8>>) -> Self {
        let constants = constants.iter().map(|(k, v)| (k.to_string(), *v)).collect();
        Self { name: name.into(), shader: shader.into(), constants, buffers, runs: vec![] }
    }
    pub fn begin(&mut self, size: [u32; 2], side: u32) {
        self.runs.push(Run { size, side, frames: vec![] });
    }
    /// The eye that `tracer` was last used with.
    pub fn frame(&mut self, gpu: &Gpu, tracer: &Tracer) -> Result<(), String> {
        let eye = tracer.eye(gpu)?;
        self.runs.last_mut().ok_or("no run was begun")?.frames.push(eye);
        Ok(())
    }
    /// Pieces, each after its length.
    pub fn bytes(&self) -> Vec<u8> {
        let constants: String = self.constants.iter().map(|(k, v)| format!("{k}={v}\n")).collect();
        let mut out = vec![];
        let mut put = |b: &[u8]| {
            out.extend((b.len() as u64).to_le_bytes());
            out.extend(b);
        };
        [self.name.as_bytes(), self.shader.as_bytes(), constants.as_bytes()].into_iter().for_each(&mut put);
        put(&(self.buffers.len() as u32).to_le_bytes());
        self.buffers.iter().for_each(|b| put(b));
        for r in &self.runs {
            put(bytemuck::bytes_of(&[r.size[0], r.size[1], r.side, r.frames.len() as u32]));
            r.frames.iter().for_each(|f| put(f));
        }
        out
    }
    pub fn read(mut from: &[u8]) -> Result<Self, String> {
        let mut piece = || -> Option<Vec<u8>> {
            let (n, rest) = from.split_first_chunk::<8>()?;
            let (now, later) = rest.split_at_checked(u64::from_le_bytes(*n) as usize)?;
            from = later;
            Some(now.to_vec())
        };
        let bad = || "the recording is cut short".to_string();
        let text = |b: Option<Vec<u8>>| String::from_utf8(b.ok_or_else(bad)?).map_err(|e| e.to_string());
        let (name, shader, list) = (text(piece())?, text(piece())?, text(piece())?);
        let pair = |l: &str| l.split_once('=').and_then(|(k, v)| Some((k.to_string(), v.parse().ok()?)));
        let constants = list.lines().map(pair).collect::<Option<_>>().ok_or_else(bad)?;
        let count = piece().and_then(|b| Some(u32::from_le_bytes(b.try_into().ok()?))).ok_or_else(bad)?;
        let buffers = (0..count).map(|_| piece()).collect::<Option<_>>().ok_or_else(bad)?;
        let mut runs = vec![];
        while let Some(head) = piece() {
            let [w, h, side, n]: [u32; 4] = bytemuck::try_pod_read_unaligned(&head).map_err(|_| bad())?;
            let frames = (0..n).map(|_| piece()).collect::<Option<_>>().ok_or_else(bad)?;
            runs.push(Run { size: [w, h], side, frames });
        }
        Ok(Self { name, shader, constants, buffers, runs })
    }
    /// What the first frame of a run looks at: for each kind of ray how many there are, and boxes of the tree, solids,
    /// openings and steps along walked shapes, all of the whole picture. See the shader.
    pub fn count(&self, gpu: &Gpu, run: usize) -> Result<[[f64; 5]; 4], String> {
        let mut out = [[0.0; 5]; 4];
        for (kind, to) in out.iter_mut().enumerate() {
            let shader = self.shader.replace("//# ", "");
            let constants = [&self.constants[..], &[("COUNTED".into(), kind as f64)]].concat();
            let own =
                Self { shader, constants, buffers: self.buffers.clone(), name: String::new(), runs: vec![] };
            let runs = [Run { frames: self.runs[run].frames[..1].to_vec(), ..self.runs[run] }];
            let own = Self { runs: runs.into(), ..own };
            let player = own.player(gpu);
            player.play(gpu, 0, 0);
            for p in crate::tracer::fetch(gpu, &player.canvases[0].sum)? {
                (0..4).for_each(|k| to[k] += f64::from(p[k]));
            }
            for p in crate::tracer::fetch(gpu, &player.canvases[0].seen)? {
                to[4] += f64::from(p[0]);
            }
        }
        Ok(out)
    }
    pub fn player(&self, gpu: &Gpu) -> Player<'_> {
        use wgpu::util::DeviceExt;
        let (layout, group) = crate::tracer::layouts(gpu);
        let buffers = self.buffers.iter().map(|b| {
            gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("played"),
                contents: b,
                usage: wgpu::BufferUsages::STORAGE,
            })
        });
        let constants: Vec<_> = self.constants.iter().map(|(k, v)| (k.as_str(), *v)).collect();
        let shader = crate::tracer::module(gpu, &self.shader);
        let canvases = self.runs.iter().map(|r| Canvas::new(gpu, r.size)).collect();
        // Older versions have one program for light and electrons, which also names the pixels of a whole picture.
        let apart = self.shader.contains("fn scan(");
        let scans = apart && constants.contains(&("SCAN", 1.0));
        let make = |name| crate::tracer::pipeline(gpu, &layout, &shader, &constants, name);
        Player {
            tape: self,
            pipelines: ["names", if scans { "scan" } else { "paint" }].map(make),
            apart,
            group,
            buffers: buffers.collect(),
            canvases,
        }
    }
}
pub struct Player<'a> {
    tape: &'a Tape,
    pipelines: [wgpu::ComputePipeline; 2],
    apart: bool,
    group: wgpu::BindGroupLayout,
    buffers: Vec<wgpu::Buffer>,
    canvases: Vec<Canvas>,
}
impl Player<'_> {
    /// Light and names of one frame.
    pub fn picture(&self, gpu: &Gpu, run: usize, frame: usize) -> Result<[Vec<[f32; 4]>; 2], String> {
        self.play(gpu, run, frame);
        let c = &self.canvases[run];
        Ok([crate::tracer::fetch(gpu, &c.sum)?, crate::tracer::fetch(gpu, &c.seen)?])
    }
    /// Milliseconds from handing over one frame until it is done.
    pub fn play(&self, gpu: &Gpu, run: usize, frame: usize) -> f64 {
        use wgpu::util::DeviceExt;
        let (r, canvas) = (&self.tape.runs[run], &self.canvases[run]);
        let eye = gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("eye"),
            contents: &r.frames[frame],
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let [a, b, c, d, e, heights] = &self.buffers[..] else { return f64::NAN };
        let all = [&eye, a, b, c, d, e, &canvas.sum, &canvas.seen, heights];
        let bound = crate::tracer::bind(gpu, &self.group, &all);
        let [names, paint] = &self.pipelines;
        // A run begins with a new picture. In motion every frame is one.
        let names = (r.side > 1 || self.apart && frame == 0).then_some(names);
        let clock = std::time::Instant::now();
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        crate::tracer::dispatch(&mut encoder, (names, paint), &bound, r.size, r.size[1], r.side, None);
        gpu.queue.submit([encoder.finish()]);
        _ = gpu.device.poll(wait());
        clock.elapsed().as_secs_f64() * 1e3
    }
}
