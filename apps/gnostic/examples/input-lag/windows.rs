//! What Windows knows about inputs and pictures, from outside the window: when an input was given to the system, and when
//! the desktop had a new picture. A mark in the corner of the window says which frame is in it. All times are in seconds
//! of the performance counter, which the system stamps its pictures with.
use gnostic::desk::lag::{self, Sight};
use std::{
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering::SeqCst},
        mpsc,
    },
    thread::{JoinHandle, spawn},
};
use windows::{
    Win32::{
        Foundation::{HMODULE, POINT},
        Graphics::{
            Direct3D::D3D_DRIVER_TYPE_UNKNOWN,
            Direct3D11::{
                D3D11_BOX, D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_FLAG, D3D11_MAP_READ,
                D3D11_MAPPED_SUBRESOURCE, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING,
                D3D11CreateDevice, ID3D11Texture2D,
            },
            Dxgi::{
                Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_MODE_ROTATION_ROTATE90, DXGI_SAMPLE_DESC},
                CreateDXGIFactory1, DXGI_ERROR_WAIT_TIMEOUT, DXGI_OUTDUPL_FRAME_INFO, IDXGIAdapter1,
                IDXGIFactory1, IDXGIOutput1,
            },
        },
        System::{
            Console::SetConsoleCtrlHandler,
            Performance::{QueryPerformanceCounter, QueryPerformanceFrequency},
        },
        UI::{
            HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext},
            Input::KeyboardAndMouse::{
                INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
                MOUSEEVENTF_MOVE, MOUSEEVENTF_VIRTUALDESK, MOUSEINPUT, SendInput,
            },
            WindowsAndMessaging::{
                GetCursorPos, GetSystemMetrics, GetWindowThreadProcessId, SM_CXVIRTUALSCREEN,
                SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SetCursorPos, WindowFromPoint,
            },
        },
    },
    core::{BOOL, Interface},
};

/// The frames carry a mark, since the system does not say which of them it shows.
pub const MARKS: bool = true;

fn ticks_a_second() -> f64 {
    let mut n = 1;
    _ = unsafe { QueryPerformanceFrequency(&mut n) };
    n as f64
}
pub fn now() -> f64 {
    let mut n = 0;
    _ = unsafe { QueryPerformanceCounter(&mut n) };
    n as f64 / ticks_a_second()
}
/// Windows stamps its messages only to 10 to 16 ms, so whoever sends them writes down when.
pub fn stamp() -> Option<f64> {
    None
}
pub fn watch() {}
pub fn picture() -> usize {
    0
}
pub fn shown() -> Vec<(usize, f64)> {
    vec![]
}
pub fn covered(_: [f64; 2]) -> bool {
    false
}
/// Its process is enough to know the window by.
pub fn number() -> isize {
    0
}
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Move,
    Press,
    Release,
    Drag,
}
pub fn post(_: Kind, _: [f64; 2]) {}
/// Let go of the button wherever the pointer is.
pub fn let_go() {
    _ = mouse(MOUSEINPUT { dwFlags: MOUSEEVENTF_LEFTUP, ..Default::default() });
}
fn mouse(mi: MOUSEINPUT) -> bool {
    let input = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi } };
    unsafe { SendInput(&[input], size_of::<INPUT>() as i32) == 1 }
}
static BEFORE_THE_END: OnceLock<fn()> = OnceLock::new();
/// Do this first if somebody presses Ctrl+C or closes the console. Then the program ends as usual.
pub fn on_interrupt(run: fn()) {
    _ = BEFORE_THE_END.set(run);
    _ = unsafe { SetConsoleCtrlHandler(Some(interrupted), true) };
}
unsafe extern "system" fn interrupted(_: u32) -> BOOL {
    if let Some(run) = BEFORE_THE_END.get() {
        run();
    }
    false.into()
}
pub fn may(by: &str) -> Result<(), String> {
    // So that a pixel here is a pixel of the screen.
    _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    if by == "system" { Ok(()) } else { Err(format!("--by {by} is only for macOS. Use --by system.")) }
}

