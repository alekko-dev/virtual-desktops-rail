//! DPI-sized grab cursors. Windows has no stock open/closed-hand cursor pair.
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateDIBSection, DIB_RGB_COLORS,
    DeleteObject, GetDC, GetDIBits, GetObjectW, HBITMAP, HDC, ReleaseDC,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, DestroyCursor, GetIconInfo, HCURSOR, HICON, ICONINFO, IDC_ARROW, IDC_HAND,
    LoadCursorW, SetCursor,
};

pub struct GrabCursors {
    open: Option<HCURSOR>,
    closed: Option<HCURSOR>,
}

impl GrabCursors {
    pub fn new() -> Self {
        let style = pointer_style();
        Self {
            open: make_cursor(&style, false),
            closed: make_cursor(&style, true),
        }
    }

    pub fn set(&self, dragging: bool) {
        let cursor = if dragging { self.closed } else { self.open };
        unsafe {
            SetCursor(cursor.unwrap_or_else(|| LoadCursorW(None, IDC_ARROW).unwrap_or_default()));
        }
    }
}

impl Drop for GrabCursors {
    fn drop(&mut self) {
        unsafe {
            // Never leave an owned cursor selected when releasing its handle.
            SetCursor(LoadCursorW(None, IDC_ARROW).unwrap_or_default());
            for cursor in [self.open, self.closed].into_iter().flatten() {
                let _ = DestroyCursor(cursor);
            }
        }
    }
}

fn make_cursor(style: &CursorStyle, closed: bool) -> Option<HCURSOR> {
    let size = style.size;
    let art_scale = style.height as f64 * 32. / (size as f64 * 26.);
    // Use the stock pointing cursor palette and occupied height, retaining our shape.
    // Coordinates and the palm hotspot share a 32-DIP canvas for both states.
    let open = [
        (10., 28.),
        (9., 24.),
        (5., 19.),
        (3., 16.),
        (3., 14.),
        (5., 13.),
        (7., 14.),
        (10., 17.),
        (8., 8.),
        (8., 5.),
        (10., 4.),
        (12., 5.),
        (13., 12.),
        (13., 3.),
        (15., 2.),
        (17., 3.),
        (17., 12.),
        (18., 5.),
        (20., 4.),
        (22., 5.),
        (21., 14.),
        (23., 9.),
        (25., 9.),
        (26., 11.),
        (24., 21.),
        (22., 25.),
        (22., 28.),
    ];
    let fist = [
        (10., 28.),
        (9., 24.),
        (6., 21.),
        (5., 18.),
        (6., 16.),
        (8., 16.),
        (9., 18.),
        (8., 12.),
        (9., 10.),
        (12., 10.),
        (13., 11.),
        (14., 9.),
        (17., 9.),
        (18., 10.),
        (20., 10.),
        (22., 12.),
        (24., 12.),
        (25., 14.),
        (24., 21.),
        (22., 25.),
        (22., 28.),
    ];
    let corners: &[(f64, f64)] = if closed { &fist } else { &open };
    let mut outline = Vec::with_capacity(corners.len() * 8);
    for (i, b) in corners.iter().enumerate() {
        let a = corners[(i + corners.len() - 1) % corners.len()];
        let c = corners[(i + 1) % corners.len()];
        // Round each corner with a quadratic curve, retaining the finger valleys.
        let start = (b.0 * 0.75 + a.0 * 0.25, b.1 * 0.75 + a.1 * 0.25);
        let end = (b.0 * 0.75 + c.0 * 0.25, b.1 * 0.75 + c.1 * 0.25);
        for step in 0..8 {
            let t = step as f64 / 7.;
            let u = 1. - t;
            let x = u * u * start.0 + 2. * u * t * b.0 + t * t * end.0;
            let y = u * u * start.1 + 2. * u * t * b.1 + t * t * end.1;
            // Keep the palm hotspot fixed across the open and closed states.
            outline.push((16. + (x - 16.) * art_scale, 16. + (y - 16.) * art_scale));
        }
    }
    let pixels = rasterize(style, &outline, closed, art_scale);
    from_pixels(size, &pixels)
}

