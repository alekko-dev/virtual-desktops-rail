//! Settings retains native controls and input in both Windows app color modes.
use super::{DONE, SETTINGS_DARK, SETTINGS_FOOTER_Y, SETTINGS_LAYOUT_DPI, fill, settings_px};
use crate::native::{self, Handle, Rect};
use windows::Win32::Foundation::{BOOL, COLORREF, HWND, RECT};
use windows::Win32::Graphics::{Dwm::*, Gdi::*};
use windows::Win32::UI::{Controls::*, WindowsAndMessaging::*};
use windows::core::{PCWSTR, w};

const BODY: u32 = 0x00202020;
const FOOTER: u32 = 0x00292929;
const TEXT: u32 = 0x00f5f5f5;
const MUTED: u32 = 0x00b5b5b5;
const ACCENT: u32 = 0x00ffd099;
const BORDER: u32 = 0x00868686;
const SEPARATOR: i32 = 6106;
const NOTICE: i32 = 6109;

pub(super) fn refresh(window: Handle) {
    let dark = crate::theme::dark() && !super::high_contrast();
    let hwnd = HWND(window);
    unsafe {
        let previous = native::SetWindowLongPtrW(window, SETTINGS_DARK, dark as isize);
        let flag = BOOL::from(dark);
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&flag as *const BOOL).cast(),
            size_of::<BOOL>() as u32,
        );
        if (previous != 0) != dark {
            let separator = super::GetDlgItem(window, SEPARATOR);
            // In dark mode, background painting draws the line in the same position.
            let _ = ShowWindow(HWND(separator), if dark { SW_HIDE } else { SW_SHOWNA });
            let notice = HWND(super::GetDlgItem(window, NOTICE));
            let _ = SetWindowTheme(
                notice,
                if dark {
                    w!("DarkMode_Explorer")
                } else {
                    PCWSTR::null()
                },
                PCWSTR::null(),
            );
        }
        redraw(hwnd);
    }
}

pub(super) fn redraw(window: HWND) {
    unsafe {
        let _ = RedrawWindow(
            window,
            None,
            None,
            RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN,
        );
    }
}

// These messages can arrive while layout or synchronization holds the App borrow.
pub(super) unsafe fn paint(
    window: Handle,
    message: u32,
    wparam: usize,
    lparam: isize,
) -> Option<isize> {
    unsafe {
        let dark = native::GetWindowLongPtrW(window, SETTINGS_DARK) != 0;
        let dpi = || {
            let layout = native::GetWindowLongPtrW(window, SETTINGS_LAYOUT_DPI) as i32;
            if layout > 0 {
                layout
            } else {
                native::GetDpiForWindow(window).max(96) as i32
            }
        };
        let dc = HDC(wparam as *mut _);
        match message {
            WM_CTLCOLORBTN | WM_CTLCOLORSTATIC => {
                let id = GetDlgCtrlID(HWND(lparam as Handle));
                let footer = matches!(id, 6100 | 6107 | 6108 | NOTICE);
                let ready = id == 6107 && native::GetWindowLongPtrW(lparam as Handle, -21) != 0;
                let text = match (dark, id) {
                    (true, 6107) => {
                        if ready {
                            0x009cd579
                        } else {
                            0x006bc6ff
                        }
                    }
                    (true, 6108) => MUTED,
                    (true, _) => TEXT,
                    (false, 6107) => {
                        if ready {
                            0x00438320
                        } else {
                            0x000078ad
                        }
                    }
                    (false, 6108) => GetSysColor(COLOR_GRAYTEXT),
                    (false, _) => GetSysColor(COLOR_WINDOWTEXT),
                };
                SetTextColor(dc, COLORREF(text));
                SetBkMode(
                    dc,
                    if dark && id == NOTICE {
                        OPAQUE
                    } else {
                        TRANSPARENT
                    },
                );
                let brush = if dark {
                    let background = match id {
                        NOTICE => BODY,
                        _ if footer => FOOTER,
                        _ => BODY,
                    };
                    SetBkColor(dc, COLORREF(background));
                    SetDCBrushColor(dc, COLORREF(background));
                    GetStockObject(DC_BRUSH).0
                } else {
                    GetSysColorBrush(if footer && id != NOTICE {
                        COLOR_BTNFACE
                    } else {
                        COLOR_WINDOW
                    })
                    .0
                };
                Some(brush as isize)
            }
            WM_ERASEBKGND => {
                let y = settings_px(SETTINGS_FOOTER_Y, dpi());
                let mut rect = Rect::default();
                native::GetClientRect(window, &mut rect);
                let mut body = rect;
                body.bottom = y;
                fill(
                    dc.0,
                    &body,
                    if dark {
                        BODY
                    } else {
                        GetSysColor(COLOR_WINDOW)
                    },
                );
                rect.top = y;
                fill(
                    dc.0,
                    &rect,
                    if dark {
                        FOOTER
                    } else {
                        GetSysColor(COLOR_BTNFACE)
                    },
                );
                if dark {
                    rect.bottom = y + 1;
                    fill(dc.0, &rect, BORDER);
                }
                Some(1)
            }
            WM_NOTIFY if dark && lparam != 0 => {
                let header = &*(lparam as *const NMHDR);
                if header.code != NM_CUSTOMDRAW {
                    return None;
                }
                let draw = &*(lparam as *const NMCUSTOMDRAW);
                if draw.dwDrawStage != CDDS_PREPAINT {
                    return None;
                }
                draw_button(draw, dpi());
                Some(CDRF_SKIPDEFAULT as isize)
            }
            _ => None,
        }
    }
}

