//! Modeless desktop picker; switching remains on the existing integration path.
use crate::native::*;
use rail_core::layout::Desktop;
use std::borrow::Cow;
use std::cell::Cell;
use std::ptr::{null, null_mut};
use std::rc::Rc;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    COLOR_WINDOW, DRAW_TEXT_FORMAT, DT_END_ELLIPSIS, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER,
    GetMonitorInfoW, GetSysColorBrush, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
    ScreenToClient,
};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetDlgItem, HTCLIENT, IDC_ARROW, LoadCursorW as load_system_cursor, SetCursor,
    WM_APP, WM_CHAR, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_MOUSEWHEEL, WM_PAINT,
    WM_SETCURSOR, WM_SETFONT, WM_SHOWWINDOW, WM_SIZE, WM_TIMER, WM_VSCROLL, WindowFromPoint,
};

mod tooltip;

const CLASS: &str = "VirtualDesktopRailDesktopPicker";
const LIST_ID: i32 = 11;
const CANCEL_TOOLTIP: u32 = WM_APP;
const ROW_TEXT_LAYOUT: DRAW_TEXT_FORMAT =
    DRAW_TEXT_FORMAT(DT_SINGLELINE.0 | DT_VCENTER.0 | DT_NOPREFIX.0);
const ROW_TEXT: DRAW_TEXT_FORMAT = DRAW_TEXT_FORMAT(ROW_TEXT_LAYOUT.0 | DT_END_ELLIPSIS.0);

pub enum Action {
    Switch(String),
    Reorder {
        token: u64,
        order: Vec<String>,
        from: usize,
        to: usize,
        current: String,
    },
}
pub struct Popover {
    drag: Option<Drag>,
    pending: Option<PendingReorder>,
    presentation: Rc<ListPresentation>,

    pub window: Handle,
    list: Handle,
    fonts: [Handle; 1],
    desktops: Vec<Desktop>,
    current: String,
}

struct PendingReorder {
    token: u64,
    confirmed: bool,
}

#[derive(Clone, Copy)]
struct Drag {
    from: usize,
    grab_offset: i32,
}

#[derive(Clone, Copy)]
struct Preview {
    from: usize,
    to: usize,
    // Client-space top edge while held. A released row rests in its new slot.
    held_top: Option<i32>,
}

impl Preview {
    fn row_at(self, slot: usize) -> usize {
        if slot == self.to {
            self.from
        } else if (self.from..self.to).contains(&slot) {
            slot + 1
        } else if (self.to + 1..=self.from).contains(&slot) {
            slot - 1
        } else {
            slot
        }
    }
}

struct ListPresentation {
    picker: Handle,
    cursors: crate::grab_cursor::GrabCursors,
    preview: Cell<Option<Preview>>,
    tooltip: tooltip::HoverTooltip,
}

impl ListPresentation {
    fn grip_width(&self) -> i32 {
        grip_width(unsafe { GetDpiForWindow(self.picker) }.max(96) as i32)
    }

    fn set_cursor(&self, over_grip: bool, held: bool) {
        if over_grip || held {
            self.cursors.set(held);
        } else {
            unsafe { SetCursor(load_system_cursor(None, IDC_ARROW).unwrap_or_default()) };
        }
    }
}

struct ListRows {
    bounds: Rect,
    first: usize,
    count: usize,
    height: i32,
}

impl ListRows {
    fn read(list: Handle) -> Self {
        unsafe {
            let mut bounds = Rect::default();
            GetClientRect(list, &mut bounds);
            Self {
                bounds,
                first: SendMessageW(list, 0x018e, 0, 0).max(0) as usize, // LB_GETTOPINDEX
                count: SendMessageW(list, 0x018b, 0, 0).max(0) as usize, // LB_GETCOUNT
                height: (SendMessageW(list, 0x01a1, 0, 0) as i32).max(1), // LB_GETITEMHEIGHT
            }
        }
    }

    fn top(&self, row: usize) -> i32 {
        (row as i32 - self.first as i32) * self.height
    }

    fn hit(&self, x: i32, y: i32) -> Option<usize> {
        let row = self.first + (y.max(0) / self.height) as usize;
        (x < self.bounds.right && self.bounds.contains(x, y) && row < self.count).then_some(row)
    }