// Supersampled scanline fill avoids both jagged 1-bit edges and repeated polygon
// queries per pixel. Work is bounded even for enlarged system cursor sizes.
fn rasterize(style: &CursorStyle, outline: &[(f64, f64)], closed: bool, art_scale: f64) -> Vec<u8> {
    let size = style.size;
    const SAMPLES: usize = 4;
    let high = size * SAMPLES;
    let factor = high as f64 / 32.;
    let mut mask = vec![false; high * high];
    for y in 0..high {
        let py = (y as f64 + 0.5) / factor;
        let mut crossings = Vec::new();
        for (a, b) in outline.iter().zip(outline.iter().cycle().skip(1)) {
            if (a.1 > py) != (b.1 > py) {
                crossings.push((a.0 + (py - a.1) * (b.0 - a.0) / (b.1 - a.1)) * factor);
            }
        }
        crossings.sort_by(f64::total_cmp);
        for pair in crossings.as_chunks::<2>().0 {
            let start = (pair[0] - 0.5).ceil().max(0.) as usize;
            let end = ((pair[1] - 0.5).ceil().max(0.) as usize).min(high);
            mask[y * high + start.min(high)..y * high + end].fill(true);
        }
    }
    let radius = (0.7 * factor).round().max(1.) as isize;
    let covered = |x: isize, y: isize| {
        x >= 0
            && y >= 0
            && x < high as isize
            && y < high as isize
            && mask[y as usize * high + x as usize]
    };
    let mut pixels = vec![0; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let mut alpha = 0u32;
            let mut color = [0u32; 3];
            for sy in 0..SAMPLES {
                for sx in 0..SAMPLES {
                    let hx = (x * SAMPLES + sx) as isize;
                    let hy = (y * SAMPLES + sy) as isize;
                    if !covered(hx, hy) {
                        continue;
                    }
                    let interior = [(radius, 0), (-radius, 0), (0, radius), (0, -radius)]
                        .iter()
                        .all(|(dx, dy)| covered(hx + dx, hy + dy));
                    let px = ((hx as f64 + 0.5) / factor - 16.) / art_scale + 16.;
                    let py = ((hy as f64 + 0.5) / factor - 16.) / art_scale + 16.;
                    let crease = closed
                        && (12.0..15.5).contains(&py)
                        && [12., 17., 21.].iter().any(|line| (px - line).abs() < 0.45);
                    alpha += 255;
                    let sample = if interior && !crease {
                        style.fill
                    } else {
                        style.edge
                    };
                    for channel in 0..3 {
                        color[channel] += u32::from(sample[channel]);
                    }
                }
            }
            let offset = (y * size + x) * 4;
            let samples = (SAMPLES * SAMPLES) as u32;
            // Averaging transparent black with covered samples produces premultiplied BGRA.
            for channel in 0..3 {
                pixels[offset + channel] = (color[channel] / samples) as u8;
            }
            pixels[offset + 3] = (alpha / samples) as u8;
        }
    }
    pixels
}

fn from_pixels(size: usize, pixels: &[u8]) -> Option<HCURSOR> {
    struct Bitmap(HBITMAP);
    impl Drop for Bitmap {
        fn drop(&mut self) {
            let _ = unsafe { DeleteObject(self.0) };
        }
    }
    unsafe {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size as i32,
                biHeight: -(size as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let color = Bitmap(
            CreateDIBSection(
                HDC::default(),
                &info,
                DIB_RGB_COLORS,
                &mut bits,
                HANDLE::default(),
                0,
            )
            .ok()?,
        );
        if bits.is_null() {
            return None;
        }
        std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits.cast(), pixels.len());
        let mask_bytes = vec![0u8; size.div_ceil(16) * 2 * size];
        let mask = Bitmap(CreateBitmap(
            size as i32,
            size as i32,
            1,
            1,
            Some(mask_bytes.as_ptr().cast()),
        ));
        if mask.0.is_invalid() {
            return None;
        }
        CreateIconIndirect(&ICONINFO {
            fIcon: false.into(),
            xHotspot: (size / 2) as u32,
            yHotspot: (size / 2) as u32,
            hbmColor: color.0,
            hbmMask: mask.0,
        })
        .ok()
        .map(|cursor| HCURSOR(cursor.0))
    }
}

