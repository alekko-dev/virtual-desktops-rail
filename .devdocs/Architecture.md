# Architecture

Virtual Desktop Rail gives each Windows virtual desktop its own working layout for a
small set of shared windows. Windows owns the desktops, pins, native Snap groups and
foreground. The rail reserves a narrow strip on the primary display and remembers how
a live shared window was used on each desktop. The [User Guide](../docs/USER_GUIDE.md)
describes the controls and [Status and roadmap](Status-and-Roadmap.md) covers open work.

## Product contract and boundaries

A window qualifies if Windows reports an individual or application-level pin across
all desktops. Minimized windows remain eligible. An owned dialog follows its owner
as one interaction group. Shell surfaces, helper windows and inaccessible candidates
are outside the inventory.

By default a desktop switch minimizes visible shared windows and preserves saved
layouts. With auto-restore enabled, the controller restores a saved destination
layout in the background, leaves a user-minimized destination minimized, and
minimizes windows without a destination layout. A rail click restores a minimized
window, raises a visible background window or minimizes the foreground group.
Pause suspends automatic actions while discovery and manual controls continue.
Startup, recovery, resume and preference changes establish a fresh baseline before
the next automatic action. A baseline alone never moves a window.

## Ownership and responsiveness

```mermaid
flowchart LR
    S[Shell worker process] -->|desktop events and snapshots| M[Controller on the UI thread]
    I[Rail input and WinEvents] --> M
    M -->|window action| A[Action executor]
    A -->|acceptance and verified observations| M
    M -->|layout and settings updates| P[Storage worker]
```

The shell worker reads virtual-desktop identity and pin state. The UI thread
translates input, admits observations through the pure controller, and paints the
result. The controller chooses intent. The executor revalidates it, applies native
effects and checks the resulting window state. Storage and icon extraction also
run off the UI thread. Bounded queues and coalesced geometry events keep the
message loop responsive.

The public `IVirtualDesktopManager` lacks the switching, pinning and notification
surface the rail needs, so `winvd` stays behind the shell adapter. The adapter runs
in a subprocess because a deadline cannot cancel a stuck COM call. Replacing
blocked threads would let work accumulate. Watchdogs, bounded IPC, reconnect backoff
and a kill-on-parent-close job object bound failures. The worker validates its
same-image, same-session parent. Notification registration also requires observed
event delivery because the library starts it asynchronously.

## Desktop integration and eligibility

The product and probe share the adapter's minimum for Windows 11 x64. The reported
NT version is 10.0, and eligibility starts at build 26100 revision 2605. Higher
builds are eligible. Runtime initialization and queries establish availability.
This lets new Windows revisions attempt integration and recover safely if the
private shell APIs fail. The legacy `experimental_integration` field and CLI option
remain accepted for compatibility and have no effect on eligibility.

