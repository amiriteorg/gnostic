//! What macOS knows about inputs and pictures. All times are in seconds of the clock that both are stamped with.
use block2::RcBlock;
use gnostic::desk::lag::Sight;
use objc2::{
    class,
    encode::{Encode, Encoding},
    msg_send,
    rc::autoreleasepool,
    runtime::{AnyObject, Imp, Sel},
    sel,
};
use std::{
    ffi::c_void,
    mem::transmute,
    ptr::{null, null_mut},
    sync::{
        Mutex, OnceLock, PoisonError,
        atomic::{AtomicBool, AtomicIsize, AtomicUsize, Ordering::SeqCst},
    },
    thread::{sleep, spawn},
    time::Duration,
};

#[link(name = "QuartzCore", kind = "framework")]
unsafe extern "C" {
    fn CACurrentMediaTime() -> f64;
}
#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {
    fn NSApplicationLoad() -> bool;
}
unsafe extern "C" {
    fn signal(which: i32, run: extern "C" fn(i32)) -> usize;
}
#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn CGMainDisplayID() -> u32;
    fn CGDisplayPixelsHigh(display: u32) -> usize;
    fn CGPreflightPostEventAccess() -> bool;
    fn CGEventCreateMouseEvent(source: *const c_void, kind: u32, at: Point, button: u32) -> *mut c_void;
    fn CGEventPost(tap: u32, event: *mut c_void);
    fn CGEventCreate(source: *const c_void) -> *mut c_void;
    fn CGEventGetLocation(event: *mut c_void) -> Point;
    fn CGWarpMouseCursorPosition(at: Point) -> i32;
    fn CFRelease(what: *mut c_void);
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Point {
    x: f64,
    y: f64,
}
unsafe impl Encode for Point {
    const ENCODING: Encoding = Encoding::Struct("CGPoint", &[f64::ENCODING, f64::ENCODING]);
}

pub fn now() -> f64 {
    unsafe { CACurrentMediaTime() }
}
/// The system says itself which picture it showed, so none has to carry a mark.
pub const MARKS: bool = false;
/// When the system got the event that the program is dealing with.
pub fn stamp() -> Option<f64> {
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let event: *mut AnyObject = msg_send![app, currentEvent];
        if event.is_null() { None } else { Some(msg_send![event, timestamp]) }
    }
}

type Next = unsafe extern "C-unwind" fn(*mut AnyObject, Sel) -> *mut AnyObject;
static NEXT: OnceLock<Next> = OnceLock::new();
static PICTURES: AtomicUsize = AtomicUsize::new(0);
static SHOWN: Mutex<Vec<(usize, f64)>> = Mutex::new(vec![]);