struct CursorStyle {
    size: usize,
    height: usize,
    edge: [u8; 3],
    fill: [u8; 3],
}

// The name label loads IDC_HAND without applying monitor DPI scaling. Query that
// exact shared resource, rather than scaling a custom cursor a second time.
fn pointer_style() -> CursorStyle {
    let mut style = CursorStyle {
        size: 32,
        height: 24,
        edge: [0; 3],
        fill: [255; 3],
    };
    unsafe {
        let Ok(cursor) = LoadCursorW(None, IDC_HAND) else {
            return style;
        };
        let mut info = ICONINFO::default();
        if GetIconInfo(HICON(cursor.0), &mut info).is_err() {
            return style;
        }
        let mut bitmap = BITMAP::default();
        let has_color = !info.hbmColor.is_invalid();
        let queried = GetObjectW(
            if has_color {
                info.hbmColor
            } else {
                info.hbmMask
            },
            std::mem::size_of::<BITMAP>() as i32,
            Some((&mut bitmap as *mut BITMAP).cast()),
        );
        if queried != 0 && (1..=256).contains(&bitmap.bmWidth) {
            style.size = bitmap.bmWidth as usize;
            style.height = style.size * 3 / 4;
            if !has_color && bitmap.bmHeight == bitmap.bmWidth * 2 {
                let mut header = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: bitmap.bmWidth,
                        biHeight: -bitmap.bmHeight,
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: BI_RGB.0,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                let plane_bytes = style.size * style.size * 4;
                let mut pixels = vec![0u8; plane_bytes * 2];
                let dc = GetDC(None);
                let read = GetDIBits(
                    dc,
                    info.hbmMask,
                    0,
                    bitmap.bmHeight as u32,
                    Some(pixels.as_mut_ptr().cast()),
                    &mut header,
                    DIB_RGB_COLORS,
                );
                ReleaseDC(None, dc);
                if read != 0 {
                    let visible: Vec<_> = (0..style.size * style.size)
                        .filter(|i| pixels[i * 4] == 0 || pixels[plane_bytes + i * 4] != 0)
                        .collect();
                    if let (Some(first), Some(last)) = (visible.first(), visible.last()) {
                        style.height = last / style.size - first / style.size + 1;
                    }
                }
            }
            if has_color && bitmap.bmHeight == bitmap.bmWidth {
                let mut header = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: bitmap.bmWidth,
                        biHeight: -bitmap.bmHeight,
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: BI_RGB.0,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                let mut pixels = vec![0u8; style.size * style.size * 4];
                let dc = GetDC(None);
                let read = GetDIBits(
                    dc,
                    info.hbmColor,
                    0,
                    style.size as u32,
                    Some(pixels.as_mut_ptr().cast()),
                    &mut header,
                    DIB_RGB_COLORS,
                );
                ReleaseDC(None, dc);
                if read != 0 {
                    let opaque: Vec<_> = pixels
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .enumerate()
                        .filter(|(_, p)| p[3] >= 240)
                        .collect();
                    if let (Some(first), Some(last)) = (opaque.first(), opaque.last()) {
                        style.height = last.0 / style.size - first.0 / style.size + 1;
                        let brightness = |p: &&(usize, &[u8; 4])| {
                            u32::from(p.1[0]) + u32::from(p.1[1]) + u32::from(p.1[2])
                        };
                        if let Some((_, p)) = opaque.iter().min_by_key(brightness) {
                            style.edge.copy_from_slice(&p[..3]);
                        }
                        if let Some((_, p)) = opaque.iter().max_by_key(brightness) {
                            style.fill.copy_from_slice(&p[..3]);
                        }
                    }
                }
            }
        }
        // GetIconInfo returns owned bitmap copies, but the stock cursor is shared.
        if !info.hbmColor.is_invalid() {
            let _ = DeleteObject(info.hbmColor);
        }
        if !info.hbmMask.is_invalid() {
            let _ = DeleteObject(info.hbmMask);
        }
    }
    style
}
