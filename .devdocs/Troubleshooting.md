# Contributor troubleshooting

The [User Guide](../docs/USER_GUIDE.md#troubleshooting-and-limitations) covers user
recovery. For contributor diagnosis, use the running binary's identity, live
observations and the local support report. Review the report's
[privacy contract](Architecture.md#stack-and-source-map) before sharing it.

## Snapped restoration reports success at the wrong visible size

Normal restore bounds can match a request while the actual frame stays snapped
elsewhere. An ordinary placement can also change visible bounds while
`IsWindowArranged` still returns true. Compare visible bounds, normal restore
bounds, window state and native arrangement. Convert workspace placement
coordinates to screen coordinates before comparing frames. Check actual Task View
group membership and drag-away behavior with the
[Native Snap procedure](Testing.md#native-snap-procedure).

For transition design, a placement-free reveal of a minimized arrangement and
the same show command on a visible arranged window can have different effects.
Observe each step before attempting ordinary placement. An intermittent timeout
requires independent completion evidence and diagnosis.
The [native transition experiment](Engineering-Evidence.md#snap-transition-experiments)
records a successful observed reveal/unsnap/placement sequence for future design work.

## Action notices clip, persist or erase controls

Measure the read-only notice against the work area. In the expanded layout verify
scrolling and the position of Done and version text. In the compact layout check
child clipping and redraw, particularly checkbox labels after shrink. Confirm
that timeout text clears when the last quarantined operation settles and that
other warnings survive. Use actual keyboard focus and test across DPI changes.

## Integration unavailable after Windows updates

Compare the running executable and native build/revision with
[adapter eligibility](Architecture.md#desktop-integration-and-eligibility).
Registry ProductName may still say Windows 10. On an eligible build, inspect actual
initialization and runtime errors and confirm Retry takes a fresh baseline.

## Transient pin-query failures

Classify the two shell queries together. Two `WindowNotFound` results mean
no shell ApplicationView. If the window-pin query succeeds and the app-pin query
returns `0x80070490` (`ERROR_NOT_FOUND` from `GetAppIdForWindow`), the window
can have a valid ApplicationView without a shell AppUserModelID. Treat it as
observed, with no application pin. Other mixed failures remain failures.
Revalidate lifetime and correlate bounded class, handle, process and query
metadata without collecting window titles.

## Fullscreen exit leaves the rail below normal windows

Check actual topmost style, foreground/monitor bounds and the AppBar reservation.
Successful native dispatch alone cannot establish Z-order. Exclude desktop shell
classes from fullscreen inference. Z-order reconciliation uses
`SWP_NOOWNERZORDER | SWP_NOSENDCHANGING` with `NOMOVE | NOSIZE | NOACTIVATE`.
Notify the shell of actual geometry changes to avoid recursive AppBar negotiation.

## Rail disappears during animated desktop switches

A compositor omission can leave cloak, topmost and work-area metadata unchanged.
Inspect composed pixels and Task View thumbnails through the
[presentation procedure](Testing.md#presentation-procedure). Peek disallowance
and disabling window transitions do not provide equivalent thumbnail exclusion.
Display capture exclusion also changes screenshots and screen sharing.
See the [current reveal design](Architecture.md#rail-presentation).
Consult the [DWM experiments](Engineering-Evidence.md#dwm-presentation-experiments)
before retrying alternative flags; their observed failures and scope are recorded there.

## Real icon click restores without focus; second click fails to minimize

A passive rail click leaves the prior application foreground, while assistive
activation can make the rail itself foreground. Check the saved pre-click
foreground and action sequence. Mouse activation should preserve that hint, and
non-window actions should discard it. Actual minimized state wins over a stale
foreground report. Exercise two real icon clicks, keyboard activation and moving
focus elsewhere before a delayed restore settles.

## Auto-restored or snapped window appears above the focused foreground window without focus

A nonactivating reveal can still raise a window. Check the saved peers, their
visibility on the destination and the independent foreground fallback. Learning
order before the whole restore cohort settles can persist intermediate Z-order
as the next switch's reference. Confirm the strict freshness boundary and
cohort verification in [action sequencing](Architecture.md#storage-and-action-sequencing).

## Owner restores but its modal remains hidden

`GetLastActivePopup` can return the owner when its active dialog is hidden.
Remember and revalidate the owned dialog across minimization. Exercise the whole
owner/modal group through minimize, explicit restore and switching. The fixture's
standard-dialog lookup is specific to that fixture.

## Blurred icons and dark transparent edges

Verify that extraction selects DPI-appropriate art before filtering. WIC HICON
import exposes premultiplied bytes as BGRA. Converting those bytes to PBGRA again
darkens transparent edges. Label them PBGRA before resampling. For inconsistent
desktop-name mask pixels, flush batched GDI writes before reading the DIB.

## Slow light-switch repaints

Sample Windows theme once per relevant repaint, outside the glyph's pixel
callback. A registry read inside that callback grows with the rasterized area as
DPI increases. Verify destination glyph, hover and reveal with Windows selected
and app and system modes set differently.

## Light-switch description stays on the previous target

Include `light_switch_target` in the render signature so a Settings or CLI change
invalidates the existing glyph, tooltip and accessible caption. Change the target
on an otherwise idle rail to isolate the invalidation.

## Passive rail absent from desktop automation

Temporarily expose the rail using the [computer-use procedure](Testing.md#computer-use-procedure).
Refresh observed targets and restore visibility off. The exposed style can leave a
shell-cloaked view after switching. Restart only an identity-verified owned instance
if required. Capturing or activating a target can change foreground or dismiss
Task View, so start independent observations before dismissal. The Explorer entry
opens Task View. Check the actual surface before assuming it toggled closed or
inferring success from its process exit code. Stop input on a locked desktop.

## Build, dependency and file-replacement failures

- If Cargo is missing from PATH, reopen the terminal after installation. Scripts
  also look under the user's `.cargo/bin`.
- For offline metadata use the x64 filter in [Development](Development.md#build-and-run).
  Request cache access when blocked by the sandbox and preserve the lockfile.
- A running executable can block relinking. Exit the verified instance or use a
  separate `CARGO_TARGET_DIR`.
- If a test cannot atomically replace files under the default temp directory,
  point `TMP` and `TEMP` at an owned writable directory for that test process.
- Packaging needs the installed Rust documentation and licence files.

## A manually minimized window returns on a saved desktop

Inspect the desktop's saved minimized intent alongside its saved geometry and
the accepted and verified actions. Determine whether a manual minimize was
attributable to the desktop, or a later external restore cleared the preference.
Use the [minimized-intent procedure](Testing.md#minimized-intent-procedure) to
distinguish drag, first-fresh-snapshot and equal-timestamp cases.

## Misleading geometry and performance observations

Minimized parking coordinates are unreliable for layout learning. Compare
timestamps, display context and visible state before attributing intent. Sequential
snapshots are not atomic. Reject changed workloads and cleanup overlap using
[the measurement procedure](Testing.md#resource-and-latency-measurement).
