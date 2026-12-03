use crate::native::{self, Handle};
use std::cell::Cell;
use std::ops::Range;
use std::ptr::{NonNull, null, null_mut};
use windows::Win32::Foundation::{COLORREF, HANDLE, HWND, POINT, RECT, SIZE};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, COLOR_WINDOW,
    COLOR_WINDOWTEXT, CreateDIBSection, DIB_RGB_COLORS, DRAW_TEXT_FORMAT, DT_CALCRECT,
    DT_EDITCONTROL, DT_NOPREFIX, DT_WORDBREAK, DrawTextW, GdiFlush, GetMonitorInfoW, GetSysColor,
    HBITMAP, HDC, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint, SetBkMode, SetTextColor,
    TRANSPARENT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    SW_SHOWNOACTIVATE, ULW_ALPHA, UpdateLayeredWindow, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

const CLASS: &str = "VirtualDesktopRailDesktopNameTip";
const TEXT: DRAW_TEXT_FORMAT = DRAW_TEXT_FORMAT(DT_NOPREFIX.0 | DT_WORDBREAK.0 | DT_EDITCONTROL.0);
const OPAQUE: u32 = 0xff00_0000;

pub(super) struct Popup {
    window: Cell<Handle>,
    dark: bool,
}

impl Popup {
    pub fn new(dark: bool) -> Self {
        Self {
            window: Cell::new(null_mut()),
            dark,
        }
    }

    pub fn hide(&self) {
        let window = self.window.get();
        if !window.is_null() {
            unsafe { native::ShowWindow(window, 0) };
        }
    }

    pub fn show(&self, picker: Handle, font: Handle, point: POINT, row: Range<i32>, name: &str) {
        let mut monitor = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        unsafe {
            if !GetMonitorInfoW(
                MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST),
                &mut monitor,
            )
            .as_bool()
            {
                return;
            }
        }
        let Some(dc) = MemoryDc::new(font) else {
            return;
        };
        let dpi = unsafe { native::GetDpiForWindow(picker) }.max(96) as i32;
        let px = |dip| (dip * dpi + 48) / 96;
        let colors = Colors::current(self.dark);
        let shadow = if colors.high_contrast { 0 } else { px(5) };
        let x_pad = px(7);
        let y_pad = px(4);
        let work = monitor.rcWork;
        let text_limit = SIZE {
            cx: px(360).min(work.right - work.left - 2 * (shadow + x_pad)),
            cy: work.bottom - work.top - 2 * (shadow + y_pad),
        };
        let mut name = native::wide(name);
        let len = name.len() - 1;
        let Some(mut text) = rasterize_text(&dc, &mut name[..len], text_limit, colors) else {
            return;
        };
        let text_width = text.size.cx as usize;
        let face = opaque(colors.face);
        let text_pixels = text.pixels();
        let Some(ink) = ink_rows(text_pixels, text_width, face) else {
            return;
        };
        let text_height = ink.len() as i32;
        let width = text_width as i32 + 2 * x_pad;
        let height = (text_height + 2 * y_pad)
            .max(px(22))
            .min(work.bottom - work.top - 2 * shadow);
        let size = SIZE {
            cx: width + 2 * shadow,
            cy: height + 2 * shadow,
        };
        let Some(mut frame) = Surface::new(size) else {
            return;
        };
        paint_frame(&mut frame, colors, shadow, px(5), px(1));

        // Center the visible glyphs, then lower them slightly for optical balance.
        let left = (shadow + x_pad) as usize;
        let centered_top = (height - text_height) / 2;
        let optical_offset_px = 2;
        let top = (shadow + centered_top + optical_offset_px) as usize;
        let frame_width = size.cx as usize;
        let frame_pixels = frame.pixels();
        for (dy, sy) in ink.enumerate() {
            let src = sy * text_width;
            let dst = (top + dy) * frame_width + left;
            frame_pixels[dst..dst + text_width]
                .copy_from_slice(&text_pixels[src..src + text_width]);
        }

        let position = popup_position(point, row, work, size, px(12), px(4), px(18));
        let mut window = self.window.get();
        if window.is_null() {
            window = create_window(picker, position);
            if window.is_null() {
                return;
            }
            self.window.set(window);
        }
        if frame.present(&dc, window, position) {
            unsafe {
                native::SetWindowTextW(window, name.as_ptr());
                native::ShowWindow(window, SW_SHOWNOACTIVATE.0);
            }
        }
    }
}