    fn name_at(&self, list: Handle, grip_width: i32, x: i32, y: i32) -> Option<tooltip::Target> {
        let row = self.hit(x, y)?;
        let mut rect = Rect::default();
        let result = unsafe { SendMessageW(list, 0x0198, row, &mut rect as *mut _ as isize) };
        let rect = name_rect(rect, grip_width);
        (result != -1 && x < rect.right && rect.contains(x, y)).then_some(tooltip::Target {
            row,
            first_visible: self.first,
            rect,
        })
    }

    fn destination(&self, held_top: i32) -> usize {
        // Move neighbors when the held row's center crosses a slot boundary.
        let center = (held_top + self.height / 2).clamp(0, (self.bounds.bottom - 1).max(0));
        (self.first + (center / self.height) as usize).min(self.count.saturating_sub(1))
    }

    fn preview(&self, drag: Drag, y: i32) -> Preview {
        let held_top = y - drag.grab_offset;
        Preview {
            from: drag.from,
            to: self.destination(held_top),
            held_top: Some(held_top),
        }
    }
}

impl Popover {
    pub fn show(owner: Handle, anchor: RECT, desktops: &[Desktop], current: &str) -> Option<Self> {
        unsafe {
            let instance = GetModuleHandleW(null());
            let class_name = wide(CLASS);
            RegisterClassExW(&WindowClass {
                size: std::mem::size_of::<WindowClass>() as u32,
                style: 0,
                procedure: Some(procedure),
                class_extra: 0,
                window_extra: 0,
                instance,
                icon: null_mut(),
                cursor: LoadCursorW(null_mut(), 32512usize as *const u16),
                background: 6usize as Handle,
                menu_name: null(),
                class_name: class_name.as_ptr(),
                small_icon: null_mut(),
            });
            let dpi = GetDpiForWindow(owner).max(96) as i32;
            let scale = |n: i32| (n * dpi + 48) / 96;
            let mut monitor = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if !GetMonitorInfoW(
                MonitorFromWindow(HWND(owner), MONITOR_DEFAULTTONEAREST),
                &mut monitor,
            )
            .as_bool()
            {
                return None;
            }
            let width = scale(280).min(monitor.rcWork.right - monitor.rcWork.left);
            let horizontal_padding = scale(4);
            let vertical_padding = scale(6);
            let row_height = scale(28);
            // Let ordinary inventories fit naturally. Only large lists scroll, capped
            // at 480 DIPs or two thirds of the monitor work area.
            let available = (monitor.rcWork.bottom - monitor.rcWork.top) * 2 / 3;
            let max_rows = ((available.min(scale(480)) - vertical_padding * 2) / row_height).max(1);
            let rows = (desktops.len() as i32).clamp(1, max_rows);
            let height = vertical_padding * 2 + row_height * rows;
            let scrolling = desktops.len() > rows as usize;
            let window = CreateWindowExW(
                0x00010088,
                class_name.as_ptr(),
                wide("Switch desktop").as_ptr(),
                0x82000000,
                (anchor.right + scale(6)).clamp(
                    monitor.rcWork.left,
                    (monitor.rcWork.right - width).max(monitor.rcWork.left),
                ),
                (anchor.top - scale(6)).clamp(
                    monitor.rcWork.top,
                    (monitor.rcWork.bottom - height).max(monitor.rcWork.top),
                ),
                width,
                height,
                owner,
                null_mut(),
                instance,
                null_mut(),
            );
            if window.is_null() {
                return None;
            }
            let dark = crate::theme::dark();
            let dark_flag = BOOL::from(dark);
            let corner = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(
                HWND(window),
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &dark_flag as *const _ as *const _,
                std::mem::size_of::<BOOL>() as u32,
            );
            let _ = DwmSetWindowAttribute(
                HWND(window),
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &corner as *const _ as *const _,
                std::mem::size_of::<u32>() as u32,
            );
            let make_font = |weight| {
                CreateFontW(
                    -scale(13),
                    0,
                    0,
                    0,
                    weight,
                    0,
                    0,
                    0,
                    1,
                    0,
                    0,
                    5,
                    0,
                    wide("Segoe UI").as_ptr(),
                )
            };
            let fonts = [make_font(400)];
            SetWindowLongPtrW(
                window,
                -21,
                desktops
                    .iter()
                    .position(|d| d.id == current)
                    .map_or(0, |index| index as isize + 1),
            );
            // Native listbox supplies scrolling, keyboard navigation and accessibility;
            // owner drawing keeps the active desktop separate from hover/focus.
            let list = CreateWindowExW(
                0,
                wide("LISTBOX").as_ptr(),
                wide("Desktops").as_ptr(),
                // LBS_NOINTEGRALHEIGHT prevents creation-time font metrics from
                // rounding the list shorter before LB_SETITEMHEIGHT is applied.
                0x50010150 | if scrolling { 0x00200000 } else { 0 },
                horizontal_padding,
                vertical_padding,
                width - horizontal_padding * 2,
                row_height * rows,
                window,
                LIST_ID as usize as Handle,
                instance,
                null_mut(),
            );
            if list.is_null() {
                DestroyWindow(window);
                for font in fonts {
                    DeleteObject(font);
                }
                return None;
            }
            SendMessageW(list, 0x0030, fonts[0] as usize, 1);
            SendMessageW(list, 0x01a0, 0, row_height as isize); // LB_SETITEMHEIGHT
            add_rows(list, desktops, current);
            if let Some(index) = desktops.iter().position(|desktop| desktop.id == current) {
                SendMessageW(list, 0x0186, index, 0); // LB_SETCURSEL
            }
            let presentation = Rc::new(ListPresentation {
                picker: window,
                cursors: crate::grab_cursor::GrabCursors::new(),
                preview: Cell::new(None),
                tooltip: tooltip::HoverTooltip::new(dark),
            });
            // The list is destroyed before the subclass data is dropped.
            if !SetWindowSubclass(
                HWND(list),
                Some(list_procedure),
                0,
                Rc::as_ptr(&presentation) as usize,
            )
            .as_bool()
            {
                DestroyWindow(window);
                for font in fonts {
                    DeleteObject(font);
                }
                return None;
            }
            ShowWindow(window, 5);
            let _ = windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow(HWND(window));
            SetFocus(list);
            Some(Self {
                drag: None,
                pending: None,
                presentation,
                window,
                list,
                fonts,
                desktops: desktops.to_vec(),
                current: current.into(),
            })
        }
    }

