//! Single-frame article fallback for browsers without WebGL 2.
use nelinka::animation::{paint::Painter, poses};
use std::cell::{OnceCell, RefCell};

thread_local! {
    static PARTS: RefCell<Vec<u8>> = RefCell::new(vec![0;456*884*4]);
    static PAINTER: OnceCell<Painter> = const { OnceCell::new() };
    static OUTPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Fill once with the packed RGBA image before drawing the first pose.
#[unsafe(no_mangle)]
pub extern "C" fn parts() -> *mut u8 {
    PARTS.with_borrow_mut(Vec::as_mut_ptr)
}

/// Straight RGBA pixels remain valid until the next draw.
#[unsafe(no_mangle)]
pub extern "C" fn draw(index: usize) -> *const u8 {
    let frame = PAINTER.with(|cell| {
        cell.get_or_init(|| {
            let pixels = PARTS.with_borrow_mut(std::mem::take);
            Painter::new(&image::RgbaImage::from_raw(456, 884, pixels).unwrap())
        })
        .draw(&poses()[index])
    });
    OUTPUT.with_borrow_mut(|out| {
        out.clear();
        for pixel in frame.pixels() {
            let p = pixel.demultiply();
            out.extend_from_slice(&[p.red(), p.green(), p.blue(), p.alpha()]);
        }
        out.as_ptr()
    })
}
