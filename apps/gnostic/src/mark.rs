//! The mark, drawn from the vector files of the brand kit at the size in which it is needed.
use egui::{Color32, ColorImage, Pos2};
use vello_cpu::{
    Pixmap, RenderContext, RenderSettings, Resources,
    kurbo::{Affine, BezPath, Rect, Shape},
    peniko::{Color, Fill},
};

/// The value of an attribute of one tag.
fn of<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let from = tag.find(&format!(" {name}=\""))? + name.len() + 3;
    tag[from..].split('"').next()
}
fn number(tag: &str, name: &str) -> f64 {
    of(tag, name).and_then(|v| v.parse().ok()).unwrap_or(0.0)
}
/// "translate(136 42) scale(0.4)": all that the kit uses.
fn moved(tag: &str) -> Affine {
    let mut all = Affine::IDENTITY;
    for part in of(tag, "transform").unwrap_or("").split(')') {
        let Some((what, by)) = part.trim().split_once('(') else { continue };
        let by: Vec<f64> = by.split([' ', ',']).filter_map(|v| v.parse().ok()).collect();
        all *= match (what, &by[..]) {
            ("translate", [x, y]) => Affine::translate((*x, *y)),
            ("scale", [s]) => Affine::scale(*s),
            _ => continue,
        };
    }
    all
}
/// Every filled shape of a file in its own units, with its colour.
fn shapes(file: &str) -> Vec<(BezPath, [u8; 3])> {
    let mut out = vec![];
    // Groups that are open, with where they put things and how they fill them.
    let mut groups = vec![(Affine::IDENTITY, "#000000")];
    for tag in file.split('<').skip(1) {
        let (at, fill) = groups[groups.len() - 1];
        let (at, fill) = (at * moved(tag), of(tag, "fill").unwrap_or(fill));
        let path = match tag.split([' ', '>']).next() {
            Some("g") => {
                groups.push((at, fill));
                continue;
            }
            Some("/g") => {
                groups.pop();
                continue;
            }
            Some("rect") => {
                let [x, y, w, h] = ["x", "y", "width", "height"].map(|n| number(tag, n));
                Rect::new(x, y, x + w, y + h).to_path(0.1)
            }
            Some("path") => BezPath::from_svg(of(tag, "d").unwrap_or("")).unwrap_or_default(),
            _ => continue,
        };
        let c = u32::from_str_radix(fill.trim_start_matches('#'), 16).unwrap_or(0).to_be_bytes();
        out.push((at * path, [c[1], c[2], c[3]]));
    }
    out
}
/// A file of the kit, `scale` pixels for each of its units, from `corner` on.
pub fn draw(file: &str, size: [u16; 2], corner: Pos2, scale: f32) -> ColorImage {
    let to = Affine::scale(scale as f64) * Affine::translate((-corner.x as f64, -corner.y as f64));
    let mut ink =
        RenderContext::new_with(size[0], size[1], RenderSettings { num_threads: 0, ..Default::default() });
    ink.set_fill_rule(Fill::EvenOdd);
    ink.set_transform(to);
    for (path, [r, g, b]) in shapes(file) {
        ink.set_paint(Color::from_rgb8(r, g, b));
        ink.fill_path(&path);
    }
    ink.flush();
    let mut out = Pixmap::new(size[0], size[1]);
    ink.render(&mut out, &mut Resources::new());
    let points = out.data().iter().map(|p| Color32::from_rgba_premultiplied(p.r, p.g, p.b, p.a)).collect();
    ColorImage::new(size.map(usize::from), points)
}

/// The icon as the window gets it, `side` pixels wide. The kit has a drawing of its own for small sizes.
#[cfg(not(target_arch = "wasm32"))]
fn icon(side: u16) -> Option<winit::window::Icon> {
    let (file, wide) = if side <= 32 {
        (include_str!("../../../assets/icon.svg"), 128.0)
    } else {
        (include_str!("../../../assets/app-icon.svg"), 144.0)
    };
    let image = draw(file, [side, side], Pos2::ZERO, side as f32 / wide);
    winit::window::Icon::from_rgba(image.as_raw().to_vec(), side.into(), side.into()).ok()
}
/// A window that carries the icon, where windows have one.
#[cfg(not(target_arch = "wasm32"))]
pub fn sign(look: winit::window::WindowAttributes) -> winit::window::WindowAttributes {
    if cfg!(target_os = "macos") {
        return look;
    }
    #[cfg(windows)]
    let look = winit::platform::windows::WindowAttributesExtWindows::with_taskbar_icon(look, icon(256));
    look.with_window_icon(icon(32))
}
/// The icon with as much room around it as others leave in the Dock. The system reads the file itself.
#[cfg(target_os = "macos")]
fn dock_file() -> String {
    include_str!("../../../assets/app-icon.svg").replace("\"0 0 144 144\"", "\"-17.5 -17.5 179 179\"")
}
/// On the Mac a program has its icon in the Dock and not on its windows.
#[cfg(target_os = "macos")]
pub fn dock() {
    use objc2::{AnyThread, MainThreadMarker};
    use objc2_app_kit::{NSApplication, NSImage};
    use objc2_foundation::NSData;
    let Some(main) = MainThreadMarker::new() else { return };
    if let Some(image) = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(dock_file().as_bytes()))
    {
        // Safety: the image is there, and this is the main thread.
        unsafe { NSApplication::sharedApplication(main).setApplicationIconImage(Some(&image)) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_the_files_of_the_kit() {
        let lockup = shapes(include_str!("../../../assets/lockup-white.svg"));
        // The mark, its inner square and seven letters, all in one ink.
        assert_eq!(lockup.len(), 9);
        assert!(lockup.iter().all(|s| s.1 == [255; 3]));
        let all = lockup.iter().map(|s| s.0.bounding_box()).reduce(|a, b| a.union(b)).unwrap();
        assert_eq!((all.x0, all.y0, all.y1), (18.0, 18.0, 106.0));
        assert!((all.x1 - 418.0).abs() < 0.5, "{all:?}");
    }
    #[test]
    fn draws_the_mark_in_its_proportions() {
        for (file, wide, [outer, tip, inner]) in [
            (include_str!("../../../assets/icon.svg"), 128.0, [96.0, 72.96, 19.2]),
            (include_str!("../../../assets/app-icon.svg"), 144.0, [88.0, 70.0, 22.0]),
        ] {
            let k = 4.0;
            let side = (wide * k) as u16;
            let image = draw(file, [side, side], Pos2::ZERO, k);
            let row = &image.pixels()[side as usize * (side as usize / 2)..][..side as usize];
            let black = |c: &Color32| *c == Color32::BLACK;
            assert!(row.iter().all(|c| c.a() == 255));
            assert_eq!(row[0], Color32::from_rgb(0xff, 0xac, 0));
            // Along the middle: the square, less the diamond in it, and the square in that.
            let want = k * (outer - tip + inner);
            let got = row.iter().filter(|c| black(c)).count() as f32;
            assert!((got - want).abs() <= 4.0, "{got} for {want}");
        }
    }
}
