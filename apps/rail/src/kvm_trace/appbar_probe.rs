//! Short geometry samples on an independent thread while AppBar calls are active.
use super::{Changed, Entry, Session, Time, platform};
use crossbeam_channel::Receiver;
use serde::Serialize;
use serde_json::{Value, json};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowPlacement, GetWindowRect, GetWindowThreadProcessId, WINDOWPLACEMENT,
};

const PERIOD: Duration = Duration::from_millis(16);
const TAIL: Duration = Duration::from_millis(750);

#[derive(Serialize)]
struct SampleTimes {
    started: Time,
    work_area_read: Time,
    windows: Vec<(Time, Time)>,
}

pub(super) fn run(session: &Session, hints: &Receiver<()>) {
    while hints.recv().is_ok() && !session.stop.load(Ordering::Acquire) {
        let mut previous = Changed::default();
        let mut previous_times = None;
        let mut last_hint = Instant::now();
        let mut samples = 0;
        session.event(
            "appbar_probe_started",
            json!({
                "period_ms": PERIOD.as_millis(), "tail_ms": TAIL.as_millis(),
            }),
        );
        while !session.stop.load(Ordering::Acquire)
            && (last_hint.elapsed() < TAIL || session.appbar_in_flight.load(Ordering::Acquire) != 0)
        {
            let began = Instant::now();
            sample(session, &mut previous, &mut previous_times);
            samples += 1;
            // A busy notification stream extends the burst without forcing extra reads.
            std::thread::sleep(PERIOD.saturating_sub(began.elapsed()));
            if hints.try_recv().is_ok() {
                last_hint = Instant::now();
            }
        }
        session.event("appbar_probe_finished", json!({ "samples": samples }));
    }
}

fn sample(session: &Session, previous: &mut Changed, previous_times: &mut Option<SampleTimes>) {
    let began = Time::now();
    let primary = primary_work_area();
    let work_area_read = Time::now();
    let targets = session.targets.lock().unwrap().clone();
    let comparison = *session.comparison.lock().unwrap();
    let mut windows = Vec::with_capacity(targets.windows.len() + 1);
    let mut times = SampleTimes {
        started: began,
        work_area_read,
        windows: Vec::with_capacity(windows.capacity()),
    };
    for window in &targets.windows {
        let started = Time::now();
        let data =
            platform::validate(window).then(|| window_bounds(session, platform::hwnd(window.hwnd)));
        times.windows.push((started, Time::now()));
        windows.push(json!({
            "window": session.window(window.hwnd), "lifetime": session.managed_lifetime(window),
            "scope": "managed", "bounds": data,
        }));
    }
    if let Some((hwnd, pid, created)) = comparison
        && !targets.windows.iter().any(|window| window.hwnd == hwnd)
    {
        let started = Time::now();
        let handle = platform::hwnd(hwnd);
        let mut current_pid = 0;
        unsafe { GetWindowThreadProcessId(handle, Some(&mut current_pid)) };
        let valid = current_pid == pid
            && rail_compatibility_probe::platform::process_created(pid) == Some(created);
        let data = valid.then(|| window_bounds(session, handle));
        times.windows.push((started, Time::now()));
        windows.push(json!({
            "window": session.window(hwnd), "lifetime": session.lifetime(hwnd, pid, created, None),
            "scope": "foreground_comparison", "bounds": data,
        }));
    }
    let ended = Time::now();
    let succeeded = primary.is_some();
    let last = previous_times.replace(times);
    if let Some(change) = previous.observe(
        ended,
        succeeded,
        json!({
            "primary": primary, "windows": windows, "omitted_windows": targets.omitted,
        }),
    ) {
        session.enqueue(Entry {
            time: ended,
            event: "appbar_probe",
            data: change,
            context: Some(json!({
                "sample": previous_times, "previous_sample": last,
            })),
            change_key: None,
        });
    }
}

fn primary_work_area() -> Option<Value> {
    let monitor = unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    unsafe { GetMonitorInfoW(monitor, &mut info) }
        .as_bool()
        .then(|| {
            json!({
                "monitor_rect": rect(info.rcMonitor), "work_area": rect(info.rcWork),
            })
        })
}

fn window_bounds(session: &Session, window: HWND) -> Value {
    let mut bounds = RECT::default();
    let screen = unsafe { GetWindowRect(window, &mut bounds) }
        .is_ok()
        .then(|| rect(bounds));
    let mut placement = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    let normal = unsafe { GetWindowPlacement(window, &mut placement) }
        .is_ok()
        .then(|| (rect(placement.rcNormalPosition), placement.showCmd));
    let thread = unsafe { GetWindowThreadProcessId(window, None) };
    json!({
        "screen_rect": screen, "normal_placement": normal.map(|(rect, _)| rect),
        "show_cmd": normal.map(|(_, show)| show),
        "window_thread": (thread != 0).then(|| session.label("thread", thread)),
    })
}

fn rect(rect: RECT) -> [i32; 4] {
    [rect.left, rect.top, rect.right, rect.bottom]
}