    pub fn is_visible(&self) -> bool {
        unsafe {
            windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(HWND(self.window)).as_bool()
        }
    }

    /// Refresh permutations in place; a changed drag baseline is never reinterpreted.
    pub fn sync(&mut self, desktops: &[Desktop], current: Option<&str>, ready: bool) -> bool {
        if !ready || current != Some(self.current.as_str()) {
            return false;
        }
        if self.desktops == desktops {
            return true;
        }
        self.presentation.tooltip.cancel(self.list);
        if self.drag.is_some() || !same_desktops(&self.desktops, desktops) {
            return false;
        }
        unsafe {
            let selected = SendMessageW(self.list, 0x0188, 0, 0);
            let selected_id = self.desktops.get(selected as usize).map(|d| d.id.clone());
            self.desktops = desktops.to_vec();
            self.pending = None;
            self.presentation.preview.set(None);
            let selected = selected_id
                .and_then(|id| self.desktops.iter().position(|d| d.id == id))
                .map_or(-1, |i| i as isize);
            let top = SendMessageW(self.list, 0x018e, 0, 0);
            SendMessageW(self.list, 0x000b, 0, 0); // WM_SETREDRAW
            SendMessageW(self.list, 0x0184, 0, 0); // LB_RESETCONTENT
            add_rows(self.list, &self.desktops, &self.current);
            SetWindowLongPtrW(
                self.window,
                -21,
                self.desktops
                    .iter()
                    .position(|d| d.id == self.current)
                    .map_or(0, |i| i as isize + 1),
            );
            SetWindowLongPtrW(self.list, -21, 0);
            SendMessageW(self.list, 0x0186, selected as usize, 0);
            SendMessageW(self.list, 0x0197, top as usize, 0);
            SendMessageW(self.list, 0x000b, 1, 0);
            InvalidateRect(self.list, null(), 0);
        }
        true
    }

    pub fn reorder_finished(&mut self, token: u64, confirmed: bool) {
        if let Some(pending) = self
            .pending
            .as_mut()
            .filter(|pending| pending.token == token)
        {
            if confirmed {
                // Readback arrives before the refreshed inventory. Keep the row
                // resting in its new slot so it cannot flash back between them.
                pending.confirmed = true;
            } else {
                self.clear_pending();
            }
        }
    }

