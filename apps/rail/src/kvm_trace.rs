//! Opt-in display diagnostics. The sampler never supplies observations to policy.
mod appbar_probe;

use crate::{Event, metrics, notify, platform};
use crossbeam_channel::{Receiver, Sender};
use rail_core::{Display, Layout, Model, Window, model::SnapshotWindowTrace};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, hash_map::RandomState};
use std::hash::{BuildHasher, Hash};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicU64, Ordering},
};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
};

pub const MAX_WINDOWS: usize = 32;
const POLL: Duration = Duration::from_millis(75);
const MAX_DURATION: Duration = Duration::from_secs(30 * 60);
const MAX_BYTES: usize = 32 * 1024 * 1024;
static CURRENT: Mutex<Option<Arc<Session>>> = Mutex::new(None);
static ACTIVE: AtomicU64 = AtomicU64::new(0);
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Copy, Serialize)]
struct Time {
    qpc_us: Option<u64>,
    tick_ms: u64,
}

impl Time {
    fn now() -> Self {
        Self {
            qpc_us: metrics::clock_us(),
            tick_ms: platform::tick(),
        }
    }
}

#[derive(Serialize)]
struct Entry {
    #[serde(flatten)]
    time: Time,
    event: &'static str,
    data: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    context: Option<Value>,
    #[serde(skip)]
    change_key: Option<String>,
}

struct WatchList {
    windows: Vec<Window>,
    omitted: usize,
}

pub struct Session {
    id: u64,
    labels: RandomState,
    entries: Sender<Entry>,
    wake: Sender<()>,
    stop: AtomicBool,
    dropped: AtomicU64,
    comparison: Mutex<Option<(usize, u32, u64)>>,
    appbar_hints: Sender<()>,
    appbar_calls: AtomicU64,
    appbar_in_flight: AtomicU64,
    targets: Mutex<Arc<WatchList>>,
    done: Receiver<()>,
}

pub fn active_id() -> Option<u64> {
    let id = ACTIVE.load(Ordering::Acquire);
    (id != 0).then_some(id)
}

pub fn busy() -> bool {
    CURRENT.lock().unwrap().is_some()
}

pub fn current() -> Option<Arc<Session>> {
    let id = active_id()?;
    CURRENT
        .lock()
        .unwrap()
        .as_ref()
        .filter(|session| session.id == id)
        .cloned()
}

pub fn start(model: &Model) -> Result<u64, String> {
    let mut slot = CURRENT.lock().unwrap();
    if slot.is_some() {
        return Err("The previous KVM capture is still stopping.".into());
    }
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let (entries, incoming) = crossbeam_channel::bounded(256);
    let (wake, hints) = crossbeam_channel::bounded(1);
    let (appbar_hints, appbar_requests) = crossbeam_channel::bounded(1);
    let (finished, done) = crossbeam_channel::bounded(1);
    let session = Arc::new(Session {
        id,
        labels: RandomState::new(),
        entries,
        wake,
        stop: AtomicBool::new(false),
        dropped: AtomicU64::new(0),
        comparison: Mutex::new(None),
        appbar_hints,
        appbar_calls: AtomicU64::new(0),
        appbar_in_flight: AtomicU64::new(0),
        targets: Mutex::new(Arc::new(watch_list(model))),
        done,
    });
    let worker = session.clone();
    // Install the session before the worker can finish and clear it.
    *slot = Some(session);
    ACTIVE.store(id, Ordering::Release);
    if let Err(error) = std::thread::Builder::new()
        .name("rail-kvm-trace".into())
        .spawn(move || {
            let result = capture(&worker, &incoming, &hints, &appbar_requests)
                .map_err(|error| error.to_string());
            {
                let mut slot = CURRENT.lock().unwrap();
                *slot = None;
                ACTIVE.store(0, Ordering::Release);
            }
            let _ = finished.try_send(());
            notify(Event::KvmCaptureFinished { id, result });
        })
    {
        *slot = None;
        ACTIVE.store(0, Ordering::Release);
        return Err(error.to_string());
    }
    Ok(id)
}

