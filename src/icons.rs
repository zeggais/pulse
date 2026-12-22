use eframe::egui::ColorImage;
use objc2_app_kit::NSWorkspace;
use objc2_core_graphics::{CGBitmapContextCreate, CGColorSpace, CGContext, CGImageAlphaInfo};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

/// Read the same bundle icon Finder displays, at Retina resolution.
pub fn app_icon(path: &str) -> Option<ColorImage> {
    const SIDE: usize = 64;
    let icon = NSWorkspace::sharedWorkspace().iconForFile(&NSString::from_str(path));
    let rect = NSRect::new(
        NSPoint::new(0.0, 0.0),
        NSSize::new(SIDE as f64, SIDE as f64),
    );
    let mut proposed = rect;
    // SAFETY: AppKit may update the local rectangle. No hints are passed.
    let image = unsafe { icon.CGImageForProposedRect_context_hints(&mut proposed, None, None) }?;
    let rgb = CGColorSpace::new_device_rgb()?;
    let mut rgba = [0u8; SIDE * SIDE * 4];
    // SAFETY: Each row holds SIDE RGBA pixels. The context is dropped before
    // we read the buffer, which stays in place for the whole draw.
    let ctx = unsafe {
        CGBitmapContextCreate(
            rgba.as_mut_ptr().cast(),
            SIDE,
            SIDE,
            8,
            SIDE * 4,
            Some(&rgb),
            CGImageAlphaInfo::PremultipliedLast.0,
        )
    }?;
    CGContext::draw_image(Some(&ctx), rect, Some(&image));
    drop(ctx);
    Some(ColorImage::from_rgba_premultiplied([SIDE; 2], &rgba))
}