    pub fn inventory_refreshed(&mut self, desktops: &[Desktop], current: Option<&str>) -> bool {
        if self
            .pending
            .as_ref()
            .is_some_and(|pending| pending.confirmed)
        {
            if !self.sync(desktops, current, true) {
                return false;
            }
            self.clear_pending();
        }
        true
    }

    fn clear_pending(&mut self) {
        self.pending = None;
        self.set_preview(None);
    }

    fn set_preview(&self, preview: Option<Preview>) {
        self.presentation.preview.set(preview);
        unsafe { InvalidateRect(self.list, null(), 0) };
    }

    fn set_hover(&self, row: Option<usize>) {
        let hover = row.map_or(0, |row| row as isize + 1);
        unsafe {
            if GetWindowLongPtrW(self.list, -21) != hover {
                SetWindowLongPtrW(self.list, -21, hover);
                InvalidateRect(self.list, null(), 0);
            }
        }
    }

    fn track_tooltip(&self, rows: &ListRows, x: i32, y: i32) {
        let tip = &self.presentation.tooltip;
        if self.pending.is_none()
            && unsafe { GetCapture().is_null() }
            && let Some(target) = rows.name_at(self.list, self.presentation.grip_width(), x, y)
            && let Some(desktop) = self.desktops.get(target.row)
        {
            tip.track(self.list, target, x, || {
                let start = row_prefix(target.row).len();
                let len = desktop_name(desktop, target.row).encode_utf16().count();
                start..start + len
            });
        } else {
            tip.cancel(self.list);
        }
    }

    fn show_tooltip_if_due(&self) {
        let tip = &self.presentation.tooltip;
        if !tip.elapsed(self.list) {
            return;
        }
        // A queued timer cannot establish the pointer or list state at delivery.
        let mut screen = POINT::default();
        let mut client = POINT::default();
        let list = HWND(self.list);
        let still_over_list = unsafe {
            GetCapture().is_null()
                && GetCursorPos(&mut screen).is_ok()
                && WindowFromPoint(screen) == list
                && {
                    client = screen;
                    ScreenToClient(list, &mut client).as_bool()
                }
        };
        let target = still_over_list
            .then(|| {
                ListRows::read(self.list).name_at(
                    self.list,
                    self.presentation.grip_width(),
                    client.x,
                    client.y,
                )
            })
            .flatten();
        if let Some(target) = target.filter(|target| tip.contains(*target, client.x))
            && let Some(desktop) = self.desktops.get(target.row)
        {
            let list_y = screen.y - client.y;
            tip.show(
                self.window,
                self.list,
                screen,
                list_y + target.rect.top..list_y + target.rect.bottom,
                &desktop_name(desktop, target.row),
            );
        } else {
            tip.cancel(self.list);
        }
    }