pub fn stop() -> Option<Receiver<()>> {
    let slot = CURRENT.lock().unwrap();
    let session = slot.as_ref()?;
    ACTIVE.store(0, Ordering::Release);
    session.stop.store(true, Ordering::Release);
    session.signal();
    let _ = session.appbar_hints.try_send(());
    Some(session.done.clone())
}

fn watch_list(model: &Model) -> WatchList {
    let mut omitted = 0;
    let mut windows = Vec::new();
    for (_, runtime) in model.present() {
        if windows.len() < MAX_WINDOWS {
            windows.push(runtime.window().clone());
        } else {
            omitted += 1;
        }
    }
    WatchList { windows, omitted }
}

impl Session {
    fn label(&self, prefix: &str, value: impl Hash) -> String {
        format!("{prefix}-{:016x}", self.labels.hash_one(value))
    }

    pub fn window(&self, hwnd: usize) -> String {
        self.label("window", hwnd)
    }

    fn lifetime(&self, hwnd: usize, pid: u32, created: u64, token: Option<&str>) -> String {
        self.label("lifetime", (hwnd, pid, created, token))
    }

    fn managed_lifetime(&self, window: &Window) -> String {
        self.lifetime(
            window.hwnd,
            window.pid,
            window.identity.process_created,
            Some(&window.identity.token),
        )
    }

    pub fn desktop(&self, id: &str) -> String {
        self.label("desktop", id)
    }

    pub fn layout(&self, layout: &Layout) -> Value {
        json!({
            "normal_placement": layout.normal, "screen_rect": layout.visible,
            "maximized": layout.maximized, "arranged": layout.arranged, "dpi": layout.dpi,
            "monitor": self.label("surface", &layout.monitor),
            "monitor_rect": layout.monitor_rect, "work_area": layout.work_area,
        })
    }

    pub fn display(&self, display: &Display) -> Value {
        json!({
            "target": self.label("target", &display.target),
            "monitor": self.label("surface", &display.monitor),
            "bounds": display.bounds, "work_area": display.work_area, "dpi": display.dpi,
        })
    }

    pub fn topology(&self, evidence: &platform::DisplayEvidence) -> Value {
        json!({
            "active": evidence.active.as_ref().map(|active| active.iter().map(|d| self.display(d)).collect::<Vec<_>>()),
            "failure": evidence.failure,
            "primary": evidence.primary.as_ref().map(|name| self.label("surface", name)),
            "surfaces": evidence.surfaces.iter().map(|(name, bounds, work_area, dpi)| json!({
                "monitor": self.label("surface", name), "bounds": bounds, "work_area": work_area, "dpi": dpi,
            })).collect::<Vec<_>>(),
            "paths": evidence.paths.iter().map(|path| json!({
                "path": self.label("path", (path.adapter, path.target_id)),
                "available": path.available, "refresh": path.refresh, "rotation": path.rotation,
            })).collect::<Vec<_>>(),
        })
    }