type Seen = Vec<Sight>;
/// Acts as a mouse and looks at the screen.
pub struct Outside {
    process: u32,
    before: POINT,
    stop: Arc<AtomicBool>,
    eye: Option<JoinHandle<Result<Seen, String>>>,
}
impl Outside {
    /// `corner` is the upper left one of the window's inside, in pixels of the screen.
    pub fn new(process: u32, _: isize, corner: [f64; 2]) -> Result<Self, String> {
        let stop = Arc::new(AtomicBool::new(false));
        let (open, opened) = mpsc::channel();
        let s = stop.clone();
        let corner = corner.map(|c| c.round() as i32);
        let eye =
            spawn(move || look(corner, &s, &open).map_err(|e| format!("the screen cannot be seen: {e}")));
        // Closed without a word if it fails.
        if opened.recv().is_err() {
            return Err(eye
                .join()
                .map_or("looking at the screen broke down".into(), |r| r.err().unwrap_or_default()));
        }
        let mut before = POINT::default();
        _ = unsafe { GetCursorPos(&mut before) };
        Ok(Self { process, before, stop, eye: Some(eye) })
    }
    /// `at` in pixels of the screen. Moves the real pointer.
    pub fn send(&self, kind: Kind, at: [f64; 2]) -> Result<(), String> {
        let at = at.map(|c| c.round() as i32);
        // The system wants 65536 steps over all screens together, and rounds down.
        let step = |v: i32, low, wide| {
            let (low, wide) = unsafe { (GetSystemMetrics(low), GetSystemMetrics(wide).max(1)) };
            (i64::from(v - low) * 65536 + i64::from(wide) - 1).div_euclid(i64::from(wide)) as i32
        };
        let button = match kind {
            Kind::Press => MOUSEEVENTF_LEFTDOWN,
            Kind::Release => MOUSEEVENTF_LEFTUP,
            Kind::Move | Kind::Drag => MOUSEEVENTF_MOVE,
        };
        let taken = mouse(MOUSEINPUT {
            dx: step(at[0], SM_XVIRTUALSCREEN, SM_CXVIRTUALSCREEN),
            dy: step(at[1], SM_YVIRTUALSCREEN, SM_CYVIRTUALSCREEN),
            dwFlags: MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK | button,
            ..Default::default()
        });
        if taken {
            Ok(())
        } else {
            Err("the system took no input. A program with more rights may be in front.".into())
        }
    }
    /// Where the pointer is, in pixels of the screen. The system does not say while the screen is locked.
    pub fn pointer(&self) -> Option<[f64; 2]> {
        let mut at = POINT::default();
        unsafe { GetCursorPos(&mut at) }.ok()?;
        Some([at.x, at.y].map(f64::from))
    }
    /// Whether the window is what lies in front there.
    pub fn over(&self, at: [f64; 2]) -> bool {
        let [x, y] = at.map(|c| c.round() as i32);
        let mut owner = 0;
        unsafe { GetWindowThreadProcessId(WindowFromPoint(POINT { x, y }), Some(&mut owner)) };
        owner == self.process
    }
    /// Whether the screen is still being watched.
    pub fn watched(&self) -> bool {
        self.eye.as_ref().is_some_and(|e| !e.is_finished())
    }
    pub fn seen(mut self) -> Result<Seen, String> {
        self.stop.store(true, SeqCst);
        let Some(eye) = self.eye.take() else { return Ok(vec![]) };
        eye.join().unwrap_or_else(|_| Err("looking at the screen broke down".into()))
    }
}
impl Drop for Outside {
    fn drop(&mut self) {
        self.stop.store(true, SeqCst);
        _ = unsafe { SetCursorPos(self.before.x, self.before.y) };
    }
}