    /// Returns whether the message was consumed and an action selected by real input.
    pub fn input(&mut self, message: &mut Message) -> (bool, Option<Action>) {
        use windows::Win32::UI::WindowsAndMessaging::{IsChild, IsWindowVisible};
        unsafe {
            if !IsWindowVisible(HWND(self.window)).as_bool() {
                return (false, None);
            }
            if message.window == self.list
                && message.message == WM_TIMER
                && message.wparam == tooltip::TIMER
            {
                self.show_tooltip_if_due();
                return (true, None);
            }
            let inside = message.window == self.window
                || IsChild(HWND(self.window), HWND(message.window)).as_bool();
            if !inside {
                if matches!(message.message, 0x0201 | 0x0204 | 0x0207 | 0x00a1 | 0x00a4) {
                    ShowWindow(self.window, 0);
                }
                return (false, None);
            }
            if matches!(message.message, WM_LBUTTONDOWN | 0x0203) {
                self.presentation.tooltip.cancel(self.list);
            }
            // Wait for shell readback before admitting another action against these rows.
            if self.pending.is_some()
                && (matches!(message.message, 0x0201..=0x0203)
                    || (message.message == 0x0100 && message.wparam != 0x1b))
            {
                return (true, None);
            }
            if self.drag.is_some() && GetCapture() != self.list {
                self.drag = None;
                SetWindowLongPtrW(self.list, -21, 0);
                InvalidateRect(self.list, null(), 0);
                ShowWindow(self.window, 0);
                return (true, None);
            }
            if self.drag.is_some() && message.message == 0x0100 && message.wparam != 0x1b {
                return (true, None);
            }
            if message.window == self.list && matches!(message.message, 0x0200..=0x0203 | 0x02a3) {
                let x = (message.lparam & 0xffff) as i16 as i32;
                let y = ((message.lparam >> 16) & 0xffff) as i16 as i32;
                let rows = ListRows::read(self.list);
                let target = rows.hit(x, y);
                let in_grip = x >= rows.bounds.right - self.presentation.grip_width();
                if let Some(drag) = self.drag {
                    if message.message == 0x0200 {
                        self.set_preview(Some(rows.preview(drag, y)));
                        return (true, None);
                    }
                    if message.message == 0x0202 {
                        let preview = rows.preview(drag, y);
                        self.drag = None;
                        ReleaseCapture();
                        self.presentation
                            .set_cursor(target.is_some() && in_grip, false);
                        self.set_hover(target);
                        if target.is_some() && preview.to != drag.from {
                            static NEXT_TOKEN: std::sync::atomic::AtomicU64 =
                                std::sync::atomic::AtomicU64::new(1);
                            let token =
                                NEXT_TOKEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            self.pending = Some(PendingReorder {
                                token,
                                confirmed: false,
                            });
                            self.set_preview(Some(Preview {
                                held_top: None,
                                ..preview
                            }));
                            return (
                                true,
                                Some(Action::Reorder {
                                    token,
                                    order: self.desktops.iter().map(|d| d.id.clone()).collect(),
                                    from: drag.from,
                                    to: preview.to,
                                    current: self.current.clone(),
                                }),
                            );
                        }
                        self.set_preview(None);
                        return (true, None);
                    }
                    if matches!(message.message, 0x0201 | 0x0203) {
                        return (true, None);
                    }
                } else {
                    if matches!(message.message, 0x0201 | 0x0203) && in_grip {
                        if let Some(from) = target {
                            let drag = Drag {
                                from,
                                grab_offset: y - rows.top(from),
                            };
                            self.drag = Some(drag);
                            SetCapture(self.list);
                            self.presentation.set_cursor(true, true);
                            self.set_preview(Some(rows.preview(drag, y)));
                        }
                        return (true, None);
                    }
                    if message.message == 0x0200 {
                        crate::ui::track_mouse_leave(self.list);
                        self.set_hover(target);
                        self.track_tooltip(&rows, x, y);
                    } else if message.message == 0x02a3 {
                        self.set_hover(None);
                        self.presentation.tooltip.cancel(self.list);
                    }
                }
            }
            if message.message == 0x0100 && message.wparam == 0x1b {
                self.drag = None;
                if GetCapture() == self.list {
                    ReleaseCapture();
                }
                ShowWindow(self.window, 0);
                return (true, None);
            }
            let index = if message.message == 0x0202 && message.window == self.list {
                // Let the native control release its mouse capture before hiding it.
                SendMessageW(self.list, message.message, message.wparam, message.lparam);
                let hit = SendMessageW(self.list, 0x01a9, 0, message.lparam); // LB_ITEMFROMPOINT
                if hit >> 16 != 0 {
                    return (false, None);
                }
                Some((hit & 0xffff) as usize)
            } else if message.message == 0x0100 && message.wparam == 0x0d {
                Some(SendMessageW(self.list, 0x0188, 0, 0) as usize) // LB_GETCURSEL
            } else {
                None
            };
            if let Some(index) = index {
                ShowWindow(self.window, 0);
                return (
                    true,
                    self.desktops
                        .get(index)
                        .map(|desktop| Action::Switch(desktop.id.clone())),
                );
            }
            (
                IsDialogMessageW(self.window, message as *mut Message) != 0,
                None,
            )
        }
    }
}

impl Drop for Popover {
    fn drop(&mut self) {
        self.presentation.tooltip.cancel(self.list);
        unsafe {
            if GetCapture() == self.list {
                ReleaseCapture();
            }
            DestroyWindow(self.window);
            for font in self.fonts {
                DeleteObject(font);
            }
        }
    }
}

