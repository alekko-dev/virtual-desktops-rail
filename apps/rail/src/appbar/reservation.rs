//! Keep the shell's existing reservation while Windows rebuilds display work areas.
use super::{Handle, REGISTERED, Rect, SHAppBarMessage, SHELL_GENERATION, SetWindowPos, data};
use crate::platform;
use crossbeam_channel::Receiver;
use std::io;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_NOT_SUPPORTED, ERROR_SUCCESS, POINT};
use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTOPRIMARY, MonitorFromPoint};
use windows::Win32::UI::WindowsAndMessaging::*;

// The shell restored a missing work-area inset several seconds after the mode change.
// Restart this interval on an observed change, failed sample, or sampling gap.
const SETTLE: Duration = Duration::from_secs(6);
const SAMPLE: Duration = Duration::from_millis(500);

#[derive(Clone, PartialEq, Eq)]
struct Surface {
    name: String,
    bounds: [i32; 4],
    work: [i32; 4],
    dpi: u32,
}

impl Surface {
    fn primary() -> io::Result<Self> {
        let primary = unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) };
        let (name, bounds, work, dpi) = platform::monitor(primary).map_err(io::Error::other)?;
        Ok(Self {
            name,
            bounds,
            work,
            dpi,
        })
    }

    fn width(&self) -> i32 {
        ((25 * self.dpi.max(96) + 48) / 96) as i32
    }
}

// A GDI surface can already have a plausible rectangle while Windows still has
// no physical target for it. Inspect the active paths only for a pending change.
// Remote sessions and legacy drivers may expose GDI alone.
fn targets() -> Option<Vec<Vec<u16>>> {
    use windows::Win32::Devices::Display::*;
    unsafe {
        let (mut paths, mut modes) = (0, 0);
        match GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut paths, &mut modes) {
            ERROR_NOT_SUPPORTED | ERROR_ACCESS_DENIED => return Some(Vec::new()),
            ERROR_SUCCESS if paths > 0 => {}
            _ => return None,
        }
        let mut path_info = vec![DISPLAYCONFIG_PATH_INFO::default(); paths as usize];
        let mut mode_info = vec![DISPLAYCONFIG_MODE_INFO::default(); modes as usize];
        match QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS,
            &mut paths,
            path_info.as_mut_ptr(),
            &mut modes,
            mode_info.as_mut_ptr(),
            None,
        ) {
            ERROR_SUCCESS => {}
            ERROR_NOT_SUPPORTED | ERROR_ACCESS_DENIED => return Some(Vec::new()),
            _ => return None,
        }
        let mut names = Vec::new();
        for path in &path_info[..paths as usize] {
            let target = &path.targetInfo;
            let mut device = DISPLAYCONFIG_TARGET_DEVICE_NAME {
                header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
                    size: size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32,
                    adapterId: target.adapterId,
                    id: target.id,
                },
                ..Default::default()
            };
            if !target.targetAvailable.as_bool()
                || DisplayConfigGetDeviceInfo(&mut device.header) != 0
            {
                return None;
            }
            let name: Vec<_> = device
                .monitorDevicePath
                .into_iter()
                .take_while(|c| *c != 0)
                .collect();
            if name.is_empty() {
                return None;
            }
            names.push(name);
        }
        names.sort_unstable();
        (!names.is_empty()).then_some(names)
    }
}

pub(super) struct Reservation {
    surface: Surface,
    rect: Rect,
    generation: u32,
}

impl Reservation {
    fn reflected(&self, surface: &Surface, generation: u32) -> bool {
        self.generation == generation
            && self.surface.name == surface.name
            && self.surface.bounds == surface.bounds
            && self.surface.dpi == surface.dpi
            && surface.work[0] == self.rect.right
            && surface.work[1] == self.rect.top
            && surface.work[3] == self.rect.bottom
    }
}

fn query(window: Handle, surface: &Surface) -> io::Result<super::AppBarData> {
    let mut bar = data(window);
    let [left, top, _, bottom] = surface.bounds;
    bar.rect = Rect {
        left,
        top,
        right: left + surface.width(),
        bottom,
    };
    if unsafe { SHAppBarMessage(2, &mut bar) } == 0 {
        return Err(io::Error::other("AppBar position query failed"));
    }
    bar.rect.right = bar.rect.left + surface.width();
    Ok(bar)
}

