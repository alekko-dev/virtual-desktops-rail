# Engineering evidence

Consult the relevant subject before changing native window behavior, presentation,
performance expectations or verification claims. These records preserve experimental
findings and limitations that source code cannot establish. They describe historical
builds, not certification of the current executable. Current contracts belong in
[Architecture](Architecture.md), procedures in [Testing](Testing.md), and outstanding
work in [Status and roadmap](Status-and-Roadmap.md).

Maintain entries by subject. Record the finding, its development consequence,
environment/build and method, limitations, source, and whether it remains relevant
or has been superseded. Keep routine run results in PRs or CI. Retain binary identity
only where it distinguishes evidence; omit cleanup narratives and transient IDs.

The recovered records below come from the documentation at commit
`09fbaa5d8fb1d1e261d55ee3ceea7cf86061a55a`. The linked historical documents retain full
provenance where this summary abbreviates it. Missing original context stays unknown.

## Snap transition experiments

**Relevant to unfinished ordinary/Snap transition design.** On 2026-11-02, a native
harness on Windows 26300.9711, 1708 × 960 at 120 DPI, Per-Monitor V2, demonstrated:

- Placement could update normal restore bounds without changing visible snapped
  bounds. Conversely, automatic placement could produce normal-sized visible bounds
  while `IsWindowArranged` remained true. Neither signal alone established success.
- `SW_SHOWNA` left a minimized fixture minimized. `SW_SHOWNOACTIVATE` revealed a
  minimized arrangement without focus, but could exit arranged state when applied
  to an already-visible snapped window. Starting state changes the command's effect.
- A candidate normal-layout transition succeeded by revealing the minimized window,
  observing it, applying the nonactivating show command to the visible arranged
  window, observing arranged=false, then applying ordinary placement. Requested
  geometry included the 31-pixel work-area offset.

The reviewed source was `b0f497592b2d4ccdeec65eaee16d3f01ac398433`; the native fixture
hash prefix was `1BE87A9ED54A`. The transition is experimental evidence, not an
implemented automatic-product path or proof of native Group reconstruction.
Any future implementation needs observed intermediate states and native Group tests.
Sources: [native results][historical-testing] and [transition investigation][historical-troubleshooting].

## Snap product verification boundaries

**Relevant when extending preservation or assessing regression coverage.** Native
preservation, product automatic restoration, and shell Group membership were tested
separately on Windows 26300.9711; successes are not interchangeable.

- On 2026-11-02, native two-member and a user-prepared three-member Group retained
  explicit Task View Group membership through all/mixed-pin cases. Real rail manual
  restores preserved membership and drag-away restored the original 640 × 360 size.
  Product `1C60C2D7925A` nevertheless failed actual automatic A/B/A trips: normal-sized
  visible restoration was reported successful while arranged remained true.
- On 2026-11-03, preservation build `67AC94D9666B` and refinement `BD68EC29E299`
  retained snapped bounds and restore sizes on saved-A/unsaved-B/A and both-saved
  product trips at 1708 × 960 / 120 DPI. Task View confirmed two-member Group
  survival; an independent observer retained foreground on the final diagnostic
  repeat. This did not certify broader topology or every later change.
- The 2026-11-07 default-on minimize-elsewhere policy checks used an individually
  pinned native window and controlled saved targets at 2560 × 1440 / 120 DPI.
  Product CLI switching and real rail/Settings input covered minimize, temporary
  reveal, opt-out and persistence. They did not establish multi-member Group
  preservation or independent automatic foreground anchoring for that option.
- Earlier follow-up desktop checks used a main-derived executable missing the two
  Snap commits. They did not validate the integration based on `ec21a14` (release
  hash prefix `93EE34D87178`). The correction on `0139d77` plus changes restored
  `SW_SHOWNOACTIVATE` and removed a separate fake that incorrectly treated
  `SW_SHOWNA` as restoration. Deterministic checks passed, but native fixture launch
  failed with `GetCursorPos` access denied; live input, foreground and Group checks
  were unavailable. A later integrated build from `1498b54` plus changes likewise
  lacked desktop verification. Do not transfer earlier passes to those binaries.

The code and current tests describe dispatch behavior; they cannot establish these
historical live-test outcomes. Source: [completed validation and integration smoke checks][historical-testing].

## Minimized intent and external restoration