    fn enqueue(&self, entry: Entry) {
        if !self.stop.load(Ordering::Acquire) && self.entries.try_send(entry).is_err() {
            self.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }

    pub fn event(&self, event: &'static str, data: Value) {
        self.enqueue(Entry {
            time: Time::now(),
            event,
            data,
            context: None,
            change_key: None,
        });
    }

    pub fn change(&self, event: &'static str, key: String, data: Value) {
        self.enqueue(Entry {
            time: Time::now(),
            event,
            data,
            context: None,
            change_key: Some(key),
        });
    }

    pub fn signal(&self) {
        let _ = self.wake.try_send(());
    }

    pub fn model_state(&self, model: &Model) {
        let desktop = model.current();
        self.change(
            "controller_context",
            String::new(),
            json!({
                "desktop": desktop.map(|id| self.desktop(id)), "generation": model.generation(),
                "transition_serial": model.transition_serial(), "paused": model.saved().paused,
                "desktop_auto_restore": model.saved().auto_restore,
            }),
        );
        let targets = watch_list(model);
        for window in &targets.windows {
            let key = window.identity.key();
            let record = model.saved().windows.get(&key);
            let memory = desktop.and_then(|id| record?.layouts.get(id));
            let label = self.window(window.hwnd);
            self.change("layout_memory", label.clone(), json!({
                "window": label, "lifetime": self.managed_lifetime(window),
                "desktop": desktop.map(|id| self.desktop(id)),
                "saved": memory.map(|layout| self.layout(layout)),
                "last_usable": record.map(|r| self.layout(&r.last_usable)),
                "minimized_intent": desktop.is_some_and(|id| record.is_some_and(|r| r.minimized_desktops.contains(id))),
            }));
        }
        *self.targets.lock().unwrap() = Arc::new(targets);
    }

    pub fn controller_sample(&self, trace: SnapshotWindowTrace<'_>) {
        let window = self.window(trace.window.hwnd);
        self.enqueue(Entry {
            time: Time::now(),
            event: "controller_sample",
            change_key: Some(window.clone()),
            context: Some(json!({
                "snapshot_tick_ms": trace.tick, "state_tick_ms": trace.state_tick,
                "suppressed_through_ms": trace.suppressed_through,
            })),
            data: json!({
            "window": window, "lifetime": self.managed_lifetime(trace.window),
            "incoming": self.layout(&trace.window.layout), "previous": self.layout(trace.previous),
            "minimized": trace.window.minimized, "responsive": trace.window.responsive,
            "has_popup": trace.window.popup.is_some(), "dragging": trace.dragging,
            "fresh_geometry": trace.fresh_geometry, "admits_state": trace.admits_state,
            "admits_geometry": trace.admits_geometry,
            "pending_sequence": trace.pending_sequence, "recovery_reason": trace.recovery_reason,
            "hold_layout": trace.hold_layout,
            "recovery": trace.recovery.map(|r| json!({
                "original": self.layout(r.original), "display": self.display(r.display),
                "fallback": r.fallback.map(|layout| self.layout(layout)),
                "fallback_since_ms": r.fallback_since, "fallback_confirmed": r.fallback_confirmed,
                "return_seen_ms": r.return_seen, "return_since_ms": r.return_since,
                "return_deadline_ms": r.return_deadline,
            })),
            }),
        });
    }
}

pub fn event(event: &'static str, data: impl FnOnce(&Session) -> Value) {
    if let Some(session) = current() {
        session.event(event, data(&session));
    }
}

pub fn appbar_notification(probe: bool, data: impl FnOnce() -> Value) {
    if let Some(session) = current() {
        session.event("appbar_notification", data());
        if probe {
            let _ = session.appbar_hints.try_send(());
        }
        session.signal();
    }
}

pub struct AppBarCall {
    session: Arc<Session>,
    id: u64,
    operation: &'static str,
}

pub fn appbar_call(operation: &'static str, rect: Option<[i32; 4]>) -> Option<AppBarCall> {
    let session = current()?;
    let id = session.appbar_calls.fetch_add(1, Ordering::Relaxed) + 1;
    session.appbar_in_flight.fetch_add(1, Ordering::Release);
    session.event(
        "appbar_call",
        json!({
            "id": id, "operation": operation, "phase": "before", "rect": rect,
        }),
    );
    let _ = session.appbar_hints.try_send(());
    Some(AppBarCall {
        session,
        id,
        operation,
    })
}

impl AppBarCall {
    pub fn finish(self, result: i64, rect: Option<[i32; 4]>) {
        self.session.event(
            "appbar_call",
            json!({
                "id": self.id, "operation": self.operation, "phase": "after",
                "result": result, "rect": rect,
            }),
        );
        self.session
            .appbar_in_flight
            .fetch_sub(1, Ordering::Release);
        let _ = self.session.appbar_hints.try_send(());
        self.session.signal();
    }
}

pub fn win_event(event: u32, hwnd: usize, event_ms: u64, event_thread: u32) {
    if let Some(session) = current()
        && (event == 3
            || session
                .comparison
                .lock()
                .unwrap()
                .is_some_and(|(handle, _, _)| handle == hwnd)
            || session
                .targets
                .lock()
                .unwrap()
                .windows
                .iter()
                .any(|window| window.hwnd == hwnd))
    {
        session.event(
            "win_event",
            json!({
                "code": event, "window": session.window(hwnd), "generated_tick_ms": event_ms,
                "event_thread": (event_thread != 0).then(|| session.label("thread", event_thread)),
            }),
        );
        session.signal();
    }
}

pub fn shell_snapshot(
    id: u64,
    began_us: Option<u64>,
    ended_us: Option<u64>,
    tick_ms: u64,
    serial: u64,
    evidence: &platform::SnapshotEvidence,
) {
    if let Some(session) = current().filter(|session| session.id == id) {
        session.enqueue(Entry {
            time: Time { qpc_us: ended_us, tick_ms },
            event: "shell_snapshot",
            change_key: Some(String::new()),
            context: Some(json!({
                "began_us": began_us,
                "window_sample_times_us": evidence.sampled.iter().map(|(_, _, _, us)| us).collect::<Vec<_>>(),
            })),
            data: json!({
                "serial": serial, "reason": evidence.reason,
                "published": evidence.reason.is_none(),
                "before": evidence.before.as_ref().map(|sample| session.topology(sample)),
                "after": evidence.after.as_ref().map(|sample| session.topology(sample)),
                "windows": evidence.sampled.iter().map(|(hwnd, layout, minimized, _)| json!({
                    "window": session.window(*hwnd), "layout": session.layout(layout),
                    "minimized": minimized,
                })).collect::<Vec<_>>(),
                "omitted_windows": evidence.omitted_windows,
            }),
        });
    }
}

struct Writer {
    output: BufWriter<std::fs::File>,
    bytes: usize,
    changes: BTreeMap<(&'static str, String), Value>,
    finishing: bool,
    capped: bool,
}

impl Writer {
    fn write(&mut self, entry: &Entry) -> std::io::Result<()> {
        let mut previous = None;
        if let Some(key) = &entry.change_key {
            let key = (entry.event, key.clone());
            if self.changes.get(&key) == Some(&entry.data) {
                return Ok(());
            }
            if self.changes.len() >= 512 {
                self.changes.clear();
            }
            previous = self.changes.insert(key, entry.data.clone());
        }
        let line = if entry.event == "layout_memory" {
            let mut record = serde_json::to_value(entry)?;
            record["previous"] = json!(previous);
            serde_json::to_vec(&record)?
        } else {
            serde_json::to_vec(entry)?
        };
        // A capped trace still has space for its final heartbeat and summaries.
        let limit = if self.finishing {
            MAX_BYTES
        } else {
            MAX_BYTES - 256 * 1024
        };
        if self.bytes.saturating_add(line.len() + 1) > limit {
            self.capped = true;
            return Ok(());
        }
        self.output.write_all(&line)?;
        self.output.write_all(b"\n")?;
        self.bytes += line.len() + 1;
        Ok(())
    }