At startup or reconnect the adapter inventories candidates. Shell/window events
and one-second cached polls reconcile live state, with a 30-second safety rescan.
Pin queries combine with OR. The adapter omits a candidate as unsupported when
both queries return `WindowNotFound`. The narrow missing-app-ID exception and
classification checks are in [Troubleshooting](Troubleshooting.md#transient-pin-query-failures).

Windows desktop GUIDs key layout memory. Ordinals serve navigation and display
because desktops can be reordered. `EVENT_SYSTEM_DESKTOPSWITCH` describes Win32
desktops and cannot identify a virtual desktop. Untrusted desktop or pin state
disables dependent controls and layout attribution. Settings, pause, retry and
exit remain available. `TaskbarCreated` re-registers the AppBar and reconnects the
adapter. Recovery waits for a fresh baseline.

## Layout identity, storage and action ordering

A live window's identity combines a non-pointer window property token, process
creation time, executable identity and session. Revalidate before acting. HWNDs
can be reused, and executable names, titles or positions cannot distinguish two
live copies of the same app. The token retains identity across rail restarts and serves only as one identity check.
An application restart starts with a fresh window record.

The controller remembers normal restore geometry, optional visible bounds, native
arrangement, normal/maximized state and display context for each desktop, plus a
last-usable layout for fallback. Convert workspace placement coordinates to screen
coordinates before comparing visible frames. Clamp ordinary fallback geometry to
available work areas. Independent minimized intent answers whether a window should
be visible here, even when there is no saved geometry.

Verified manual actions and attributable external changes update memory. An
external restore needs two matching reachable observations at least 100 ms apart.
Drags retain a candidate but restart its stability interval. A current verified
minimize can seed a restore candidate from the first fresh snapshot if the window
is already visible. Late work and recovery baselines cannot supply that provenance.
Newer state evidence wins over queued snapshots. Duplicate timestamps neither
advance stability nor overwrite cached visibility. Pending actions, recovery and
desktop transitions can still invalidate the attribution context.

Native minimize events supplement snapshots. The shell worker validates identity
and samples against matching current-desktop queries before processing a queued rail
switch. The controller checks generation, desktop transition, sequence and time.
Ambiguous attribution leaves intent unchanged. Automatic actions preserve saved
geometry and minimized intent, and pause still allows manual changes to be learned.

### Same-desktop display recovery

The shell worker joins active Windows display target paths to the GDI monitor
names, bounds, work areas and effective DPI used by placement observations. It
skips samples that span a change in that evidence. The target path identifies a
return even if Windows assigns a different GDI name. Ambiguous or unavailable
target evidence disables recovery. A work-area-only change, including the Rail
AppBar reservation, leaves the target active and follows ordinary layout learning.

On the same virtual desktop, an active target's disappearance can start recovery
for an ordinary visible window. The controller retains its original frame and
normal placement while it confirms the fitted geometry on the remaining display.
When the same target, bounds, work area and DPI return, two matching fresh samples
at least 100 ms apart confirm the window is still fitted. That confirmation must
arrive within three seconds of the target's return. A window Windows already put
back needs no placement. Manual drags, clicks, minimized or arranged windows,
desktop transitions and fresh baselines invalidate this temporary evidence. Pause
stops recovery, and the virtual-desktop auto-restore setting is independent of it.

The executor rechecks the target and the live window before posting one
`SetWindowPos` move using the saved screen frame with no activation or Z-order
change. It verifies both the resulting screen frame and the workspace normal
rectangle before releasing the action slot. The action leaves per-desktop memory
and minimized intent intact. A result that cannot be verified follows the usual
quarantine rules. [Display paths](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-querydisplayconfig) ·
[SetWindowPos](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowpos)

### Storage and action sequencing

A desktop transition or newer click can supersede queued intent. Native work already
accepted still occupies the identity's one outstanding slot. The controller tracks
it as queued, accepted or quarantined. The executor reports acceptance separately
from outcome and verifies the observed result within two seconds. A timeout or
partial dispatch holds the slot until verification or identity loss. Temporary
inventory omission leaves the slot held. Late observations can release it without
committing geometry or taking focus, then the controller reconciles toward the
latest still-valid intent. This avoids a retry backlog and repeated moves during a
drag.

The original intent authorizes memory and focus changes. The verified execution
target determines what was actually placed or raised. Revalidate identity, desktop,
pause and drag state before dispatch. Generation and sequence reject stale results,
including a switch away and back that coalesces into the same desktop GUID.
The global snapshot watermark protects desktop attribution. Per-window evidence also
guards geometry and state. Accepted native minimize evidence advances both boundaries,
so an older queued snapshot can be discarded even if it contains other windows.

Explicit restoration requests focus only while the original user intent is valid.
Capture the foreground before passive rail activation and let actual minimized
state take precedence over stale foreground. Show and focus an active owned modal
with its owner. Focus remains subject to Windows foreground rules.

Automatic ordinary restoration sets placement while minimized, retains
`WPF_RESTORETOMAXIMIZED` and reveals with `SW_SHOWNOACTIVATE`. This can still raise
the window visually, so the executor also restores background Z-order. It places
each group behind the lowest eligible saved peer or an independent foreground
anchor, and verifies the current restore cohort together. An actively restoring
window cannot serve as the fallback anchor. Learning pauses while any managed
operation remains outstanding and resumes with snapshots strictly newer than the
last completion. Post-switch minimize samples cannot replace outgoing order.

Schema-1 JSON under LocalAppData stores preferences and layout memory, bounded to
4 MiB, 512 identities and 64 remembered desktop IDs per identity across layouts and
minimized intent. Missing minimized sets default empty. Auto-restore defaults off
and snapped-window minimization defaults on when those preferences are absent.
Deleted desktops are pruned.
Writes are ordered and debounced, with atomic replacement, previous-state recovery
and coordinated session merges. A per-user/session mutex keeps one controller and
AppBar per session. Startup is an opt-in shortcut.

### Native Snap preservation

Windows exposes arranged-state evidence, visible bounds and normal restore bounds.
It does not expose native group membership to the rail. Reapplying saved rectangles
with ordinary placement can diverge from the live arrangement or break it, so Snap
restoration relies on preserving a matching live arrangement. Legacy layouts
without visible Snap evidence cannot establish a match.

Before minimizing, the executor checks live native state. Snapped windows use
`SW_MINIMIZE` and ordinary windows use `SW_SHOWMINNOACTIVE`, both without writing
placement. A minimized matching arrangement with compatible display context and
restore bounds receives `SW_SHOWNOACTIVATE`. `SW_SHOWNA` can leave it minimized and
`SW_RESTORE` would activate before the focus guard. A visible match needs no
show or placement call. Verify visible and normal bounds, minimized/maximized
state and native arrangement together. A restore-to-maximized flag disqualifies a
minimized Snap match. Use the original restore bounds for placement-free matching
even when they extend outside the work area.

The live record retains the last confirmed Snap evidence across minimized or unknown
samples, independently of the saved destination layout. A visible unsnap, display
context change or identity change invalidates that evidence. A native sample taken
just before dispatch may be newer than the controller snapshot. Admit it using the
native sample's time, even if minimization is superseded, without giving it authority
over saved geometry, intent, focus or notice recovery. A delayed sample must pass the
last definitive evidence boundary. A still-current request can establish causal
ordering at the same clock tick only while its definitive-evidence revision is
unchanged. Newer definitive state, drag captures, identity or display-context
boundaries fence off old evidence.

By default **Minimize snapped windows on other desktops** minimizes an incompatible
live arrangement during automatic restoration. A saved Snap target without live or
retained Snap evidence cannot trigger that fallback. Turning the option off leaves
the incompatible restore declined with a notice. With the option enabled, an
explicit rail reveal can temporarily show the retained arrangement without changing
destination geometry. Preference changes invalidate queued automatic work and leave
already dispatched effects to settle. Incompatible placement is declined before
show or placement dispatch when no preservation path applies.

The Snap notice belongs to the rejected live identity and target. Clear it after a
current verified restore or raise for that identity, or when a fresh compatible
observation confirms the saved target. Observation requires a stable desktop, no
pending action or drag, a visible window and evidence newer than the rejection and
all accepted state, capture and action evidence. A Snap target requires matching
arranged state, bounds, maximized state and original display context. An ordinary
target requires confirmed unsnapped state and matching display-adjusted bounds
and maximized state. Authoritative identity removal or replacement also resolves its notice. A temporary
inventory gap while work is pending leaves it in place. The action-timeout notice
follows the separate quarantine lifecycle.

## Rail presentation

The native AppBar negotiates reserved work area with Explorer. It uses passive
tool-window style to avoid taking focus and yields topmost position while a
fullscreen app occupies the primary display. Manual moves and fullscreen windows
can still overlap the reserved strip.

Native controls, invalidation-driven GDI painting and cached icons keep idle work
small without a browser runtime or permanent frame timer. Icons are selected by
identity and DPI and resampled off the UI thread with WIC when matching art is
unavailable. Persistent button HWNDs retain native input and accessibility semantics.
DirectWrite font fallback renders the optional vertical desktop label with a
supersampled coverage mask. Its measured bounds determine whether it fits at all.

The desktop picker and rename editor use desktop GUIDs for guarded asynchronous
shell actions. Their popups clamp to the monitor work area and leave the AppBar
bounds alone. Rename reads the Windows name back before reporting success.
Top-dot context actions use the same titleless modeless popup implementation as
rename, anchored beside the clicked dot, with shared fonts, colors, buttons and
work-area clamping. Removal shows only `Remove "<Desktop Name>"?` above the
Remove and Cancel buttons, without a heading or explanatory text. Its 196-DIP width
fits the two 80-DIP buttons, 8-DIP gap and 14-DIP side margins; longer names wrap.
Both popups place their action button on the left and Cancel on the right, with
matching Tab order. Cancel is initially focused for removal; Escape, outside click and
deactivation dismiss without deleting. The worker
validates the confirmed desktop order, current GUID and transition serial, removes
the target with its predecessor as fallback (successor for the first desktop),
and switches there only when the target was active. Inactive deletion issues no
switch request. It verifies target absence and the expected current identity
(fallback for active deletion, unchanged current desktop otherwise);
the only remaining desktop is protected. Confirmation stores the original request
until Remove is selected, then submits it once through the existing popup message path.

Picker reordering captures input only from the right-hand grip and never emits a
switch command. The worker validates the complete ordered GUID inventory, current
GUID and transition serial before moving; readback must confirm the new order and
unchanged active GUID. The narrow private MoveDesktop ABI extension uses the exact
manager IID and layout from pinned winvd 0.0.49, inside the existing watched worker.
It does not switch away and back to simulate a reorder. The picker remains open
after a drop, refreshes order and selection by GUID from shell snapshots, and blocks
further row activation while the drop awaits readback and an updated inventory.
An unrelated
membership/name change or a changed drag baseline dismisses the picker.
The listbox handles native cursor queries over the full grip column so crossing a
row boundary keeps the open hand. During capture, a buffered preview draws the
whole grabbed row at its original pointer offset and shifts neighbors as its
center crosses slot boundaries. On release the row rests in its preview slot
until the shell inventory refreshes or the reorder fails.
Owned open/closed-hand cursors take canvas dimensions, visible height and colors
from the same stock IDC_HAND resource as vertical-name hover, without an extra
monitor-DPI multiplier. Rounded contours use 4× supersampling and premultiplied
alpha while retaining the grab shape and fixed palm hotspot. Windows has no stock
grab pair. Cursor and temporary bitmap handles are released with their owners.
Request tokens keep old results from closing a newer editor. Windows remains the
source of desktop names. Settings reuses native controls across color and DPI
changes, with custom dark client painting and native contrast-theme rendering.
The theme switch writes and reads back the selected per-user registry values off
the UI thread, then broadcasts the change with a timeout. Readback verifies the
preference even if an application overrides it.

Task View can include the rail in desktop thumbnails. Scoped DWM Peek exclusion
keeps it out while the shell surface is active and preserves screenshot and
screen-sharing behavior. Display capture exclusion would change that behavior.
The compositor can omit the rail's pixels while the window remains uncloaked.
When the foreground shell switcher exits, a short reduced-motion-aware slide-in
reveals the rail, using a temporary clipping region and a transient timer. The
AppBar bounds and reservation remain fixed. The shell event can precede animation
completion and Task View can close on the same desktop, so a desktop-change event
alone cannot drive the reveal. There is no background host polling. Presentation
never influences window layout, action ordering or focus.

## Stack and source map

The rail is a portable Rust/MSVC executable using native Win32 and statically linked
CRT. A per-user process and Startup shortcut suffice because the utility acts in the
interactive user's session. This keeps a service, driver and managed runtime out of
the deployment.

| Start here | Responsibility |
| --- | --- |
| [rail-core](../crates/rail-core/src/lib.rs) | Pure policy, layout identity, observation admission, operation lifecycle and persisted state. |
| [main.rs](../apps/rail/src/main.rs) and [ui.rs](../apps/rail/src/ui.rs) | Entry points, native input and painting, and controller orchestration. |
| [bridge.rs](../apps/rail/src/bridge.rs) and [platform.rs](../apps/rail/src/platform.rs) | Shell subprocess, recovery, OS policy, live identity and geometry. |
| [actions.rs](../apps/rail/src/actions.rs) | Native dispatch, verified completion, quarantine, foreground and Z-order. Its native interface supports deterministic executor tests. |
| [appbar.rs](../apps/rail/src/appbar.rs) and [icons.rs](../apps/rail/src/icons.rs) | Shell work-area negotiation and off-thread icon selection/cache. |
| [store.rs](../apps/rail/src/store.rs) | Persistence, bounded diagnostics and Startup shortcut. |

Settings prepares a redacted local support ZIP through the storage worker while
the save dialog can still process UI messages. Fresh observations are restricted
to matching live identities. The report substitutes temporary labels for internal
identifiers and excludes window titles, document content, raw handles, PIDs,
desktop names and IDs, full executable paths and screenshots. The live `--status`
diagnostic may contain identifiers and stays outside the archive. Build identity is
shared by Settings, local version queries and running-instance status. See
[Development](Development.md#build-provenance) for packaging and provenance.

## API references

These references describe the Windows and Rust interfaces used by the rail.

- [VirtualDesktopAccessor / winvd](https://github.com/Ciantic/VirtualDesktopAccessor)
- [Rust for Windows](https://microsoft.github.io/windows-docs-rs/doc/windows/index.html)
- [IVirtualDesktopManager](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nn-shobjidl_core-ivirtualdesktopmanager)
- [Application desktop toolbars](https://learn.microsoft.com/en-us/windows/win32/shell/application-desktop-toolbars)
- [SetForegroundWindow](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setforegroundwindow)
- [SetWinEventHook](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwineventhook) and [callback reentrancy](https://learn.microsoft.com/en-us/windows/win32/winauto/guarding-against-reentrancy-in-hook-functions)
- [WINDOWPLACEMENT coordinate rules](https://learn.microsoft.com/en-us/windows/win32/api/winuser/ns-winuser-windowplacement)
- [High DPI desktop development](https://learn.microsoft.com/en-us/windows/win32/hidpi/high-dpi-desktop-application-development-on-windows)
- [IsWindowArranged](https://learn.microsoft.com/en-us/windows/win32/winmsg/winuser/nf-winuser-iswindowarranged) and [ShowWindow](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-showwindow)
- [Window-property cleanup](https://devblogs.microsoft.com/oldnewthing/20231030-00/?p=108939)