**Relevant to attributing user intent and interpreting regression evidence.** A
2026-11-03 Outlook support archive from Windows 26300.9711 and clean source
`0b593b1131a8fa297b06cfc150271c4495bf1a18` showed verified away-desktop minimization,
then saved-destination restore accepted 129 ms after return and verified visible
10 ms later. The old controller lacked independent minimized intent. The archive
did not establish when the user minimized on the destination or whether focus
changed; it was not a live Outlook/Snap reproduction.

Subsequent owned app-pinned fixtures on that OS at 2048 × 1152 / 144 DPI verified
title-bar minimize before geometry existed, desktop-specific intent, restart
persistence, external activation followed by real drag, and rail minimize followed
by external activation. Exact restore-before-first-snapshot and equal-tick races
were established deterministically, not by separate real-input calls. External
activation was not a literal taskbar restore. The relevant historical builds and
remaining native race limits are recorded in [the original results][historical-testing].

## Pinned and unpinned windows shrink after a KVM switch

On Windows 11 build 26300.9974, switching a shared monitor away and back
briefly reduced the primary display to 1024 × 768 at 96 DPI. Large windows
shrank to fit. The defect occurred after Windows restored their original
rectangles: the windows jumped back to their smaller fallback rectangles.
The operator also observed persistent resizing in unpinned apps with Rail
running and normal recovery with Rail exited.

The comparisons below used the same physical KVM. Each run included the
temporary 1024 × 768 mode. The regular AppBar behavior was observed on a build
based on `4b99e07`; the diagnostic variants were based on `1804dd6`.

| Rail behavior during the round trip | Result |
| --- | --- |
| Regular AppBar negotiation on display, DPI and position notifications | Rail sent 25 pairs of position queries and reservation requests. On reconnect four visible managed windows regained their original rectangles, then jumped back to their fallback rectangles as the Rail and taskbar insets reappeared. Rail's only two application placement calls came later and requested the larger originals. |
| Unregistered overlay | All four visible tracked windows, including an unpinned window, returned to their original rectangles. |
| Registered AppBar, no reservation | Three managed windows and one unpinned window shrank temporarily. All four ended at their exact original rectangles without a Rail placement request. |
| Normal reservation at startup, no later negotiation | The initial work area excluded the 38-pixel Rail strip. Two visible managed windows and one unpinned window shrank and recovered. After both monitors returned, the primary work area briefly covered the whole display. Explorer restored the strip on its own and all three windows kept their original rectangles. |

The probable trigger was **Rail renegotiating its reserved strip while Windows
was rebuilding the desktop work area**. Both registration and an initial
reservation were present in the successful startup-only run. Which process
applied the second resize remains unknown. The comparisons also leave open
whether the consequential reservation request occurred during fallback or on
reconnect. Restoring saved pinned layouts could repair some windows afterward
and offered no protection to unpinned windows.