/// Every picture of the desktop leaves one line of pixels. So many of them fit on one sheet, which is as high as a card
/// can have it. That is a bit more than two minutes at 120 pictures a second. Then comes the next sheet.
const LINES: usize = 16384;
/// One line through the mark from every new picture of the desktop. They are only read at the end, since reading waits
/// for the card, which the window is using.
fn look(corner: [i32; 2], stop: &AtomicBool, open: &mpsc::Sender<()>) -> windows::core::Result<Seen> {
    let wrong = |text: &str| windows::core::Error::new(windows::Win32::Foundation::E_FAIL, text);
    let second = ticks_a_second();
    let [width, height] = lag::MARK.map(|n| n as u32);
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
        let (adapter, output, low) = screen(&factory, corner).ok_or_else(|| wrong("no screen there"))?;
        let (mut device, mut context) = (None, None);
        D3D11CreateDevice(
            &adapter,
            D3D_DRIVER_TYPE_UNKNOWN,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_FLAG(0),
            None,
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            Some(&mut context),
        )?;
        let (device, context) = device.zip(context).ok_or_else(|| wrong("no device"))?;
        let desktop = output.DuplicateOutput(&device)?;
        let desc = desktop.GetDesc();
        if desc.Rotation.0 >= DXGI_MODE_ROTATION_ROTATE90.0 {
            return Err(wrong("the screen is turned, which this does not know how to read"));
        }
        if desc.ModeDesc.Format != DXGI_FORMAT_B8G8R8A8_UNORM {
            return Err(wrong("the desktop has colours that this does not know how to read"));
        }
        let shape = D3D11_TEXTURE2D_DESC {
            Width: width,
            Height: LINES as u32,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_STAGING,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            ..Default::default()
        };
        let sheet = || {
            let mut sheet = None;
            device.CreateTexture2D(&shape, None, Some(&mut sheet))?;
            sheet.ok_or_else(|| wrong("no memory for the pictures"))
        };
        let mut sheets = vec![sheet()?];
        let [left, top] = [corner[0] - low[0], corner[1] - low[1]].map(|v| v.max(0) as u32);
        let middle = top + height / 2;
        let line =
            D3D11_BOX { left, top: middle, front: 0, right: left + width, bottom: middle + 1, back: 1 };
        _ = open.send(());
        let mut seen: Seen = vec![];
        while !stop.load(SeqCst) {
            let (mut info, mut picture) = (DXGI_OUTDUPL_FRAME_INFO::default(), None);
            match desktop.AcquireNextFrame(50, &mut info, &mut picture) {
                Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => continue,
                other => other?,
            }
            // 0 if only the pointer moved.
            if let (Some(p), true) = (picture, info.LastPresentTime != 0) {
                let p: ID3D11Texture2D = p.cast()?;
                let (full, k) = (seen.len() / LINES, seen.len() % LINES);
                if full == sheets.len() {
                    sheets.push(sheet()?);
                }
                context.CopySubresourceRegion(&sheets[full], 0, 0, k as u32, 0, &p, 0, Some(&line));
                context.Flush();
                let at = info.LastPresentTime as f64 / second;
                seen.push(Sight { at, mark: None, of: info.AccumulatedFrames });
            }
            desktop.ReleaseFrame()?;
        }
        for (sheet, seen) in sheets.iter().zip(seen.chunks_mut(LINES)) {
            let mut map = D3D11_MAPPED_SUBRESOURCE::default();
            context.Map(sheet, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
            for (k, s) in seen.iter_mut().enumerate() {
                let start = map.pData.cast::<u8>().add(k * map.RowPitch as usize);
                // Of blue, green, red and nothing.
                s.mark = lag::read_mark(|x, _| *start.add(4 * x + 1));
            }
            context.Unmap(sheet, 0);
        }
        Ok(seen)
    }
}
/// The screen that shows this place, the card that it hangs on, and the place of its upper left corner.
fn screen(factory: &IDXGIFactory1, at: [i32; 2]) -> Option<(IDXGIAdapter1, IDXGIOutput1, [i32; 2])> {
    unsafe {
        for adapter in (0..).map_while(|k| factory.EnumAdapters1(k).ok()) {
            for output in (0..).map_while(|k| adapter.EnumOutputs(k).ok()) {
                let r = output.GetDesc().ok()?.DesktopCoordinates;
                if (r.left..r.right).contains(&at[0]) && (r.top..r.bottom).contains(&at[1]) {
                    return Some((adapter, output.cast().ok()?, [r.left, r.top]));
                }
            }
        }
        None
    }
}