unsafe extern "system" fn list_procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    data: usize,
) -> LRESULT {
    unsafe {
        let presentation = &*(data as *const ListPresentation);
        let preview = presentation.preview.get();
        match message {
            // Handle the native cursor query before the listbox can select its class
            // cursor. The entire grip column shares the same cursor across row seams.
            WM_SETCURSOR if lparam.0 as u16 as u32 == HTCLIENT => {
                let mut point = POINT::default();
                let over_grip = GetCursorPos(&mut point).is_ok()
                    && ScreenToClient(window, &mut point).as_bool()
                    && {
                        let rows = ListRows::read(window.0);
                        point.x >= rows.bounds.right - presentation.grip_width()
                            && rows.hit(point.x, point.y).is_some()
                    };
                let held =
                    preview.is_some_and(|p| p.held_top.is_some()) && GetCapture() == window.0;
                presentation.set_cursor(over_grip, held);
                LRESULT(1)
            }
            WM_ERASEBKGND if preview.is_some() => LRESULT(1),
            WM_PAINT if let Some(preview) = preview => {
                paint_preview(window.0, presentation.picker, preview);
                LRESULT(0)
            }
            CANCEL_TOOLTIP => {
                presentation.tooltip.cancel(window.0);
                LRESULT(0)
            }
            WM_SIZE | WM_SETFONT | 0x02a3 | 0x00a1 => {
                presentation.tooltip.cancel(window.0);
                DefSubclassProc(window, message, wparam, lparam)
            }
            WM_MOUSEWHEEL | WM_VSCROLL | WM_KEYDOWN | WM_CHAR | WM_LBUTTONDOWN | 0x0197 => {
                let result = DefSubclassProc(window, message, wparam, lparam);
                if presentation.tooltip.target().is_some_and(|target| {
                    SendMessageW(window.0, 0x018e, 0, 0) as usize != target.first_visible
                }) {
                    presentation.tooltip.cancel(window.0);
                }
                if preview.is_some() && matches!(message, WM_MOUSEWHEEL | WM_VSCROLL) {
                    InvalidateRect(window.0, null(), 0);
                }
                result
            }
            _ => DefSubclassProc(window, message, wparam, lparam),
        }
    }
}

unsafe fn paint_preview(list: Handle, picker: Handle, mut preview: Preview) {
    unsafe {
        let rows = ListRows::read(list);
        if let Some(top) = preview.held_top {
            preview.to = rows.destination(top);
        }
        let mut paint: Paint = std::mem::zeroed();
        let screen = BeginPaint(list, &mut paint);
        if screen.is_null() {
            return;
        }
        let buffer = CreateCompatibleDC(screen);
        let bitmap = CreateCompatibleBitmap(screen, rows.bounds.right, rows.bounds.bottom);
        let buffered = !buffer.is_null() && !bitmap.is_null();
        let dc = if buffered { buffer } else { screen };
        let previous = if buffered {
            SelectObject(buffer, bitmap)
        } else {
            null_mut()
        };
        FillRect(dc, &rows.bounds, GetSysColorBrush(COLOR_WINDOW).0);

        let hover = GetWindowLongPtrW(list, -21);
        let draw = |row: usize, top, hovered| {
            paint_row(
                picker,
                &DrawItem {
                    control_type: 0,
                    control_id: 0,
                    item_id: row as u32,
                    action: 0,
                    state: 0,
                    window: list,
                    dc,
                    rect: Rect {
                        top,
                        bottom: top + rows.height,
                        ..rows.bounds
                    },
                    data: 0,
                },
                hovered,
            );
        };
        for slot in rows.first..rows.count {
            let top = rows.top(slot);
            if top >= rows.bounds.bottom {
                break;
            }
            if preview.held_top.is_some() && slot == preview.to {
                continue;
            }
            let slot_key = slot as isize + 1;
            draw(
                preview.row_at(slot),
                top,
                preview.held_top.is_none() && hover == slot_key,
            );
        }
        if let Some(top) = preview.held_top {
            draw(preview.from, top, true);
        }
        if buffered {
            BitBlt(
                screen,
                0,
                0,
                rows.bounds.right,
                rows.bounds.bottom,
                dc,
                0,
                0,
                0x00cc0020, // SRCCOPY
            );
            SelectObject(buffer, previous);
        }
        DeleteObject(bitmap);
        DeleteDC(buffer);
        EndPaint(list, &paint);
    }
}