The [reservation policy](Architecture.md#rail-presentation) follows from the
startup-only result.

## DWM presentation experiments

**Relevant to alternatives to scoped Peek exclusion.** The local investigation
recorded that `DWMWA_EXCLUDED_FROM_PEEK` could remove rail pixels during the shell
transition while cloak/topmost state and the AppBar reservation remained unchanged.
`DWMWA_DISALLOW_PEEK` did not remove the rail from desktop thumbnails. Combining
Peek exclusion with that flag or `DWMWA_TRANSITIONS_FORCEDISABLED` did not cure
the omission. Display capture exclusion removed thumbnails locally but also changed
screenshot and screen-sharing behavior. These are scoped experimental outcomes,
not guarantees of the documented Peek API; the rejected-flag account did not
identify an individual binary or exact OS revision.

Related 2026-11-03 presentation checks used Windows 26300.9711, 1708 × 960 / 120 DPI.
Animated shell switches exposed behavior that immediate `winvd` switches did not.
Finite sampling observed a partial 7-pixel rail at shell disappearance and full
width about 154 ms later. It did not prove every-frame smoothness. Later removal
of background discovery checked return-to-full-width and input but did not
re-establish intermediate-frame timing. No physical cancelled-touchpad pass was
recorded. The current scoped exclusion design must be tested independently of
those earlier presentation builds.
Sources: [rejected alternatives][historical-troubleshooting] and [presentation results][historical-testing].

## Performance baseline

**Historical comparison only; representative coverage remains open.** The
2026-11-02 Windows 26300.9711 warmed, stable two-pinned-window VM sample measured
both UI and shell worker:

| Measurement | Observed result |
| --- | --- |
| Combined private working set | 4,730,880 bytes |
| CPU over 30.103 seconds | 62.5 ms |
| First desktop-event-to-minimize acceptance | 72.635 ms, exceeding the 50 ms target |
| Four API-triggered pin discovery samples | 786 / 630 / 483 / 316 ms |

Six stability checks covered the workload. Diagnostic polling and counter resolution
limit interpretation. The artifact's binary hash predates the subsequent icon edit;
the summarized record does not supply that hash. The clean populated sample
superseded interrupted or cleanup-overlapped samples. These results do not measure
Task View click latency, completion latency, tail distributions or physical hardware.
An earlier empty-inventory sample reporting zero CPU was not proof of zero work.
Use the [current measurement procedure](Testing.md#resource-and-latency-measurement)
before comparing results. Source: [performance evidence][historical-testing].

## Rendering and interaction evidence limits

**GDI synchronization test limitation.** The desktop-name raster test compared
nonempty identical masks with thread-local GDI batch limits 1 and 4096 across
96/120/144/192 DPI. It passed both before and after the explicit pre-read
`GdiFlush` fix on the recorded host, so it did not reproduce the scheduling failure.
The fix enforces DIB synchronization; the test is not proof of reproduction.
Live UI checks were skipped by request. The note did not record the exact host
revision or binary for this comparison.

**Scoped UI confirmations.** User screenshots on 2026-11-13 established picker
opening, four rows fitting, and simultaneous active selection and inactive hover;
they also showed a light popup in app dark mode. They did not establish keyboard
navigation or live desktop switching. The second-click dismissal build could not
be exercised because it exited before exposing a window. Emoji rendering had
automated coverage on 2026-11-16 but no recorded live pass. User approval of the
theme-switch glyph and confirmation of switching did not cover keyboard, contrast
or additional DPI configurations.

**Settings live baseline.** On 2026-11-28, build `EF24C50F4816` from `5bb68ca` plus
changes was checked on Windows 26300.9711, one 1644 × 963 display at 100% and a
1644 × 915 work area. Screenshots and pointer/keyboard input covered live light/dark
change, checkboxes, Tab, Space, Done and a same-display drag retaining focus/layout.
Mixed-display moves, contrast themes and populated dark notices remained unverified.

**Desktop reorder interaction.** Build `336971FD719F` from `afbf855` plus the reorder
changes was observed on Windows 26300.9974 at 144 DPI on a 2422 × 1389 desktop. Actual picker pointer
drags moved both an inactive desktop and the active desktop down, then moved them
back up. Shell-worker readback after each drop confirmed the expected ordered GUIDs,
the same active GUID and no error notice. A grip click without motion and a drop
outside the list preserved order and selection; keyboard Escape dismissed the menu.
Screenshots confirmed the grips and current-row marker after reordering. The
atomic drag tool did not capture the insertion line mid-drag or Escape during a
held drag. Long-list scrolling, capture loss, concurrent shell changes and other
DPI/contrast configurations remain unverified. These checks cover this build only.

The open/closed-hand follow-up (build `77D311F51A35`) on the same host used real grip clicks, pointer
movement and down/up drags. Screenshots confirmed the open hand and inset highlight
on active and inactive rows, and arrow/highlight reset over row text. Desktop order
and unchanged current identity were read back after each drag. The atomic drag
tool did not capture the closed hand during capture, so its live appearance remains
unverified; other DPI and contrast modes were not exercised.

User feedback rejected that monochrome hand as too large and jagged. It is
superseded by a 28% smaller rounded contour with supersampled alpha edges.
The current cursor derives size and palette from the stock name-hover pointer.
The current drag preview moves the full row and shifts neighboring rows. The
earlier screenshots predate that preview, the native cursor-query handler and
the keep-open behavior. These changes await user visual verification.

These boundaries help select fresh UI checks; they do not certify later builds.
Source: [rendering notes and completed validation][historical-testing].

[historical-testing]: https://github.com/alekko-dev/virtual-desktops-rail/blob/09fbaa5d8fb1d1e261d55ee3ceea7cf86061a55a/.devdocs/Testing.md
[historical-troubleshooting]: https://github.com/alekko-dev/virtual-desktops-rail/blob/09fbaa5d8fb1d1e261d55ee3ceea7cf86061a55a/.devdocs/Troubleshooting.md
