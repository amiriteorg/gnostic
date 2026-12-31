//! Magnetic viewing films: which way the field runs at every place of one, for the eye to see by its flakes.
use super::Gpu;
use crate::{World, magnet::Field, vec::*};
use std::time::Duration;
use web_time::Instant;

/// Places along one side of a film. Real ones show nothing smaller than half a millimetre.
const SIDE: usize = 128;
/// What one picture may cost, and how coarse a first draft may be.
const TIME: f64 = 2.5e-3;
const DRAFT: usize = 20;
/// Tesla at which the flakes begin to turn: a seller's data sheet promises that more than a thousandth is seen.
const TURNS: f64 = 1e-3;

/// One film: its body, and the field on it row by row while it is being worked out.
struct Film {
    body: usize,
    side: usize,
    rows: Vec<[f32; 4]>,
}
pub struct Films {
    pub view: wgpu::TextureView,
    picture: wgpu::Texture,
    all: Vec<Film>,
    /// Where everything was, and how strongly magnetised in thousandths, when the films were last worked out.
    known: Vec<(Pose, f64)>,
    /// Seconds that one place takes.
    price: f64,
}
impl Films {
    pub fn new(gpu: &Gpu, w: &World) -> Self {
        let all: Vec<Film> = (0..w.bodies.len())
            .filter(|i| w.bodies[*i].part.film)
            .map(|body| Film { body, side: 0, rows: vec![] })
            .collect();
        let side = if all.is_empty() { 1 } else { SIDE as u32 };
        let picture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("films"),
            size: wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: all.len().max(1) as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba8Snorm,
            usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = picture.create_view(&Default::default());
        Self { view, picture, all, known: vec![], price: 1e-6 }
    }
    /// Whether there is any film.
    pub(super) fn any(&self) -> bool {
        !self.all.is_empty()
    }
    /// One more than the layer of a body's film, or 0 if it has none.
    pub(super) fn layer(&self, body: usize) -> u32 {
        self.all.iter().position(|f| f.body == body).map_or(0, |i| i as u32 + 1)
    }
    /// Go on with what the films show. Says whether they show something else now. A draft comes at once, a sharp picture as
    /// soon as nothing moves for some pictures.
    pub fn develop(&mut self, gpu: &Gpu, w: &World, field: Option<&Field>) -> bool {
        if self.all.is_empty() {
            return false;
        }
        let now: Vec<_> = w
            .bodies
            .iter()
            .enumerate()
            .map(|(i, b)| {
                let strength =
                    field.map_or(0.0, |f| f.strength(i).map_or(f.filled(i).unwrap_or(0.0), |s| s.0));
                (b.pose, (strength * 1e3).round())
            })
            .collect();
        let new = now != self.known;
        let poses: Vec<Pose> = w.bodies.iter().map(|b| b.pose).collect();
        let (mut shown, each) = (false, TIME / self.all.len() as f64);
        for (layer, f) in self.all.iter_mut().enumerate() {
            let (b, s) = (&w.bodies[f.body], &w.bodies[f.body].part.solid);
            if !new && f.side == SIDE && f.rows.len() == SIDE * SIDE {
                continue;
            }
            let fits = (each / self.price).sqrt() as usize;
            if new {
                (f.side, f.rows) = (fits.clamp(DRAFT, SIDE), vec![]);
            } else if f.rows.len() == f.side * f.side {
                (f.side, f.rows) = (SIDE, vec![]);
            }
            let began = Instant::now();
            let n = f.side;
            let mut count = 0usize;
            // A draft is always finished. What is sharp may take several pictures.
            while f.rows.len() < n * n
                && (n < SIDE || new && fits >= SIDE || began.elapsed() < Duration::from_secs_f64(each))
            {
                let y = f.rows.len() / n;
                for x in 0..n {
                    let at = |i: usize, k: usize| s.lo[k] + (s.hi[k] - s.lo[k]) * i as f64 / (n - 1) as f64;
                    let p = b.pose.outer([at(x, 0), at(y, 1), s.hi[2] + 1e-5]);
                    let h = field.map_or([0.0; 3], |f| b.pose.inner_way(f.at(p, &poses)));
                    let l = len(h);
                    let way = mul(h, 1.0 / l.max(1e-12));
                    f.rows.push([way[0] as f32, way[1] as f32, way[2] as f32, order(l) as f32]);
                    count += 1;
                }
            }
            if count > 0 {
                let took = began.elapsed().as_secs_f64() / count as f64;
                self.price = (0.7 * self.price + 0.3 * took).clamp(1e-8, 1e-3);
            }
            if f.rows.len() < n * n {
                continue;
            }
            shown = true;
            let all: Vec<[i8; 4]> = (0..SIDE * SIDE)
                .map(|i| {
                    // The picture's places are the middles of its points; the field was asked for from edge to edge.
                    let q = [i % SIDE, i / SIDE].map(|v| (v as f32 + 0.5) / SIDE as f32 * (n - 1) as f32);
                    let c = q.map(|v| (v as usize).min(n - 2));
                    let g = [q[0] - c[0] as f32, q[1] - c[1] as f32];
                    let of = |x: usize, y: usize| f.rows[c[0] + x + n * (c[1] + y)];
                    std::array::from_fn(|k| {
                        let row = |y: usize| of(0, y)[k] * (1.0 - g[0]) + of(1, y)[k] * g[0];
                        (127.0 * (row(0) * (1.0 - g[1]) + row(1) * g[1])).round() as i8
                    })
                })
                .collect();
            gpu.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.picture,
                    mip_level: 0,
                    origin: wgpu::Origin3d { x: 0, y: 0, z: layer as u32 },
                    aspect: wgpu::TextureAspect::All,
                },
                bytemuck::cast_slice(&all),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4 * SIDE as u32),
                    rows_per_image: Some(SIDE as u32),
                },
                wgpu::Extent3d { width: SIDE as u32, height: SIDE as u32, depth_or_array_layers: 1 },
            );
        }
        self.known = now;
        shown
    }
    /// Whether every film shows all it can.
    pub fn sharp(&self) -> bool {
        self.all.iter().all(|f| f.side == SIDE && f.rows.len() == SIDE * SIDE)
    }
}
/// How much the flakes still lie in all directions, from 1 without a field to a twentieth, squared: none lies perfectly.
fn order(tesla: f64) -> f64 {
    0.05 + 0.95 * (-tesla / TURNS).exp()
}
