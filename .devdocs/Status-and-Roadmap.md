# Status and roadmap

The rail is scoped to Windows 11 x64 and a small inventory of shared windows on
the primary display. [Architecture](Architecture.md) explains the current contract.
Use [Testing](Testing.md) to check a build against that contract.

## Known defects and unmet behavior

**Exact destination restoration.** The rail preserves a matching live Snap
arrangement. It declines incompatible saved Snap placement, including after a
display topology change. A native Snap Group cannot be reconstructed from saved
rectangles. The open design question is how to handle deliberate transitions between
ordinary and snapped layouts and explain a safe fallback when exact geometry is
unavailable. Verify matching, incompatible and unsaved A/B/A destinations with an
independent foreground anchor and distinct per-desktop minimized preferences.
The [native transition experiment](Engineering-Evidence.md#snap-transition-experiments)
provides a candidate sequence, not a completed product implementation.

**Candidate discovery.** Calculator can expose frame/content candidates that appear
duplicated. The cause of the associated window-control timeout and its relationship
to edge Snap behavior are unresolved. Attribute both events to live identities in a
disposable real-app workflow using the bounded metadata and
[pin-query rules](Troubleshooting.md#transient-pin-query-failures).

**Shell and presentation limits.** Cancelled touchpad swipes without a desktop change
have no supported reveal trigger. The desktop picker uses native system colors.
Application-theme matching for its client area is open. A restarted application
receives new window identities. Icon overflow and window history management would
require a design for larger inventories.

**Desktop deletion verification.** Top-dot deletion has automated destination and
stale-confirmation coverage, but live shared-popup appearance, cancellation, deletion/switch,
window migration and preserved name-right-click behavior still need the
[desktop interaction checks](Testing.md#desktop-name-picker-and-rename). The local
verification launch exited with `AppBar registration failed` and exposed no
computer-use window; automated checks do not establish those UI outcomes.

## Performance targets

A [historical populated VM sample](Engineering-Evidence.md#performance-baseline)
exceeded the 50 ms acceptance target. It is a comparison baseline, not a current
measurement or a representative distribution.

| Provisional target | Evidence needed |
| --- | --- |
| Combined private working set below 20 MB and effectively zero idle CPU | Representative idle distributions for the UI and shell worker across populated inventories and physical machines. |
| Automatic minimize accepted within 50 ms of worker desktop-event receipt | Representative distributions, including tail latency, using the [defined acceptance boundary](Testing.md#resource-and-latency-measurement). Observe completion independently. |
| Cached pin discovery within two seconds in an idle session | Real Task View pin and unpin timing on broader workloads. |

## Planned work

| Area | Acceptance criteria |
| --- | --- |
| Native Snap and minimized intent | Cover two-member saved/unsaved and visible/minimized combinations, held drag and pending-click races, shell group actions, pause/retry while pending, close/unpin/replacement and notice recovery. Use the [Native Snap procedure](Testing.md#native-snap-procedure) and [minimized-intent procedure](Testing.md#minimized-intent-procedure). Include actual taskbar restores and native minimize/switch races. |
| Shell and session recovery | Recover after Explorer restart, sleep/resume and lock/unlock without layout corruption or unsolicited actions. Exercise additional eligible Windows builds with actual Task View pin cycles, privilege combinations and concurrent sessions. |
| Display and input | Exercise mixed DPI, primary changes, unplug/replug, physical hardware, fullscreen during reveal, contrast themes, screen readers and focus across relayout. Run the [physical KVM comparison](Testing.md#hardware-comparison) to confirm the native event sequence and window placement against the passing replay. Verify live label fallback and overflow, picker toggle and keyboard navigation, rename/read-back, tint, icons, and Settings notices in dark mode. |
| Support report | Exercise the [real save workflow](Testing.md#diagnostic-report-procedure), including privacy, fresh matching-window observations and event processing while the picker is open. |
| Observation admission | Assess whether desktop and per-window freshness can use separate watermarks. Verify out-of-order snapshots, multiple windows, coalesced transitions and recovery before changing attribution. See the [current ordering rules](Architecture.md#layout-identity-storage-and-action-ordering). |

## Speculative ideas

Options for a later release include per-window policies, overflow and window previews,
direct pinning and window actions, keyboard shortcuts, and additional rail positions or
displays. Signing, an installer and ARM64 require separate distribution decisions.
Decide how users would manage their history before raising the
[storage limits](Architecture.md#layout-identity-storage-and-action-ordering).