unsafe extern "system" fn procedure(
    window: Handle,
    message: u32,
    wparam: usize,
    lparam: isize,
) -> isize {
    use windows::Win32::Foundation::COLORREF;
    use windows::Win32::Graphics::Gdi::{
        COLOR_WINDOW, COLOR_WINDOWTEXT, GetSysColor, GetSysColorBrush, HDC, SetBkColor,
        SetTextColor,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GW_OWNER, GetWindow};
    match message {
        0x002b if lparam != 0 => unsafe {
            let item = &*(lparam as *const DrawItem);
            let hover = GetWindowLongPtrW(item.window, -21);
            let row = item.item_id as isize + 1;
            paint_row(window, item, hover == row);
            1
        },
        0x0134 | 0x0138 => unsafe {
            let dc = HDC(wparam as *mut _);
            let color = if message == 0x0138 && !crate::ui::high_contrast() {
                0x0058524f
            } else {
                GetSysColor(COLOR_WINDOWTEXT)
            };
            SetTextColor(dc, COLORREF(color));
            SetBkColor(dc, COLORREF(GetSysColor(COLOR_WINDOW)));
            GetSysColorBrush(COLOR_WINDOW).0 as isize
        },
        0x0006 if wparam & 0xffff == 0 => {
            unsafe {
                let owner = GetWindow(HWND(window), GW_OWNER).ok();
                if owner != Some(HWND(lparam as *mut _)) {
                    ShowWindow(window, 0);
                }
            }
            0
        }
        0x0010 => {
            unsafe {
                ShowWindow(window, 0);
            }
            0
        }
        WM_SHOWWINDOW if wparam == 0 => unsafe {
            if let Ok(list) = GetDlgItem(HWND(window), LIST_ID) {
                SendMessageW(list.0, CANCEL_TOOLTIP, 0, 0);
            }
            DefWindowProcW(window, message, wparam, lparam)
        },
        _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}

/// Current desktop retains the selected colors independently of pointer and keyboard focus.
unsafe fn paint_row(window: Handle, item: &DrawItem, hovered: bool) {
    use windows::Win32::Foundation::COLORREF;
    use windows::Win32::Graphics::Gdi::{
        COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT, COLOR_WINDOW, COLOR_WINDOWTEXT, DrawTextW,
        GetSysColor, HDC, SetBkMode, SetTextColor, TRANSPARENT,
    };
    if item.item_id == u32::MAX {
        return;
    }
    unsafe {
        let active = GetWindowLongPtrW(window, -21) == item.item_id as isize + 1;
        let background = GetSysColor(if active {
            COLOR_HIGHLIGHT
        } else {
            COLOR_WINDOW
        });
        let text = GetSysColor(if active {
            COLOR_HIGHLIGHTTEXT
        } else {
            COLOR_WINDOWTEXT
        });
        let background = if hovered && !active {
            // Neutral tint follows the system palette, including dark/high-contrast colors.
            let blend = |shift: u32| {
                let bg = (background >> shift) & 255u32;
                let fg = (text >> shift) & 255u32;
                (bg * 15u32 + fg) / 16u32
            };
            blend(0) | (blend(8) << 8) | (blend(16) << 16)
        } else {
            background
        };
        let brush = CreateSolidBrush(background);
        FillRect(item.dc, &item.rect, brush);
        DeleteObject(brush);
        let dc = HDC(item.dc);
        let previous_font = SelectObject(item.dc, list_font(item.window));
        SetTextColor(dc, COLORREF(text));
        SetBkMode(dc, TRANSPARENT);
        let dpi = GetDpiForWindow(window).max(96) as i32;
        let scale = |n| (n * dpi + 48) / 96;
        let name = name_rect(item.rect, grip_width(dpi));
        if let Some(mut label) = row_label(item.window, item.item_id as usize) {
            let mut rect = RECT {
                left: name.left,
                top: name.top,
                right: name.right,
                bottom: name.bottom,
            };
            DrawTextW(dc, &mut label, &mut rect, ROW_TEXT);
        }
        // The divider and dots mark the grip.
        let left = name.right;
        // Keep decoration quieter than the label except in Windows high contrast.
        let decoration = if crate::ui::high_contrast() {
            text
        } else {
            let blend =
                |shift: u32| (((background >> shift) & 255) * 3 + ((text >> shift) & 255) * 2) / 5;
            blend(0) | (blend(8) << 8) | (blend(16) << 16)
        };
        let brush = CreateSolidBrush(decoration);
        let divider = Rect {
            left,
            top: item.rect.top + scale(6),
            right: left + 1,
            bottom: item.rect.bottom - scale(6),
        };
        FillRect(item.dc, &divider, brush);
        for col in 0..2 {
            for row in 0..3 {
                let x = left + scale(12 + col * 5);
                let y = (item.rect.top + item.rect.bottom) / 2 + scale(row * 5 - 6);
                FillRect(
                    item.dc,
                    &Rect {
                        left: x,
                        top: y,
                        right: x + scale(2),
                        bottom: y + scale(2),
                    },
                    brush,
                );
            }
        }
        DeleteObject(brush);
        SelectObject(item.dc, previous_font);
        if !active && item.state & 0x0210 == 0x0010 {
            DrawFocusRect(item.dc, &item.rect);
        }
    }
}

fn name_rect(row: Rect, grip_width: i32) -> Rect {
    Rect {
        right: row.right - grip_width,
        ..row
    }
}

fn grip_width(dpi: i32) -> i32 {
    (32 * dpi + 48) / 96
}

fn list_font(list: Handle) -> Handle {
    unsafe { SendMessageW(list, 0x0031, 0, 0) as Handle } // WM_GETFONT
}

fn row_label(list: Handle, row: usize) -> Option<Vec<u16>> {
    unsafe {
        let len = SendMessageW(list, 0x018a, row, 0); // LB_GETTEXTLEN
        if len < 0 {
            return None;
        }
        let mut label = vec![0; len as usize + 1];
        let len = SendMessageW(list, 0x0189, row, label.as_mut_ptr() as isize); // LB_GETTEXT
        if len < 0 {
            return None;
        }
        label.truncate(len as usize);
        Some(label)
    }
}

fn desktop_name(desktop: &Desktop, row: usize) -> Cow<'_, str> {
    if desktop.name.is_empty() {
        Cow::Owned(format!("Desktop {}", row + 1))
    } else {
        Cow::Borrowed(&desktop.name)
    }
}

