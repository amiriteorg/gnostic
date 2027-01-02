//! Numbers on their way back from the card, without anybody waiting for them.
use super::Gpu;
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, PartialEq)]
enum Way {
    Idle,
    /// Copied into, but not asked for yet.
    Sent,
    Asked,
    Here,
    Broken,
}
pub struct Fetch {
    buffer: wgpu::Buffer,
    way: Arc<Mutex<Way>>,
}
impl Fetch {
    pub fn new(gpu: &Gpu, bytes: u64) -> Self {
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("fetch"),
            size: bytes.max(64).next_multiple_of(16),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Self { buffer, way: Arc::new(Mutex::new(Way::Idle)) }
    }
    fn way(&self) -> Way {
        *self.way.lock().expect("no panic while held")
    }
    pub fn idle(&self) -> bool {
        self.way() == Way::Idle
    }
    /// Copy the start of a buffer, if the last one has been collected.
    pub fn send(&self, encoder: &mut wgpu::CommandEncoder, from: &wgpu::Buffer) -> bool {
        self.send_from(encoder, from, 0)
    }
    /// Or what begins at this byte.
    pub fn send_from(&self, encoder: &mut wgpu::CommandEncoder, from: &wgpu::Buffer, at: u64) -> bool {
        if !self.idle() {
            return false;
        }
        let bytes = self.buffer.size().min(from.size() - at);
        encoder.copy_buffer_to_buffer(from, at, &self.buffer, 0, Some(bytes));
        *self.way.lock().expect("no panic while held") = Way::Sent;
        true
    }
    /// After the commands were handed over.
    pub fn ask(&self) {
        if self.way() != Way::Sent {
            return;
        }
        *self.way.lock().expect("no panic while held") = Way::Asked;
        let way = self.way.clone();
        self.buffer.slice(..).map_async(wgpu::MapMode::Read, move |r| {
            *way.lock().expect("no panic while held") = if r.is_ok() { Way::Here } else { Way::Broken };
        });
    }
    /// What has arrived.
    pub fn take<T: bytemuck::Pod>(&self) -> Option<Vec<T>> {
        match self.way() {
            Way::Here => {
                let out =
                    self.buffer.slice(..).get_mapped_range().ok().map(|v| bytemuck::cast_slice(&v).to_vec());
                self.buffer.unmap();
                *self.way.lock().expect("no panic while held") = Way::Idle;
                out
            }
            Way::Broken => {
                *self.way.lock().expect("no panic while held") = Way::Idle;
                None
            }
            _ => None,
        }
    }
}
/// A whole buffer, now. Waits, so only for programs without a screen.
#[cfg(not(target_arch = "wasm32"))]
pub fn wait_for<T: bytemuck::Pod>(gpu: &Gpu, from: &wgpu::Buffer) -> Result<Vec<T>, String> {
    let f = Fetch::new(gpu, from.size());
    let mut e = gpu.device.create_command_encoder(&Default::default());
    f.send(&mut e, from);
    gpu.queue.submit([e.finish()]);
    f.ask();
    // The work may be done a moment before its numbers can be read.
    for _ in 0..2000 {
        gpu.device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| e.to_string())?;
        match f.way() {
            Way::Here => return f.take().ok_or_else(|| "the card's numbers cannot be read".into()),
            Way::Asked => std::thread::sleep(std::time::Duration::from_millis(1)),
            _ => return Err("the card refused to hand over its numbers".into()),
        }
    }
    Err("the card did not hand over its numbers in time".into())
}