/// From now on every picture that the layer gives out to be drawn on tells when it was shown.
pub fn watch() {
    unsafe {
        // The system would pass on only the last of several moves, and the others would seem to have never been.
        let _: () = msg_send![class!(NSEvent), setMouseCoalescingEnabled: false];
        let method =
            class!(CAMetalLayer).instance_method(sel!(nextDrawable)).expect("a layer gives out pictures");
        NEXT.get_or_init(|| transmute::<Imp, Next>(method.implementation()));
        method.set_implementation(transmute::<Next, Imp>(next));
    }
}
unsafe extern "C-unwind" fn next(layer: *mut AnyObject, sel: Sel) -> *mut AnyObject {
    let Some(before) = NEXT.get() else { return null_mut() };
    let picture = unsafe { before(layer, sel) };
    if !picture.is_null() {
        let n = PICTURES.fetch_add(1, SeqCst) + 1;
        let told = RcBlock::new(move |picture: *mut AnyObject| {
            // 0 if it was never on the screen.
            let at: f64 = unsafe { msg_send![picture, presentedTime] };
            SHOWN.lock().unwrap_or_else(PoisonError::into_inner).push((n, at));
        });
        let _: () = unsafe { msg_send![picture, addPresentedHandler: &*told] };
    }
    picture
}
/// The number of the last picture given out.
pub fn picture() -> usize {
    PICTURES.load(SeqCst)
}
/// Which pictures were shown, and when.
pub fn shown() -> Vec<(usize, f64)> {
    SHOWN.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Press = 1,
    Release = 2,
    Move = 5,
    Drag = 6,
}
/// The number that the system gave to this program's window.
static WINDOW: AtomicIsize = AtomicIsize::new(0);
/// Known once [`covered`] was asked.
pub fn number() -> isize {
    WINDOW.load(SeqCst)
}
/// The window in front at a place, in points from the lower left corner of the screen.
fn front(at: Point) -> isize {
    unsafe { msg_send![class!(NSWindow), windowNumberAtPoint: at, belowWindowWithWindowNumber: 0isize] }
}
/// Whether something else lies over the window at a place, in points from its lower left corner.
pub fn covered(at: [f64; 2]) -> bool {
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let windows: *mut AnyObject = msg_send![app, windows];
        let own: *mut AnyObject = msg_send![windows, firstObject];
        if own.is_null() {
            return true;
        }
        let number: isize = msg_send![own, windowNumber];
        WINDOW.store(number, SeqCst);
        let there: Point = msg_send![own, convertPointToScreen: Point { x: at[0], y: at[1] }];
        front(there) != number
    }
}
/// Put an event into this program's own queue, `at` points from the lower left corner of its window.
pub fn post(kind: Kind, at: [f64; 2]) {
    autoreleasepool(|_| unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let event: *mut AnyObject = msg_send![
            class!(NSEvent),
            mouseEventWithType: kind as usize,
            location: Point { x: at[0], y: at[1] },
            modifierFlags: 0usize,
            timestamp: now(),
            windowNumber: WINDOW.load(SeqCst),
            context: null_mut::<AnyObject>(),
            eventNumber: 0isize,
            clickCount: 1isize,
            pressure: 1.0f32
        ];
        let _: () = msg_send![app, postEvent: event, atStart: false];
    });
}
/// Whether the system lets this program give inputs in this way. Asks without opening a dialog.
pub fn may(by: &str) -> Result<(), String> {
    if by != "system" {
        return Ok(());
    }
    if unsafe { CGPreflightPostEventAccess() } {
        // Without this a program that has no window is told of no other either.
        _ = unsafe { NSApplicationLoad() };
        return Ok(());
    }
    Err("macOS does not let this program act as a mouse. Whoever starts it needs the permission under System Settings, \
         Privacy & Security, Accessibility. Nothing was sent. With --by hand no permission is needed."
        .into())
}
/// Where the pointer is, in points from the upper left corner of the screen.
fn pointer() -> Option<Point> {
    unsafe {
        let event = CGEventCreate(null());
        (!event.is_null()).then(|| {
            let at = CGEventGetLocation(event);
            CFRelease(event);
            at
        })
    }
}
fn mouse(kind: Kind, at: Point) -> bool {
    unsafe {
        let event = CGEventCreateMouseEvent(null(), kind as u32, at, 0);
        if event.is_null() {
            return false;
        }
        // Where a mouse's events enter the system.
        CGEventPost(0, event);
        CFRelease(event);
    }
    true
}
/// Let go of the button wherever the pointer is.
pub fn let_go() {
    _ = mouse(Kind::Release, pointer().unwrap_or(Point { x: 0.0, y: 0.0 }));
}
static INTERRUPTED: AtomicBool = AtomicBool::new(false);
extern "C" fn interrupted(_: i32) {
    INTERRUPTED.store(true, SeqCst);
}
/// Do this first if somebody presses Ctrl+C or tells the program to end. Then it ends.
pub fn on_interrupt(run: fn()) {
    // SIGHUP, SIGINT and SIGTERM. Next to nothing may be done where they arrive.
    for which in [1, 2, 15] {
        unsafe { signal(which, interrupted) };
    }
    spawn(move || {
        while !INTERRUPTED.load(SeqCst) {
            sleep(Duration::from_millis(5));
        }
        run();
        std::process::exit(130);
    });
}
/// Acts as a mouse.
pub struct Outside {
    window: isize,
    before: Option<Point>,
}
impl Outside {
    pub fn new(_: u32, window: isize, _: [f64; 2]) -> Result<Self, String> {
        Ok(Self { window, before: pointer() })
    }
    /// `at` in points from the upper left corner of the screen. Moves the real pointer.
    pub fn send(&self, kind: Kind, at: [f64; 2]) -> Result<(), String> {
        let made = mouse(kind, Point { x: at[0], y: at[1] });
        made.then_some(()).ok_or("the system made no event".into())
    }
    pub fn pointer(&self) -> Option<[f64; 2]> {
        pointer().map(|p| [p.x, p.y])
    }
    /// Whether the window is what lies in front there.
    pub fn over(&self, at: [f64; 2]) -> bool {
        let high = unsafe { CGDisplayPixelsHigh(CGMainDisplayID()) } as f64;
        autoreleasepool(|_| front(Point { x: at[0], y: high - at[1] })) == self.window
    }
    /// The window hears itself what was shown.
    pub fn watched(&self) -> bool {
        true
    }
    pub fn seen(self) -> Result<Vec<Sight>, String> {
        Ok(vec![])
    }
}
impl Drop for Outside {
    fn drop(&mut self) {
        if let Some(at) = self.before {
            _ = unsafe { CGWarpMouseCursorPosition(at) };
        }
    }
}
