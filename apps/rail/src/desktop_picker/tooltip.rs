use crate::native::*;
use std::cell::Cell;
use std::ops::Range;
use std::ptr::null_mut;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, POINT, RECT, SIZE};
use windows::Win32::Graphics::Gdi::{
    DRAW_TEXT_FORMAT, DT_CALCRECT, DT_MODIFYSTRING, DrawTextW, GetTextExtentPoint32W, HDC,
};
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};

mod popup;

pub(super) const TIMER: usize = 1;
const DELAY: Duration = Duration::from_millis(300);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Target {
    pub row: usize,
    pub first_visible: usize,
    pub rect: Rect,
}

#[derive(Clone, Copy)]
struct Hover {
    target: Target,
    name_left: Option<i32>,
    phase: Phase,
}

#[derive(Clone, Copy)]
enum Phase {
    Idle,
    Waiting(Instant),
    Shown,
}

pub(super) struct HoverTooltip {
    hover: Cell<Option<Hover>>,
    popup: popup::Popup,
}

impl HoverTooltip {
    pub fn new(dark: bool) -> Self {
        Self {
            hover: Cell::new(None),
            popup: popup::Popup::new(dark),
        }
    }

    pub fn target(&self) -> Option<Target> {
        self.hover.get().map(|hover| hover.target)
    }

    pub fn track(&self, list: Handle, target: Target, x: i32, name: impl FnOnce() -> Range<usize>) {
        let mut hover = self
            .hover
            .get()
            .filter(|hover| hover.target == target)
            .unwrap_or_else(|| {
                self.cancel(list);
                Hover {
                    target,
                    name_left: cropped_name_left(list, target, name()),
                    phase: Phase::Idle,
                }
            });
        if hover.name_left.is_none_or(|left| x < left) {
            self.stop(list, hover.phase);
            hover.phase = Phase::Idle;
        } else if matches!(hover.phase, Phase::Idle) {
            let due = Instant::now() + DELAY;
            if unsafe { SetTimer(HWND(list), TIMER, DELAY.as_millis() as u32, None) } != 0 {
                hover.phase = Phase::Waiting(due);
            }
        }
        self.hover.set(Some(hover));
    }

    pub fn elapsed(&self, list: Handle) -> bool {
        let Some(mut hover) = self.hover.get() else {
            return false;
        };
        if !matches!(hover.phase, Phase::Waiting(due) if Instant::now() >= due) {
            return false;
        }
        self.stop(list, hover.phase);
        hover.phase = Phase::Shown;
        self.hover.set(Some(hover));
        true
    }

    pub fn contains(&self, target: Target, x: i32) -> bool {
        self.hover.get().is_some_and(|hover| {
            hover.target == target && hover.name_left.is_some_and(|left| x >= left)
        })
    }

    pub fn cancel(&self, list: Handle) {
        if let Some(hover) = self.hover.take() {
            self.stop(list, hover.phase);
        }
    }

    fn stop(&self, list: Handle, phase: Phase) {
        unsafe {
            match phase {
                Phase::Waiting(_) => {
                    let _ = KillTimer(HWND(list), TIMER);
                }
                Phase::Shown => self.popup.hide(),
                Phase::Idle => {}
            }
        }
    }

    pub fn show(&self, picker: Handle, list: Handle, point: POINT, row: Range<i32>, name: &str) {
        self.popup
            .show(picker, super::list_font(list), point, row, name);
    }
}

#[link(name = "user32")]
unsafe extern "system" {
    #[link_name = "DrawTextW"]
    fn draw_text_with_buffer(
        dc: HDC,
        text: *mut u16,
        len: i32,
        rect: *mut RECT,
        flags: DRAW_TEXT_FORMAT,
    ) -> i32;
}

fn cropped_name_left(list: Handle, target: Target, name: Range<usize>) -> Option<i32> {
    unsafe {
        let mut label = super::row_label(list, target.row)?;
        if name.end > label.len() {
            return None;
        }
        let dc = CreateCompatibleDC(null_mut());
        if dc.is_null() {
            return None;
        }
        SelectObject(dc, super::list_font(list));
        let bounds = RECT {
            right: target.rect.right - target.rect.left,
            bottom: target.rect.bottom - target.rect.top,
            ..Default::default()
        };
        let mut measured = bounds;
        // A width check also catches text that GDI clips without rewriting.
        let measured_height = DrawTextW(
            HDC(dc),
            &mut label[..name.end],
            &mut measured,
            super::ROW_TEXT_LAYOUT | DT_CALCRECT,
        );
        let cropped = measured_height != 0
            && (measured.right > bounds.right
                || (name.end < label.len()
                    && marker_ellipsizes_name(HDC(dc), &label, name.end, bounds)));
        let mut prefix = SIZE::default();
        let hit_offset =
            cropped && GetTextExtentPoint32W(HDC(dc), &label[..name.start], &mut prefix).as_bool();
        DeleteDC(dc);
        hit_offset.then_some(target.rect.left + prefix.cx)
    }
}

fn marker_ellipsizes_name(dc: HDC, label: &[u16], name_end: usize, mut bounds: RECT) -> bool {
    // The marker can push the ellipsis into a name that otherwise fits. Keep
    // enough room for DrawText to append four UTF-16 units and a terminator.
    let mut rendered = label.to_vec();
    rendered.resize(label.len() + 5, 0);
    unsafe {
        draw_text_with_buffer(
            dc,
            rendered.as_mut_ptr(),
            label.len() as i32,
            &mut bounds,
            super::ROW_TEXT | DT_MODIFYSTRING,
        ) != 0
            && !rendered.starts_with(&label[..name_end])
    }
}