    fn event(&mut self, event: &'static str, data: Value) -> std::io::Result<()> {
        self.write(&Entry {
            time: Time::now(),
            event,
            data,
            context: None,
            change_key: None,
        })
    }
}

#[derive(Default)]
struct Changed {
    value: Option<Value>,
    last_seen: Option<Time>,
    last_success: Option<Time>,
}

impl Changed {
    fn observe(&mut self, time: Time, success: bool, value: Value) -> Option<Value> {
        let previous = self.last_seen.replace(time);
        let last_success = self.last_success;
        if success {
            self.last_success = Some(time);
        }
        if self.value.as_ref() == Some(&value) {
            return None;
        }
        let old = self.value.replace(value.clone());
        Some(json!({
            "last_old_sample": previous, "last_successful_sample": last_success,
            "first_new_sample": time, "old": old, "new": value,
        }))
    }
}

#[derive(Default)]
struct WindowHistory {
    observation: Changed,
    baseline: Option<[i32; 4]>,
    last_rect: Option<[i32; 4]>,
    last_rect_time: Option<Time>,
    first_smaller: Option<Value>,
}

impl WindowHistory {
    fn observe_rect(&mut self, rect: [i32; 4], time: Time) {
        let baseline = *self.baseline.get_or_insert(rect);
        let size = |r: [i32; 4]| {
            (
                i64::from(r[2]) - i64::from(r[0]),
                i64::from(r[3]) - i64::from(r[1]),
            )
        };
        let (width, height) = size(rect);
        let (original_width, original_height) = size(baseline);
        if self.first_smaller.is_none() && (width < original_width || height < original_height) {
            self.first_smaller = Some(json!({
                "previous": self.last_rect, "previous_sample": self.last_rect_time,
                "smaller": rect, "first_sample": time, "initiator": "unknown",
            }));
        }
        self.last_rect = Some(rect);
        self.last_rect_time = Some(time);
    }
}

struct Sampler {
    topology: Changed,
    windows: BTreeMap<(String, String), WindowHistory>,
    tracked: BTreeMap<usize, Window>,
    foreground_fixture: Option<(usize, u32, u64)>,
    polls: u64,
    failed_topology: u64,
    failed_windows: u64,
    window_attempts: u64,
    skipped_periods: u64,
    last_poll: Option<Instant>,
}

impl Sampler {
    fn poll(&mut self, session: &Session, writer: &mut Writer) -> std::io::Result<()> {
        let began = Instant::now();
        if let Some(previous) = self.last_poll.replace(began) {
            self.skipped_periods += (began.duration_since(previous).as_millis() / POLL.as_millis())
                .saturating_sub(1) as u64;
        }
        self.polls += 1;
        let display_began = Time::now();
        let displays = platform::inspect_displays();
        self.failed_topology += u64::from(displays.failure.is_some());
        if let Some(change) = self.topology.observe(
            Time::now(),
            displays.failure.is_none(),
            session.topology(&displays),
        ) {
            writer.event(
                "windows_topology",
                json!({"sample_started":display_began, "change":change}),
            )?;
        }

        let foreground = unsafe { GetForegroundWindow() };
        let targets = session.targets.lock().unwrap().clone();
        let windows = &targets.windows;
        let omitted = targets.omitted;
        writer.write(&Entry {
            time: Time::now(),
            event: "poll_window_scope",
            data: json!({"managed":windows.len(), "omitted":omitted}),
            context: None,
            change_key: Some(String::new()),
        })?;
        // Keep one unpinned comparison window after the operator gives it focus.
        // Rail's Settings and AppBar never qualify.
        if self.foreground_fixture.is_none()
            && platform::is_z_order_target(foreground)
            && !windows
                .iter()
                .any(|window| window.hwnd == foreground.0 as usize)
        {
            let mut pid = 0;
            unsafe { GetWindowThreadProcessId(foreground, Some(&mut pid)) };
            if pid != 0
                && pid != std::process::id()
                && let Some(created) = rail_compatibility_probe::platform::process_created(pid)
            {
                self.foreground_fixture = Some((foreground.0 as usize, pid, created));
                *session.comparison.lock().unwrap() = self.foreground_fixture;
            }
        }
        let mut handles = Vec::with_capacity(windows.len() + 1);
        let mut previously_tracked = std::mem::take(&mut self.tracked);
        for window in windows {
            let retained = previously_tracked
                .remove(&window.hwnd)
                .filter(|old| old.pid == window.pid && old.identity == window.identity)
                .unwrap_or_else(|| window.clone());
            self.tracked.insert(window.hwnd, retained);
            handles.push((
                window.hwnd,
                session.managed_lifetime(window),
                "managed",
                platform::validate(window),
            ));
        }
        // A temporary inventory gap must not hide a resize from the sampler.
        for (hwnd, window) in previously_tracked
            .into_iter()
            .take(MAX_WINDOWS - windows.len())
        {
            let valid = platform::validate(&window);
            handles.push((hwnd, session.managed_lifetime(&window), "retained", valid));
            if valid {
                self.tracked.insert(hwnd, window);
            }
        }
        if let Some((hwnd, pid, created)) = self.foreground_fixture
            && !handles.iter().any(|(handle, ..)| *handle == hwnd)
        {
            let mut current_pid = 0;
            unsafe { GetWindowThreadProcessId(platform::hwnd(hwnd), Some(&mut current_pid)) };
            let valid = current_pid == pid
                && rail_compatibility_probe::platform::process_created(pid) == Some(created);
            handles.push((
                hwnd,
                session.lifetime(hwnd, pid, created, None),
                "foreground_comparison",
                valid,
            ));
        }
        for (hwnd, lifetime, scope, valid) in handles {
            self.window_attempts += 1;
            let label = (session.window(hwnd), lifetime);
            if self.windows.len() >= 128 && !self.windows.contains_key(&label) {
                self.failed_windows += 1;
                continue;
            }
            let history = self.windows.entry(label.clone()).or_default();
            let handle = platform::hwnd(hwnd);
            let sample_began = Time::now();
            let layout = valid.then(|| platform::layout(handle)).transpose();
            let frame = layout
                .as_ref()
                .ok()
                .and_then(Option::as_ref)
                .and_then(|_| extended_frame(handle));
            let visible = valid && unsafe { IsWindowVisible(handle) }.as_bool();
            let minimized = valid && unsafe { IsIconic(handle) }.as_bool();
            let sampled = Time::now();
            let success = matches!(layout, Ok(Some(_)));
            let data = match layout {
                Ok(Some(layout)) => {
                    if let Some(rect) = layout.visible.filter(|_| !minimized && visible) {
                        history.observe_rect(rect, sampled);
                    }
                    json!({
                        "layout": session.layout(&layout), "dwm_frame": frame, "scope": scope,
                        "visible": visible, "minimized": minimized, "foreground": foreground == handle,
                    })
                }
                other => {
                    self.failed_windows += 1;
                    json!({"unavailable": if other.is_err() { "layout_query_failed" } else { "window_identity_changed" }})
                }
            };
            if let Some(change) = history.observation.observe(sampled, success, data) {
                writer.event(
                    "windows_geometry",
                    json!({
                        "window": label.0, "lifetime": label.1, "sample_started": sample_began,
                        "change": change,
                    }),
                )?;
            }
        }
        Ok(())
    }