fn commit(bar: &mut super::AppBarData) -> io::Result<()> {
    if unsafe { SHAppBarMessage(3, bar) } == 0 {
        Err(io::Error::other("AppBar reservation failed"))
    } else {
        Ok(())
    }
}

fn position(window: Handle, rect: Rect, startup: bool) -> io::Result<()> {
    let mut flags = SWP_NOACTIVATE;
    if !startup {
        let mut actual = Default::default();
        unsafe { GetWindowRect(platform::hwnd(window as usize), &mut actual) }?;
        if [actual.left, actual.top, actual.right, actual.bottom]
            == [rect.left, rect.top, rect.right, rect.bottom]
        {
            return Ok(());
        }
        flags |= SWP_ASYNCWINDOWPOS | SWP_NOZORDER | SWP_NOOWNERZORDER;
    }
    if unsafe {
        SetWindowPos(
            window,
            if startup && super::FULLSCREEN.load(Ordering::Relaxed) {
                HWND_BOTTOM.0
            } else {
                HWND_TOPMOST.0
            },
            rect.left,
            rect.top,
            rect.right - rect.left,
            rect.bottom - rect.top,
            flags.0,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub(super) fn startup(window: Handle) -> io::Result<Reservation> {
    let surface = Surface::primary()?;
    let mut bar = query(window, &surface)?;
    commit(&mut bar)?;
    position(window, bar.rect, true)?;
    Ok(Reservation {
        surface,
        rect: bar.rect,
        generation: SHELL_GENERATION.load(Ordering::Acquire),
    })
}

pub(super) fn watch(hwnd: usize, mut reserved: Reservation, wake: Receiver<()>) {
    let window = hwnd as Handle;
    let mut candidate = None;
    let mut verified = None;
    let mut last_sample: Option<Instant> = None;
    let mut pending = false;
    loop {
        if !pending && wake.recv().is_err() {
            return;
        }
        if let Some(last) = last_sample {
            std::thread::sleep(SAMPLE.saturating_sub(last.elapsed()));
            if last.elapsed() > SAMPLE * 3 {
                candidate = None;
            }
        }
        let _ = wake.try_recv();
        if super::STOPPING.load(Ordering::Acquire) {
            return;
        }
        let now = Instant::now();
        last_sample = Some(now);
        pending = true;
        let generation = SHELL_GENERATION.load(Ordering::Acquire);
        if !REGISTERED.load(Ordering::Acquire) && super::register_with_shell(window).is_err() {
            candidate = None;
            continue;
        }
        let Ok(surface) = Surface::primary() else {
            candidate = None;
            verified = None;
            continue;
        };
        if reserved.reflected(&surface, generation)
            || (reserved.generation == generation && verified.as_ref() == Some(&surface))
        {
            candidate = None;
            verified = Some(surface);
            pending = position(window, reserved.rect, false).is_err();
            continue;
        }
        verified = None;
        let Some(paths) = targets() else {
            candidate = None;
            continue;
        };
        let signature = (surface, paths, generation);
        let since = match &candidate {
            Some((previous, since)) if *previous == signature => *since,
            _ => {
                candidate = Some((signature, now));
                continue;
            }
        };
        if now.duration_since(since) < SETTLE {
            continue;
        }
        candidate = None;
        let (surface, paths, _) = signature;
        let Ok(mut bar) = query(window, &surface) else {
            continue;
        };
        // Explorer can block inside QUERYPOS. Discard its reply if the display
        // or shell changed while the worker was waiting.
        if targets() != Some(paths)
            || Surface::primary().ok().as_ref() != Some(&surface)
            || SHELL_GENERATION.load(Ordering::Acquire) != generation
            || !REGISTERED.load(Ordering::Acquire)
            || super::STOPPING.load(Ordering::Acquire)
        {
            continue;
        }
        let needs_commit = reserved.generation != generation
            || reserved.rect != bar.rect
            || reserved.surface.name != surface.name
            || surface.work[0] < bar.rect.right;
        if needs_commit && commit(&mut bar).is_err() {
            continue;
        }
        if SHELL_GENERATION.load(Ordering::Acquire) != generation
            || super::STOPPING.load(Ordering::Acquire)
        {
            continue;
        }
        if !needs_commit && surface.work[0] >= bar.rect.right {
            verified = Some(surface.clone());
        }
        reserved = Reservation {
            surface,
            rect: bar.rect,
            generation,
        };
        let _ = position(window, reserved.rect, false);
    }
}
