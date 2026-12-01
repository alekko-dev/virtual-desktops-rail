# Testing and verification

Use this guide to verify a particular build. [Architecture](Architecture.md) explains
the behavior under test. [Status and roadmap](Status-and-Roadmap.md) lists open
verification work. [Engineering evidence](Engineering-Evidence.md) preserves scoped
historical results and limitations; consult the relevant entry when selecting checks.

## Verification layers

For code changes, run `./scripts/check-dev.ps1`: formatting, warnings-denied Clippy,
locked workspace tests, version contracts and release builds. Pure controller tests
exercise ordering, identity reuse, geometry, cancellation, recovery and late actions
with fake observations. Seeded event sequences check the same invariants across mixed
inputs. Reproduce a failing sequence by seed and reduce it to a named regression.
Storage and helper tests cover bounds, atomic replacement, corruption recovery,
session merging, argument contracts and subprocess failures.
For provenance changes, also run `./scripts/test-versioning.ps1 -Provenance`.

For UI or interaction changes, inspect screenshots of the actual app and exercise
real pointer/keyboard input through the installed computer-use skill. Independently
observe foreground, visibility, placement and integration state. CLI controls and
controller tests cannot certify rendering, focus, tooltips or click behavior.

## Evidence standards and desktop safety

Run desktop tests serially in an unlocked, awake Explorer session. Use owned fixtures
and disposable app data. Record the OS build/revision, binary hash or source revision,
privilege/session type, display/DPI, workload, automation style and observation method.
Use explicit passed, failed, unavailable and not-run outcomes. State whether a result
came from a native harness, actual product CLI, real input or a physical device.

Preserve user windows, desktop identities/names, pins, preferences and data. Verify
PID, executable and creation time before stopping an owned process. After ambiguous
desktop creation, do not guess ownership; remove only verified empty test desktops.
Restore automation visibility off and any temporarily changed setting. Compare work
areas with display topology as well as reservations: a user display resize is not
permission to overwrite global work area. Explorer restart tests require a recorded
recoverable checkpoint. Stop input on lock/disconnection or failed observation.

Report scoped results on the relevant change. A result on one Windows revision or VM
covers that environment. Release readiness requires the applicable native workflows
and representative machines.
Preserve findings that inform future work in [Engineering evidence](Engineering-Evidence.md),
including tests that passed before a fix and therefore did not reproduce the failure.

## Computer-use procedure

Observe, inspect, perform one meaningful input, then observe again. Refresh targets
after renders and follow the installed skill's current selection and recovery rules.
Do not construct automation targets from diagnostic HWNDs.

The normal passive TOOLWINDOW rail can be absent from automation inventories. For
real-button checks, temporarily expose it:

```powershell
./scripts/Invoke-Rail.ps1 --automation-ui on
# Select the observed rail and exercise its actual controls.
./scripts/Invoke-Rail.ps1 --automation-ui off
```