fn popup_position(
    point: POINT,
    row: Range<i32>,
    work: RECT,
    size: SIZE,
    x_gap: i32,
    row_gap: i32,
    pointer_height: i32,
) -> POINT {
    let right = point.x + x_gap;
    let left = point.x - x_gap - size.cx;
    let x = if right + size.cx > work.right && left >= work.left {
        left
    } else {
        right
    };
    let below = (point.y + pointer_height).max(row.end + row_gap);
    let above = row.start - row_gap - size.cy;
    let y = if below + size.cy <= work.bottom {
        below
    } else if above >= work.top || row.start - work.top > work.bottom - row.end {
        above
    } else {
        below
    };
    POINT {
        x: x.clamp(work.left, work.right - size.cx),
        y: y.clamp(work.top, work.bottom - size.cy),
    }
}

#[derive(Clone, Copy)]
struct Colors {
    face: COLORREF,
    text: COLORREF,
    border: COLORREF,
    high_contrast: bool,
}

impl Colors {
    fn current(dark: bool) -> Self {
        let high_contrast = crate::ui::high_contrast();
        let (face, text, border) = if high_contrast {
            let face = unsafe { GetSysColor(COLOR_WINDOW) };
            let text = unsafe { GetSysColor(COLOR_WINDOWTEXT) };
            (face, text, text)
        } else if dark {
            (0x00292929, 0x00f5f5f5, 0x00545454)
        } else {
            (0x00fafafa, 0x00202020, 0x00d0d0d0)
        };
        Self {
            face: COLORREF(face),
            text: COLORREF(text),
            border: COLORREF(border),
            high_contrast,
        }
    }
}

fn opaque(color: COLORREF) -> u32 {
    OPAQUE | (color.0.swap_bytes() >> 8)
}

fn rasterize_text(dc: &MemoryDc, text: &mut [u16], limit: SIZE, colors: Colors) -> Option<Surface> {
    if limit.cx <= 0 || limit.cy <= 0 {
        return None;
    }
    let mut measured = RECT {
        right: limit.cx,
        ..Default::default()
    };
    unsafe { DrawTextW(HDC(dc.0), text, &mut measured, TEXT | DT_CALCRECT) };
    let size = SIZE {
        cx: measured.right.min(limit.cx),
        cy: measured.bottom.min(limit.cy),
    };
    let mut raster = Surface::new(size)?;
    raster.pixels().fill(opaque(colors.face));
    let mut rect = RECT {
        right: size.cx,
        bottom: size.cy,
        ..Default::default()
    };
    unsafe {
        let previous = native::SelectObject(dc.0, raster.bitmap.0);
        SetBkMode(HDC(dc.0), TRANSPARENT);
        SetTextColor(HDC(dc.0), colors.text);
        DrawTextW(HDC(dc.0), text, &mut rect, TEXT);
        // Synchronize GDI before scanning or changing the DIB from Rust.
        let _ = GdiFlush();
        native::SelectObject(dc.0, previous);
    }
    // GDI may leave the alpha byte undefined. Text sits on an opaque face.
    for pixel in raster.pixels() {
        *pixel |= OPAQUE;
    }
    Some(raster)
}

fn ink_rows(pixels: &[u32], width: usize, face: u32) -> Option<Range<usize>> {
    let mut rows = pixels.chunks_exact(width);
    let has_ink = |row: &[u32]| row.iter().any(|pixel| *pixel != face);
    let top = rows.clone().position(has_ink)?;
    let last = rows.rposition(has_ink)?;
    Some(top..last + 1)
}