fn row_prefix(row: usize) -> String {
    format!(" {}. ", row + 1)
}

unsafe fn add_rows(list: Handle, desktops: &[Desktop], current: &str) {
    for (row, desktop) in desktops.iter().enumerate() {
        // The position distinguishes duplicates and the current marker is independent of focus.
        let suffix = if desktop.id == current {
            " (current)"
        } else {
            ""
        };
        let label = format!("{}{}{suffix}", row_prefix(row), desktop_name(desktop, row));
        unsafe { SendMessageW(list, 0x0180, 0, wide(&label).as_ptr() as isize) };
    }
}

fn same_desktops(before: &[Desktop], after: &[Desktop]) -> bool {
    before.len() == after.len() && before.iter().all(|desktop| after.contains(desktop))
}

#[cfg(test)]
mod hover_tooltip_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grabbed_row_keeps_its_offset_and_shifts_only_crossed_rows() {
        let rows = ListRows {
            bounds: Rect {
                right: 280,
                bottom: 112,
                ..Rect::default()
            },
            first: 2,
            count: 6,
            height: 28,
        };
        let drag = Drag {
            from: 3,
            grab_offset: 4,
        };
        let start = rows.preview(drag, 32);
        assert_eq!((start.held_top, start.to), (Some(28), 3));
        assert_eq!(rows.preview(drag, 45).to, 3);
        let down = rows.preview(drag, 46);
        assert_eq!((down.held_top, down.to), (Some(42), 4));
        assert_eq!(
            (2..6).map(|slot| down.row_at(slot)).collect::<Vec<_>>(),
            [2, 4, 3, 5]
        );
        let up = rows.preview(drag, 15);
        assert_eq!((up.held_top, up.to), (Some(11), 2));
        assert_eq!(
            (2..6).map(|slot| up.row_at(slot)).collect::<Vec<_>>(),
            [3, 2, 4, 5]
        );
    }

    #[test]
    fn only_a_permutation_can_refresh_an_open_picker() {
        let a = Desktop {
            id: "a".into(),
            name: "One".into(),
        };
        let b = Desktop {
            id: "b".into(),
            name: "Two".into(),
        };
        assert!(same_desktops(
            &[a.clone(), b.clone()],
            &[b.clone(), a.clone()]
        ));
        assert!(!same_desktops(
            &[a.clone(), b.clone()],
            std::slice::from_ref(&a)
        ));
        assert!(!same_desktops(
            std::slice::from_ref(&a),
            &[Desktop {
                name: "Renamed".into(),
                ..a.clone()
            }]
        ));
    }
}