    fn heartbeat(&mut self, session: &Session, writer: &mut Writer) -> std::io::Result<()> {
        writer.event(
            "poll_heartbeat",
            json!({
                "polls": std::mem::take(&mut self.polls),
                "topology_failures": std::mem::take(&mut self.failed_topology),
                "window_attempts": std::mem::take(&mut self.window_attempts),
                "window_failures": std::mem::take(&mut self.failed_windows),
                "estimated_missed_periods": std::mem::take(&mut self.skipped_periods),
                "dropped_events": session.dropped.swap(0, Ordering::Relaxed),
            }),
        )?;
        writer.output.flush()
    }
}

fn extended_frame(window: HWND) -> Option<[i32; 4]> {
    let mut rect = RECT::default();
    unsafe {
        DwmGetWindowAttribute(
            window,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&mut rect as *mut RECT).cast(),
            size_of::<RECT>() as u32,
        )
    }
    .ok()?;
    Some([rect.left, rect.top, rect.right, rect.bottom])
}

fn capture(
    session: &Session,
    incoming: &Receiver<Entry>,
    hints: &Receiver<()>,
    appbar_requests: &Receiver<()>,
) -> std::io::Result<PathBuf> {
    let dir = crate::store::known_folder(&windows::Win32::UI::Shell::FOLDERID_LocalAppData)
        .map_err(std::io::Error::other)?
        .join("VirtualDesktopRail")
        .join("KvmCaptures");
    std::fs::create_dir_all(&dir)?;
    let name = windows::core::GUID::new().map_err(std::io::Error::other)?;
    let path = dir.join(format!("kvm-{name:?}.jsonl"));
    record_capture(session, incoming, hints, appbar_requests, &path)?;
    Ok(path)
}

fn record_capture(
    session: &Session,
    incoming: &Receiver<Entry>,
    hints: &Receiver<()>,
    appbar_requests: &Receiver<()>,
    path: &Path,
) -> std::io::Result<()> {
    std::thread::scope(|scope| {
        let observer = std::thread::Builder::new()
            .name("rail-kvm-appbar".into())
            .spawn_scoped(scope, || appbar_probe::run(session, appbar_requests));
        let result = record_samples(session, incoming, hints, observer.is_ok(), path);
        session.stop.store(true, Ordering::Release);
        let _ = session.appbar_hints.try_send(());
        result
    })
}

fn record_samples(
    session: &Session,
    incoming: &Receiver<Entry>,
    hints: &Receiver<()>,
    appbar_observer: bool,
    path: &Path,
) -> std::io::Result<()> {
    let mut writer = Writer {
        output: BufWriter::new(std::fs::File::create_new(path)?),
        bytes: 0,
        changes: BTreeMap::new(),
        finishing: false,
        capped: false,
    };
    writer.event(
        "capture_started",
        json!({
            "schema": 2, "build": crate::version::info(), "poll_period_ms": POLL.as_millis(),
            "appbar_observer": appbar_observer,
            "windows": rail_compatibility_probe::platform::os_version().ok(),
            "time_unix_ms": std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
                .ok().map(|time| time.as_millis()),
        }),
    )?;
    notify(Event::KvmCaptureStarted {
        id: session.id,
        path: path.to_owned(),
    });
    let mut sampler = Sampler {
        topology: Changed::default(),
        windows: BTreeMap::new(),
        tracked: BTreeMap::new(),
        foreground_fixture: None,
        polls: 0,
        failed_topology: 0,
        failed_windows: 0,
        window_attempts: 0,
        skipped_periods: 0,
        last_poll: None,
    };
    sampler.poll(session, &mut writer)?;
    writer.output.flush()?;
    let started = Instant::now();
    let timer = crossbeam_channel::tick(POLL);
    let heartbeat = crossbeam_channel::tick(Duration::from_secs(1));
    while !session.stop.load(Ordering::Acquire)
        && !writer.capped
        && started.elapsed() < MAX_DURATION
    {
        crossbeam_channel::select! {
            recv(timer) -> _ => sampler.poll(session, &mut writer)?,
            recv(hints) -> _ => {
                if !session.stop.load(Ordering::Acquire)
                    && sampler.last_poll.is_some_and(|time| time.elapsed() >= Duration::from_millis(25))
                {
                    sampler.poll(session, &mut writer)?;
                }
            }
            recv(heartbeat) -> _ => sampler.heartbeat(session, &mut writer)?,
            recv(incoming) -> entry => {
                if let Ok(entry) = entry { writer.write(&entry)?; }
            }
        }
    }
    session.stop.store(true, Ordering::Release);
    for entry in incoming.try_iter().take(256) {
        if writer.capped {
            session.dropped.fetch_add(1, Ordering::Relaxed);
        } else {
            writer.write(&entry)?;
        }
    }
    writer.finishing = true;
    sampler.heartbeat(session, &mut writer)?;
    for ((window, lifetime), history) in sampler.windows {
        writer.event("window_summary", json!({
            "window":window, "lifetime":lifetime, "baseline": history.baseline, "first_smaller": history.first_smaller,
            "last_frame": history.last_rect, "last_frame_sample": history.last_rect_time,
        }))?;
    }
    writer.event(
        "capture_finished",
        json!({
            "reason": if writer.capped { "size_limit" }
                else if started.elapsed() >= MAX_DURATION { "time_limit" } else { "stopped" },
        }),
    )?;
    writer.output.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn time(tick_ms: u64) -> Time {
        Time {
            tick_ms,
            qpc_us: Some(tick_ms * 1000),
        }
    }

    #[test]
    fn steady_polls_are_silent_and_bracket_the_next_transition() {
        let mut state = Changed::default();
        assert!(state.observe(time(0), true, json!("external")).is_some());
        assert!(state.observe(time(75), true, json!("external")).is_none());
        let failed = state
            .observe(time(150), false, json!("query failed"))
            .unwrap();
        assert_eq!(failed["last_old_sample"]["tick_ms"], 75);
        assert!(
            state
                .observe(time(225), false, json!("query failed"))
                .is_none()
        );
        let change = state.observe(time(300), true, json!("internal")).unwrap();
        assert_eq!(change["last_successful_sample"]["tick_ms"], 75);
        assert_eq!(change["first_new_sample"]["tick_ms"], 300);
        assert_eq!(change["new"], "internal");
    }

    #[test]
    fn window_summary_distinguishes_a_move_from_a_resize() {
        let mut window = WindowHistory::default();
        window.observe_rect([100, 100, 700, 500], time(0));
        window.observe_rect([0, 0, 600, 400], time(75));
        assert!(window.first_smaller.is_none());
        window.observe_rect([0, 0, 500, 300], time(150));
        window.observe_rect([100, 100, 700, 500], time(225));
        let shrink = window.first_smaller.unwrap();
        assert_eq!(shrink["previous"], json!([0, 0, 600, 400]));
        assert_eq!(shrink["first_sample"]["tick_ms"], 150);
        assert_eq!(window.last_rect, window.baseline);
    }

    #[test]
    fn capture_polls_without_notifications_and_samples_an_appbar_burst() {
        let path = std::env::temp_dir().join(format!(
            "rail-kvm-capture-test-{:?}.jsonl",
            windows::core::GUID::new().unwrap(),
        ));
        let (entries, incoming) = crossbeam_channel::bounded(256);
        let (wake, hints) = crossbeam_channel::bounded(1);
        let (appbar_hints, appbar_requests) = crossbeam_channel::bounded(1);
        let session = Session {
            id: 0,
            labels: RandomState::new(),
            entries,
            wake,
            stop: AtomicBool::new(false),
            dropped: AtomicU64::new(0),
            comparison: Mutex::new(None),
            appbar_hints,
            appbar_calls: AtomicU64::new(0),
            appbar_in_flight: AtomicU64::new(0),
            targets: Mutex::new(Arc::new(WatchList {
                windows: Vec::new(),
                omitted: 0,
            })),
            done: crossbeam_channel::never(),
        };
        let found_probe = std::thread::scope(|scope| {
            let worker = scope
                .spawn(|| record_capture(&session, &incoming, &hints, &appbar_requests, &path));
            let deadline = Instant::now() + Duration::from_secs(8);
            let mut requested = false;
            let found = loop {
                if let Ok(log) = std::fs::read_to_string(&path) {
                    if log.contains("\"event\":\"appbar_probe\"") {
                        break true;
                    }
                    if !requested && log.contains("poll_heartbeat") {
                        session.appbar_hints.try_send(()).unwrap();
                        requested = true;
                    }
                }
                if worker.is_finished() || Instant::now() >= deadline {
                    break false;
                }
                std::thread::sleep(Duration::from_millis(20));
            };
            session.stop.store(true, Ordering::Release);
            session.signal();
            worker.join().unwrap().unwrap();
            found
        });
        let log = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert!(found_probe);
        let records = log
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .collect::<Vec<_>>();
        assert_eq!(records.first().unwrap()["event"], "capture_started");
        assert_eq!(records.last().unwrap()["event"], "capture_finished");
        assert_eq!(records.last().unwrap()["data"]["reason"], "stopped");
        assert!(
            records
                .iter()
                .any(|entry| entry["event"] == "windows_topology")
        );
        let heartbeat = records
            .iter()
            .find(|entry| entry["event"] == "poll_heartbeat")
            .unwrap();
        assert!(heartbeat["data"]["polls"].as_u64().unwrap() >= 2);
        let probe = records
            .iter()
            .find(|entry| entry["event"] == "appbar_probe")
            .unwrap();
        assert!(probe["context"]["sample"]["work_area_read"]["tick_ms"].is_u64());
        assert!(probe["context"]["previous_sample"].is_null());
        assert!(
            probe["data"]["new"]["windows"]
                .as_array()
                .unwrap()
                .is_empty()
        );
    }
}