fn paint_frame(surface: &mut Surface, colors: Colors, shadow: i32, radius: i32, border: i32) {
    let width = surface.size.cx;
    let height = surface.size.cy;
    let half_width = width as f32 * 0.5 - shadow as f32;
    let half_height = height as f32 * 0.5 - shadow as f32;
    let radius = (radius as f32).min(half_width).min(half_height);
    let border = border as f32;
    let face = opaque(colors.face);
    let edge = opaque(colors.border);
    let shadow_offset = shadow as f32 * 0.3;
    let shadow_blur = shadow as f32 - shadow_offset;
    for (y, row) in surface
        .pixels()
        .chunks_exact_mut(width as usize)
        .enumerate()
    {
        let y = y as f32 + 0.5 - height as f32 * 0.5;
        for (x, pixel) in row.iter_mut().enumerate() {
            let x = x as f32 + 0.5 - width as f32 * 0.5;
            let dx = x.abs() - half_width + radius;
            let distance = |y: f32| {
                let dy = y.abs() - half_height + radius;
                dx.max(0.).hypot(dy.max(0.)) + dx.max(dy).min(0.) - radius
            };
            let body = distance(y);
            let fill = (0.5 - body - border).clamp(0., 1.);
            if fill >= 1. {
                *pixel = face;
                continue;
            }
            let coverage = (0.5 - body).clamp(0., 1.);
            let shade = if shadow > 0 && coverage < 1. {
                let falloff = (1. - distance(y - shadow_offset) / shadow_blur).clamp(0., 1.);
                0.19 * falloff * falloff
            } else {
                0.
            };
            // The shadow is black, so only its coverage contributes to alpha.
            let alpha = coverage + (1. - coverage) * shade;
            let edge_coverage = coverage - fill;
            let mut color = ((255. * alpha).round() as u32) << 24;
            for shift in [0, 8, 16] {
                let bg = ((face >> shift) & 255) as f32;
                let fg = ((edge >> shift) & 255) as f32;
                color |= ((bg * fill + fg * edge_coverage).round() as u32) << shift;
            }
            *pixel = color;
        }
    }
}

struct MemoryDc(Handle);

impl MemoryDc {
    fn new(font: Handle) -> Option<Self> {
        let dc = unsafe { native::CreateCompatibleDC(null_mut()) };
        if dc.is_null() {
            return None;
        }
        unsafe { native::SelectObject(dc, font) };
        Some(Self(dc))
    }
}

impl Drop for MemoryDc {
    fn drop(&mut self) {
        unsafe { native::DeleteDC(self.0) };
    }
}

struct Surface {
    bitmap: HBITMAP,
    bits: NonNull<u32>,
    size: SIZE,
}

impl Surface {
    fn new(size: SIZE) -> Option<Self> {
        if size.cx <= 0 || size.cy <= 0 {
            return None;
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size.cx,
                biHeight: -size.cy,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = null_mut();
        let bitmap = unsafe {
            CreateDIBSection(
                HDC::default(),
                &info,
                DIB_RGB_COLORS,
                &mut bits,
                HANDLE::default(),
                0,
            )
        }
        .ok()?;
        let Some(bits) = NonNull::new(bits.cast()) else {
            unsafe { native::DeleteObject(bitmap.0) };
            return None;
        };
        Some(Self { bitmap, bits, size })
    }

    fn pixels(&mut self) -> &mut [u32] {
        unsafe {
            std::slice::from_raw_parts_mut(
                self.bits.as_ptr(),
                self.size.cx as usize * self.size.cy as usize,
            )
        }
    }

    fn present(&self, dc: &MemoryDc, window: Handle, position: POINT) -> bool {
        unsafe {
            let previous = native::SelectObject(dc.0, self.bitmap.0);
            let result = UpdateLayeredWindow(
                HWND(window),
                HDC::default(),
                Some(&position),
                Some(&self.size),
                HDC(dc.0),
                Some(&POINT::default()),
                COLORREF(0),
                Some(&BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    SourceConstantAlpha: 255,
                    AlphaFormat: AC_SRC_ALPHA as u8,
                    ..Default::default()
                }),
                ULW_ALPHA,
            );
            native::SelectObject(dc.0, previous);
            result.is_ok()
        }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe { native::DeleteObject(self.bitmap.0) };
    }
}

fn create_window(picker: Handle, point: POINT) -> Handle {
    unsafe {
        let class = native::wide(CLASS);
        let instance = native::GetModuleHandleW(null());
        native::RegisterClassExW(&native::WindowClass {
            size: size_of::<native::WindowClass>() as u32,
            style: 0,
            procedure: Some(native::DefWindowProcW),
            class_extra: 0,
            window_extra: 0,
            instance,
            icon: null_mut(),
            cursor: null_mut(),
            background: null_mut(),
            menu_name: null(),
            class_name: class.as_ptr(),
            small_icon: null_mut(),
        });
        // The entire layered surface passes pointer input through, including the shadow.
        native::CreateWindowExW(
            (WS_EX_LAYERED
                | WS_EX_TRANSPARENT
                | WS_EX_NOACTIVATE
                | WS_EX_TOOLWINDOW
                | WS_EX_TOPMOST)
                .0,
            class.as_ptr(),
            null(),
            WS_POPUP.0,
            point.x,
            point.y,
            0,
            0,
            picker,
            null_mut(),
            instance,
            null_mut(),
        )
    }
}