This changes discoverability, so test normal passive-style presence, fullscreen and
Task View exclusion separately. The exposed style can cause shell cloaking after a
switch.
See [automation recovery](Troubleshooting.md#passive-rail-absent-from-desktop-automation).

## Interactive regression matrix

Exercise the workflows affected by the change. Include a real Task View pin cycle
when changing discovery, an independent foreground observer when changing restore
or focus, and the passive rail when changing AppBar or shell presentation.

| Area | Repeatable scenarios and observations |
| --- | --- |
| Rendering/input | Active desktop shape/colors, icon visibility indicators, Settings/notices, hover tooltips, actual restore/focus/second-click minimize, keyboard focus, Done and Exit |
| Desktop/pin integration | GUID/event identity across desktops; rail and Windows switches; actual Task View window/app pin/unpin cycles; closing/unpinning removes entries; minimized windows remain eligible |
| Layouts/auto-restore | A/B/A normal and maximized layouts; saved/unsaved destinations; clamped fallback; duplicate windows; manual and stable external learning; unchanged automatic layout memory and independent foreground anchor |
| Ordering | Rapid/coalesced A/B/A, pending minimize followed by restore, stalled/partial actions, timeout quarantine, late completion, held drag, destruction and fresh/reused identities |
| Baselines/recovery | Startup, pause/resume, preference changes, retry and restart produce no immediate window actions; live duplicates retain memory; app restarts receive fresh identities; singleton/settings delivery |
| Modal/fullscreen | Owner/dialog restore and minimize together; stalled targets leave rail responsive; passive-style fullscreen yield/recovery preserves application foreground |
| Presentation | Animated shell switches, instant rail switches, rapid replacement, same-desktop Task View dismissal, Windows animations off, no residual clipping/timer, fixed AppBar bounds and Task View thumbnails |
| Display/session/accessibility | Mixed DPI, primary changes, unplug/replug, sleep/resume, lock/unlock, Explorer restart, light/dark/high contrast, screen-reader/keyboard review and ordinary app workflows |

### Desktop name, picker and rename

- Verify the name fits fully or hides at the layout boundary. Exercise Unicode and
  emoji fallback, DPI changes, tint and the visibility preference.
- Click the name to open the picker and click again to dismiss. Check desktop order,
  current marker, separate gray hover on inactive rows, hover clearing, scrolling and
  work-area clamping. Drag away from a captured name press and release to check
  cancellation. An inventory change should dismiss an outdated picker.
- Drag inactive and active rows in both directions using the right-hand grip;
  independently compare Windows order and active GUID before/after. Verify the
  open hand on hover. Move slowly across row boundaries
  within the grip column and check for cursor flicker. The hand should close on
  press and stay closed through the drag. Check that the entire row holds its
  vertical offset from the pointer, neighbors shift into place, and the active
  marker follows its row. Check cursor reset on release or leave, grip clicks
  without movement, same-row drops, outside release, Escape, capture loss and
  inventory changes. Confirm the menu stays open after a drop, labels and the
  current marker refresh, and another reorder works. Compare cursor size with
  vertical-name hover and repeat on a list tall enough to scroll.
  Restore the original order.
- Select a desktop by pointer and by arrows followed by Enter. Confirm the
  destination independently. Check Escape, outside click and deactivation.
- Right-click the name, or press F2 on a focused dot. Confirm the editor
  opens without switching desktops. Test Tab, Enter, Cancel and outside dismissal.
  Confirm tooltip, accessible name and Task View readback agree after a save.
- Exercise duplicate, empty and long names, an unavailable target, and reopening
  while a rename is pending. Errors should preserve editable text and an older reply
  should leave a newer editor open. Restore original names afterward.

- With owned temporary desktops, right-click a dot and inspect the deletion
  titleless popup beside the dot, shared rename styling, wrapped names and initially
  focused Cancel. Test Escape, Cancel, outside click and deactivation without changes,
  then Remove for active and inactive targets. Independently verify removal, window
  migration, switching to the preceding desktop only for active deletion, and
  unchanged current identity for inactive deletion. Cover first-desktop fallback,
  last-desktop protection and stale confirmation after desktop reorder/switch.

### Theme and Settings

Check Applications, Windows and Both with different app and system modes. Change the
target on an otherwise idle rail and check the tooltip, accessible description and
destination glyph immediately. Exercise pointer and keyboard activation. Check light,
dark and contrast themes, moving Settings between displays, constrained work areas,
notice expansion/scrolling and focus through relayout.

### Native Snap procedure

The executor regressions distinguish live arranged state from stale cached state at
minimize dispatch, require two matching visible observations after a placement-free
reveal, and reject ordinary-placement and topology fallbacks that would replace
saved/live Snap state. They also assert that an unrelated foreground is not targeted
by explicit restoration and automatic restoration never requests foreground. These
checks do not expose or certify native shell group membership.

For manual and automatic Snap restores, accepted-but-unapplied native requests must
leave the fake window iconic, time out without false verification, retain the
outstanding slot, and reject another dispatch as busy. A late external restore must
produce two matching visible observations before releasing that slot without focus.
The Snap path shares the ordinary `SW_SHOWNOACTIVATE` native method and fake; there
is no separate reveal implementation that assumes a different show command restores.

The superseded-minimize regression starts with an ordinary controller snapshot,
snaps only in the native fake, dispatches minimization and admits the destination's
minimized/arranged=false snapshot before verification settles. Deliver the original
native sample both before and after that snapshot. The destination request must
retain the Snap evidence and issue zero placement/reveal/focus commands under either
the default minimize policy or the opt-out decline policy, without stale memory/intent
commits. Controller regressions also cover timeout/late delivery, newer unsnap/Snap
observations and drag captures, display changes and return to the old topology,
identity/HWND/PID replacement/removal, same-tick causal baselines and duplicate reports.
An action's eventual completion timestamp must never make its old pre-minimize
sample newer than a contradictory observation. See the cache admission contract in
[Architecture](Architecture.md#native-snap-preservation).

Use two group members and a separate owned unsnapped observer. Larger-group tests
require explicit user scope.
Create a genuine group and confirm an explicit Task View Group thumbnail before
testing. Adjacent rectangles or `IsWindowArranged` alone do not establish membership.
Automation activation can alter an arrangement or dismiss the Snap flyout; inspect
from the independent observer and reject ambiguous starting states.

For each saved/unsaved destination and pinned/unpinned combination, test visible and
independently verified minimized starts, auto-restore on/off, actual rail restore and
an A/B/A trip. Observe normal restore bounds, visible screen bounds, arranged and
minimized/maximized state, foreground, memory and pending/quarantine state. Check
unpinned members separately. Verify the original drag-away size and shared-edge resize.
Confirm group membership afterward. Native reveal tests do not substitute for product
automatic switches or shell group actions. Remaining combinations belong in
[Status](Status-and-Roadmap.md#planned-work).

With **Minimize snapped windows on other desktops** disabled, Snap mismatch
regressions must cover both explicit rail restoration and an automatic
destination restore (without a user-minimized preference on that destination):

1. Save an ordinary layout on the destination, then establish and visually confirm a
   two-member Snap Group elsewhere. Let the rail observe the visible snapped member,
   minimize it, and request the ordinary destination layout. Expect the existing Snap
   notice, unchanged minimized state and placement, no pending/quarantined action,
   and no show/placement dispatch. Restore through Windows afterward and confirm the
   original Group thumbnail and shared-edge resize still work.
2. Save a Snap layout, then maximize the same live window and minimize it. Confirm
   `WPF_RESTORETOMAXIMIZED`, keeping the same normal restore bounds to isolate the
   mismatch. Request the saved Snap layout. Expect rejection before any show/placement
   dispatch, continued minimization and no pending/quarantined action after two seconds.
   Confirm another rail action remains usable. With a user-minimized destination
   preference, expect no automatic request at all.

Use the separate owned unsnapped observer as the foreground anchor; inspect foreground
before/after each rejected automatic request and after native minimize. Confirm Group
membership through shell UI, not arranged flags or adjacent geometry. The executor fake
checks the empty native-call log and released controller/executor slots for both
request sources, but does not model `SW_MINIMIZE` activation effects or native Groups.

Also verify a matching saved Snap layout still reveals without placement,
manual reveal can focus only after verification, automatic reveal preserves the
independent observer foreground and background Z-order behind uncloaked peers that were above the window before minimization, and the rail's own minimize preserves the Group.
After visibly unsnapping the target, an ordinary saved restore must work again.
Also snap immediately before rail minimization, before another inventory poll, and
check that a subsequent incompatible ordinary restore is still declined.

For the default-on **Minimize snapped windows on other desktops** preference, save an
ordinary destination and establish native Snap on another desktop. With auto-restore
on, returning to the ordinary destination must minimize without placement, foreground
request, geometry/intent changes or a new mismatch notice. A matching saved Snap
destination can still reveal. Test both visible and already-minimized starts, a snap
newer than the last controller poll, and native restore bounds slightly outside the
work area. Explicit rail reveal must preserve snapping and destination geometry;
it clears only that desktop's minimized intent. After a confirmed visible unsnap,
ordinary auto-restoration works again. Uncheck the option and repeat: incompatible
automatic restoration is declined, leaving the current visible Snap unchanged.
Settings changes apply at the next switch, do not move windows immediately and must
cancel stale queued automatic work. Check default migration from configuration without
the field, explicit opt-out persistence across restart and cross-session preference
merges, pause/recovery, accepted-but-unverified minimization and late completion.

For the zero-dispatch mismatch procedure, explicitly disable this
preference when testing automatic requests because the enabled policy requests
minimization. Disable it for manual decline scenarios too. Confirm native Group
membership through the shell UI.

With Settings open, inspect the expanded Snap notice after either rejection. Restore
or raise the affected member successfully through real rail input and inspect the
notice disappearing and Settings returning to compact height. Repeat with a different
member's successful action: the notice must remain. Native reveal into the same
incompatible arrangement must also retain it. Restore the rejected saved arrangement
through Windows and wait for a fresh observation: it may clear only under the precise
[observation predicate](Architecture.md#native-snap-preservation). Close/unpin or
replace the affected identity and confirm its notice clears without affecting other
warnings. Keep an independent foreground anchor for automatic paths.

Deterministic `snap_notice_*` executor/controller regressions cover explicit and
automatic recovery, raise, API acceptance without completion, unrelated-window
success, superseded generations/sequences, quarantined late results, stale/equal-tick
snapshots and newer drag capture, visible but still incompatible geometry/state,
confirmed ordinary unsnap, identity removal/replacement and temporary pending omission.
They also preserve timeout/storage/report text and prevent report-picker cancellation
from resurrecting a recovered notice. Existing mismatch tests still require zero
native show/placement calls, unchanged memory and no pending/quarantined action.

### Minimized-intent procedure

With auto-restore enabled and owned app-pinned fixtures, minimize before any geometry
is saved, restore manually, then establish distinct A/B layouts and minimize only on
B. Verify return to B preserves its preference while A restores independently.
Exercise title-bar and rail minimize, keyboard restore, restart and paused manual
changes. Automatic actions must not change intent. Observe stored preferences,
actual visibility, pending/quarantine state and independent foreground.

For external restoration, cover restore-then-drag and the first snapshot after a
verified minimize. Require fresh reachable matching post-drag observations; duplicate
ticks must not advance stability or replace cached state. Deterministic tests cover
exact delivery races. Use actual taskbar restores, immediate switches after native
minimize, and snapped windows for the complementary live checks.

### Presentation procedure

Exercise the shell's animated path as well as `winvd::switch_desktop`, which is an
immediate path. Cloak/topmost flags can stay unchanged while DWM omits the rail's
pixels; observe composed screen pixels and actual Task View thumbnails too. Finite
pixel samples establish detected transitions, not every-frame smoothness.
Task View entry alone is insufficient: confirm actual dismissal without a desktop
change, then check full width, buttons, foreground and absence of a residual hold/timer.
An Explorer shell activation process exit code alone does not establish the UI result.
Respect reduced motion and distinguish a skipped effect from failed presentation.
Mouse drags or completed switches do not reproduce a cancelled multi-finger gesture.

### Diagnostic report procedure

Open Settings through real input and inspect **Save diagnostic report…** and the local
save picker. Test save, cancel, overwrite and a long absolute destination. Verify the
archive has `README.txt`, `report.json` and bounded `events.jsonl`; check the
[privacy contract](Architecture.md#stack-and-source-map) and explicit unavailable
fresh-observation results when identity revalidation fails. Do not upload the archive
as part of a test. While the picker is open, cause an owned-fixture event and verify
the nested UI loop continues draining work without unintended actions or queue overflow.

## Compatibility tools

Build first, read each tool's `--help`, and close old owned fixtures before another
exercise. Build/run setup is in [Development](Development.md).

```powershell
./target/release/rail-compatibility-probe.exe --output artifacts/compatibility.json
./target/release/rail-native-smoke.exe --windows 2 --delay-ms 1500
./target/release/rail-native-smoke.exe --probe
./target/release/rail-compatibility-exercise.exe --run-owned-fixture
./target/release/rail-compatibility-exercise.exe --run-pin-discovery
./target/release/rail-compatibility-exercise.exe --run-window-control
./target/release/rail-desktop-exercise.exe --run-desktop-fixture
./target/release/rail-desktop-exercise.exe --run-appbar-fixture
```

| Tool | Capability and boundary |
| --- | --- |
| Read-only compatibility probe | Does not switch, pin or control windows. `--observe-seconds 1..60` collects GUIDs/names, events and one-second pin samples in an owned subprocess with a duration-plus-ten-second watchdog. Schema-2 reports contain transient candidate metadata, not titles or persistent window identities. Queues/output are bounded; dropped events, a changing desktop or no queryable candidates make the sample unavailable. Exit 0 means collected, 2 unavailable, 1 invocation/report I/O failure. |
| Native smoke | One to four identical windows in one process; closing one preserves the others. Supports move/resize, minimize/maximize, an owned modal and `--delay-ms 0..10000` UI-thread stall. `--probe` reads foreground, bounds, DPI and display size. |
| Owned/pin/control exercises | Mutate only owned fixtures and restore their pins. Pin discovery measures four API-triggered transitions over about 42 seconds; it does not measure Task View click latency. Window control distinguishes acceptance, visibility, focus and completion, including modal/stalled cases. Individual shell workers have ten-second deadlines. Exit 0 passed, 2 failed/unavailable, 1 invalid invocation. Keep native smoke beside the exercise. |
| Desktop/AppBar exercise | Creates and names only temporary desktops, checks GUID events, returns to the original, removes verified empty owned desktops and checks work-area cleanup. AppBar mode also observes maximization and DWM cloaking. The `rail-native-smoke --appbar` prototype is not the actual product. |
| Fullscreen smoke | `--run-owned-fullscreen` opens a disposable borderless fullscreen fixture; `--inspect-rail` reads topmost state. Tests yield/recovery separately from desktop switching. |

To establish actual Task View pin origin, run:

```powershell
./target/release/rail-compatibility-exercise.exe --record-task-view > artifacts/compatibility-task-view.json
```

Wait for readiness, then use Task View to pin one fixture window, unpin it, pin all
fixture app windows and unpin them, leaving at least two seconds between changes.
Recording lasts about two minutes and does not mutate pins while observing. Both
cycles and operator confirmation of Task View origin are required; API changes alone
do not establish origin. Probe formats are not the privacy-filtered support ZIP.

## KVM display round trip

When a KVM switches the shared external monitor to another laptop and back, the
same windows should recover their external-monitor position and size once that
display is usable again. Windows may move, resize or minimize windows during the
internal-only phase. Keep the laptop awake and unlocked and leave the fixtures
alone between the two transitions.

### Replay without changing displays

Run this from the repository root with the pinned Rust toolchain.

```powershell
cargo test --locked -p virtual-desktop-rail --bin virtual-desktop-rail kvm_display_round_trip
```

The test drives the production controller and action executor with simulated
native observations on the same virtual desktop. It establishes a saved large
display layout, reports the target absent and the window fitted to a smaller panel,
then reports the original target with the window still using the smaller bounds.
The regular test suite requires the original visible frame, normal restore bounds
and saved layout after reconnect, with one geometry operation and no show, focus
or Z-order calls. Companion cases cover Windows restoring the window itself,
stale observations, a fresh baseline, drag cancellation, and a work-area-only
change.

This replay starts at the snapshot boundary. Use the hardware procedure for
evidence of the KVM's display events and Windows' actual window placement.

### Hardware comparison

Plan a PowerShell runner around `rail-native-smoke` and the existing owned-fixture
pin and window-control helpers. Add a Per-Monitor V2 Win32 observer that reads
specific owned HWNDs even when they are in the background. The smoke tool's
`--probe` reads only the foreground window. Run in an isolated interactive
Windows session with disposable Rail data. Keep runs serial.

1. **Preflight.** Record the Windows revision, Rail build, display driver, active
   and available display paths, primary display, bounds, work areas and DPI. For
   hardware runs record the KVM model, connection type, EDID mode if known and
   Windows' **Remember window locations based on monitor connection** and
   **Minimize windows when a monitor is disconnected** settings. Keep those
   settings fixed across runs. Verify Explorer, console/display access and
   fixture ownership before applying any transition.
2. **Prepare the fixtures.** Use two ordinary, visible, unsnapped windows of the
   same fixture type. Pin one window individually and verify that the other is
   unpinned. Position both well away from the top left of the larger work area
   and use sizes and offsets that cannot fit unchanged on the smaller screen.
   Record a stable baseline for each window and verify Rail inventory when Rail
   is running. Start with the same virtual desktop throughout.
3. **Drive the display transition.** First use observe-only mode on the affected
   KVM. Start recording, signal readiness, and have an operator switch to the
   other laptop and back after a fixed dwell that allows the internal-only phase
   to settle. Record the switch times so all three phases can be located even if
   Windows keeps the external target present. Retain that trace as a separate
   scenario.
4. **Automate the equivalent transition when available.** On a disposable
   console with two available display targets, capture the original paths and
   modes with `QueryDisplayConfig`. Validate the two temporary configurations
   with `SetDisplayConfig` and use supplied paths and modes without saving
   them to the display database. Match the hardware trace's large and small
   work areas, active targets and primary role as closely as possible. Require
   observed topology and work-area changes after both transitions. A single
   display with a smaller supported mode can exercise work-area shrinking via
   `ChangeDisplaySettingsExW` after `CDS_TEST`. Report that as a resize-only
   case. It does not exercise external target loss or KVM reconnection.
5. **Observe before, during and after.** Write timestamped JSON lines with
   fixture identity, target identity, monitor and work-area rectangles, DPI,
   visible frame from DWM, raw `GetWindowPlacement` normal rectangle and window
   state, including visibility, minimization, maximization and foreground. Log both raw
   workspace placement and its screen-space conversion. Sample at about 100 ms
   around transitions and require at least one second of stable observations per
   phase. Use a bounded timeout and continue sampling through a fixed settling
   period after the external target returns. At phase boundaries
   capture Rail's `--status` for the owned windows, including AppBar state,
   desktop GUID, current and saved layouts, minimized intent and pending
   actions. If attribution is unclear, align the native trace with Rail's
   window-action acceptance and completion events from a diagnostic report.
6. **Clean up.** In automated mode use an independent rollback watchdog and
   restore the exact original display configuration in cleanup. Verify the
   active paths, modes and work areas after removing the owned Rail AppBar.
   Undo fixture pins and close only verified owned processes.

The runner uses [QueryDisplayConfig](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-querydisplayconfig),
[SetDisplayConfig](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setdisplayconfig),
[ChangeDisplaySettingsExW](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-changedisplaysettingsexw),
[GetWindowPlacement](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getwindowplacement)
and [DWM window attributes](https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/ne-dwmapi-dwmwindowattribute).
See [Windows multi-monitor settings](https://support.microsoft.com/en-gb/windows/hardware/display-graphics/how-to-use-multiple-monitors-in-windows)
for the connection-related preferences.

### Comparison and result

Run the same sequence first with Rail stopped, then with Rail running and
auto-restore off. Verify Rail and its reservation are gone for the stopped run.
Use fresh matched fixtures for each run. Repeat with auto-restore on if the
running case differs, or if the reporter uses it. If the same-desktop sequence
passes, run a separate variant that seeds distinct layouts on two owned desktops
and performs a scripted A/B/A trip after returning to the external monitor.
Capture the post-return result before initiating that virtual-desktop trip.

- The issue reproduces when the original external monitor, negotiated mode, DPI and work
  area have returned, but the same fixture has kept its smaller geometry or
  shifted position. Keep the trace and the edge deltas from the baseline.
- The tested sequence passes when, after the external context returns, the
  visible frame and normal restore rectangle match their own pre-switch baselines
  on the original monitor, with a starting tolerance of two physical pixels per
  edge. The window also resumes its original show state. Compare Rail runs
  against their own baseline so its work-area reservation is accounted for.
- Record a separate failure if the external context returns but a fixture loses its
  original show state or fails another assertion with a different symptom.
- Mark the result unavailable if the required display phases or window observations
  cannot be verified. A resize-only pass or a KVM switch that keeps the external display
  active throughout leaves the internal-only round trip open.

A failure with Rail stopped shows Rail is unnecessary for that failure. A
running-only failure on both windows points first to AppBar/work-area behavior.
A running-only failure on the pinned fixture calls for comparing the first
native geometry change with saved-layout updates and verified Rail actions.
Treat these patterns as leads and confirm the ordering in the trace. Save a
failing baseline before changing code, then repeat the same transition and
fixtures on the candidate build. Use the observed sequence to refine the
replay when it differs from the hardware trace.

See [display verification evidence](Engineering-Evidence.md#display-verification-environment)
for the single-target checkout session's preflight result.

## Resource and latency measurement

For a warmed stable two-pinned-window workload, run `./scripts/Measure-RailIdle.ps1`.
Check inventory, geometry, visibility, generations, pending work and UI/worker lifetimes
throughout; reject changed/unavailable workloads and overlapping cleanup. Include
both processes and distinguish private working set, total working set, private bytes,
duration, counter resolution and host load. Performance targets are owned by
[Status](Status-and-Roadmap.md#performance-targets).

`--status` reports bounded `dispatch_latency` statistics in microseconds: count, max,
over-50-ms count and the latest 256 samples. Cross-process QPC measures integration
worker receipt of a desktop event through snapshot/IPC/UI/action queues to accepted
automatic minimization. It excludes winvd's preceding notification-queue wait and
redraw, and does not measure automatic-restore completion. Script duration is not this
latency; reported zero CPU is not proof of no work. Use representative distributions
and independently verified outcomes before claiming the target is met.