unsafe fn draw_button(draw: &NMCUSTOMDRAW, dpi: i32) {
    unsafe {
        let button = draw.hdr.hwndFrom.0;
        let dc = draw.hdc;
        let px = |dip| settings_px(dip, dpi).max(1);
        let flags = draw.uItemState.0;
        let disabled = flags & CDIS_DISABLED.0 != 0;
        let pressed = flags & CDIS_SELECTED.0 != 0;
        let hot = flags & CDIS_HOT.0 != 0;
        let style = native::GetWindowLongPtrW(button, GWL_STYLE.0) & 0xf;
        let checkable = matches!(style, 3 | 9); // BS_AUTOCHECKBOX or BS_AUTORADIOBUTTON
        let selected = checkable && native::SendMessageW(button, BM_GETCHECK, 0, 0) != 0;
        let outline = if disabled {
            0x00545454
        } else if selected || style == 1 {
            ACCENT
        } else {
            BORDER
        };
        let surface = if selected && !disabled {
            if pressed { 0x00c5a37c } else { ACCENT }
        } else if pressed {
            0x00525252
        } else if hot && !disabled {
            0x00474747
        } else {
            0x00353535
        };
        let mut text_bounds = draw.rc;
        fill(
            dc.0,
            &Rect {
                left: draw.rc.left,
                top: draw.rc.top,
                right: draw.rc.right,
                bottom: draw.rc.bottom,
            },
            if draw.hdr.idFrom == DONE {
                FOOTER
            } else {
                BODY
            },
        );
        let saved = SaveDC(dc);
        SelectObject(dc, GetStockObject(DC_PEN));
        SelectObject(dc, GetStockObject(DC_BRUSH));
        SetDCPenColor(dc, COLORREF(outline));
        SetDCBrushColor(dc, COLORREF(surface));
        if checkable {
            let size = px(13);
            let x = draw.rc.left;
            let y = (draw.rc.top + draw.rc.bottom - size) / 2;
            if style == 9 {
                let _ = Ellipse(dc, x, y, x + size, y + size);
                if selected {
                    let inset = px(4);
                    SetDCPenColor(dc, COLORREF(BODY));
                    SetDCBrushColor(dc, COLORREF(BODY));
                    let _ = Ellipse(dc, x + inset, y + inset, x + size - inset, y + size - inset);
                }
            } else {
                let _ = RoundRect(dc, x, y, x + size, y + size, px(5), px(5));
                if selected {
                    SetDCPenColor(dc, COLORREF(BODY));
                    let _ = MoveToEx(dc, x + px(3), y + px(7), None);
                    let _ = LineTo(dc, x + px(5), y + px(9));
                    let _ = LineTo(dc, x + px(10), y + px(4));
                }
            }
            text_bounds.left = x + size + px(4);
        } else {
            let r = draw.rc;
            let _ = RoundRect(
                dc,
                r.left + 1,
                r.top + 1,
                r.right - 1,
                r.bottom - 1,
                px(6),
                px(6),
            );
        }
        let mut label = [0u16; 128];
        let len = GetWindowTextW(draw.hdr.hwndFrom, &mut label) as usize;
        let font = native::SendMessageW(button, WM_GETFONT, 0, 0);
        SelectObject(dc, HGDIOBJ(font as Handle));
        SetTextColor(dc, COLORREF(if disabled { MUTED } else { TEXT }));
        SetBkMode(dc, TRANSPARENT);
        let alignment = if checkable { DT_LEFT } else { DT_CENTER };
        let format = alignment | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX;
        DrawTextW(dc, &mut label[..len], &mut text_bounds, format);
        if flags & CDIS_FOCUS.0 != 0 && native::SendMessageW(button, WM_QUERYUISTATE, 0, 0) & 1 == 0
        {
            let mut focus = text_bounds;
            if checkable {
                let mut extent = RECT::default();
                DrawTextW(
                    dc,
                    &mut label[..len],
                    &mut extent,
                    DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX,
                );
                let top = (focus.top + focus.bottom - extent.bottom) / 2;
                focus = RECT {
                    left: focus.left - 1,
                    right: (focus.left + extent.right + 1).min(focus.right),
                    top: top - 1,
                    bottom: top + extent.bottom + 1,
                };
            } else {
                let _ = InflateRect(&mut focus, -px(4), -px(4));
            }
            let _ = DrawFocusRect(dc, &focus);
        }
        let _ = RestoreDC(dc, saved);
    }
}
