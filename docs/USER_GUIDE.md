# User Guide

Virtual Desktop Rail keeps windows that you share across Windows virtual desktops
within reach, while remembering a separate layout for each desktop. This guide
covers everyday use, settings, and troubleshooting. For installation, updates, and
uninstalling, see the [main README](../README.md#installation-and-updates).

## Getting started

The rail manages **windows pinned to all desktops**, not every open application.
To add a window:

1. Press **Win + Tab** to open Windows Task View.
2. Right-click the window and choose **Show this window on all desktops**. To share
   all windows from that application, choose **Show windows from this app on all desktops**.
3. Return to your desktop. The shared window appears as an icon on the rail.
4. Move, resize, or maximize the window to save its layout on this desktop.
5. Switch to another desktop. By default, the shared window minimizes. Click its
   rail icon to show it, then arrange it for this desktop.
6. Return to the first desktop and click the icon to restore its saved layout.

To have saved windows reappear automatically, enable **Restore saved layouts on
desktop switch** in Settings. [Snapped windows have additional limits](#windows-snap-behavior).

To stop managing a window, clear its all-desktops option in Task View. If you shared
the whole application, also check the app-level option.

## Using the rail

The rail sits on the left edge of your primary display and reserves a narrow strip
beside maximized apps. Its size scales with your Windows display settings.
Fullscreen apps can cover it.

| Control or state | What it does |
| --- | --- |
| Desktop dot | Click to switch desktops; hover to see its name. The current desktop has a larger filled dot; the others have colored outlines. |
| **+** below the desktop dots | Create a desktop and switch to it. |
| Minimized window icon | Show the window using this desktop's saved layout and bring it forward, subject to the Snap limits below. |
| Visible window icon | Bring the window forward. If it is already the active window, minimize it instead. |
| Bar beneath a window icon | Solid means visible; outlined means minimized. The app icon itself does not change. |
| Light switch above Pause | Switch Windows and/or applications between light and dark colors. Hover to see which mode will be selected. |
| **Pause / Resume** | Stop or resume automatic window actions. Manual rail controls still work while paused. |
| Sliders button | Open **Settings**. |
| **Exit**, below Settings | Close the rail and release its reserved screen space. |

### Managing desktops

When there is enough room, the current desktop's name appears vertically above the
bottom buttons. Click it to open a desktop menu, then click a row or use the arrow
keys and **Enter** to switch. The current desktop is marked. Click the name again,
press **Escape**, click outside, or activate another window to close the menu.
Long desktop lists scroll within the menu.

Right-click a top dot to remove its desktop. Click **Remove** in the popup beside
the dot to move its windows
to the desktop immediately to its left. Only removing the active desktop switches
there; removing an inactive desktop leaves you on the current desktop. For the first desktop,
the next desktop is used instead. The only remaining desktop cannot be removed.
**Cancel** is focused initially. **Escape**, clicking outside, or switching to another
window also cancels. If desktops change while confirmation
is open, the request is rejected; right-click and confirm again.

Drag the six-dot grip on the right of a row up or down to reorder desktops.
Release inside the list to apply the order. Release outside the list or
press **Escape** to cancel.

To rename a desktop:

1. Right-click the vertical name of the current desktop, or press **F2** when a
   desktop dot has keyboard focus. This does not switch desktops.
2. Type the new name in the editor.
3. Press **Enter** or click **Rename** to save. The name also changes in Windows Task View.

Press **Escape**, click **Cancel**, or click outside to discard an unsaved edit.
Use **Tab** to move between the field and buttons. If saving fails, the editor keeps
your text and shows an error so you can retry. Closing the editor after submitting
a rename does not undo it.

Names must fit on one line and within the field's length limit (up to 256 characters;
some emoji count toward more than one character). Leading and trailing spaces are
removed. Unicode and duplicate custom names are supported. To reset a name, clear
the field and save. The rail uses the desktop's position, such as **Desktop 2**, or
the next available higher number if that name is already taken.

## Layouts and automatic restoration

A saved layout remembers a window's position, size, and whether it is maximized on
one desktop. Arrange the window normally to update it; there is no Save button.
Restoring it yourself, through the rail or Windows, also saves the resulting layout
once the window has settled. Temporary Snap reveals are an exception, described below.

By default, switching desktops minimizes shared windows. Returning to a desktop
does **not** automatically show them again: click their rail icons when you need
them. If a window has no saved layout on that desktop, the rail uses its last usable
layout and adjusts ordinary window positions to fit an available display.

With **Restore saved layouts on desktop switch** enabled:

- Windows with saved layouts on the destination desktop restore in the background,
  without taking keyboard focus from the app you are using.
- Windows without a saved layout there stay minimized.
- Windows you deliberately left minimized there stay minimized.

Automatic restoration and minimization do not overwrite your saved layouts.

### Minimized preferences

Minimize a shared window using its normal controls or its rail icon to keep it
minimized on the current desktop. This preference applies only to that desktop,
including when automatic restoration is on. Restore the window yourself to allow
it to appear automatically there again.

The rail's automatic minimization when you switch desktops does not set this
preference. Minimized preferences survive rail restarts while the same application
windows remain open. Changes made while the rail is stopped or cannot connect to
Windows desktops may not be remembered for the correct desktop.

### Pause and window identity

Use **Pause** on the rail, or **Pause automatic window actions** in Settings, to stop
automatic minimization and restoration. Manual controls and layout saving continue.
An action already underway may still finish.

Starting the rail, resuming, reconnecting to Windows desktops, or changing either
restoration setting does not immediately rearrange your windows. The next desktop
switch applies the current settings.

Saved layouts survive rail restarts as long as the application windows stay open.
Closing a window and opening a new one, including restarting its application,
starts a new layout history. Arrange the new window again on each desktop.

## Settings

Open Settings with the sliders button near the bottom of the rail. Changes apply
without an Apply button and are remembered across restarts. **Done** closes Settings.

### Window behavior and startup

| Setting | Default | Purpose |
| --- | --- | --- |
| **Pause automatic window actions** | Off | Suspend automatic actions while keeping manual controls available. |
| **Restore saved layouts on desktop switch** | Off | Show saved layouts automatically when you return to a desktop. |
| **Minimize snapped windows on other desktops** | On | Keep incompatible snapped layouts out of the way during automatic restoration. See [Windows Snap behavior](#windows-snap-behavior). |
| **Start with Windows** | Off | Launch the rail when you sign in to Windows. |

If you move the rail's folder, turn **Start with Windows** off and back on so it
uses the new location.

### Appearance

- **Tint rail with active desktop color** adds a subtle background tint matching the
  current desktop dot. It is off by default. Windows high-contrast mode keeps system colors.
- **Show desktop name** controls the vertical current-desktop name. It is on by
  default, but the name is only shown when it fits in full.
- **Light switch toggles** chooses what the rail's light switch changes:
  **applications**, **Windows**, or **both** (the default). These are Windows color
  preferences; applications with their own theme settings may not follow them.

The rail and Settings follow the Windows application color mode. The desktop
switching menu uses Windows system colors and may look different in dark mode.

## Windows Snap behavior

Windows Snap arranges windows beside one another, such as in halves of the screen.
The rail can preserve a matching live Snap arrangement, but it cannot recreate a
lost Snap group or reliably switch between different saved Snap arrangements.

When a saved Snap layout still matches the window's current arrangement and display
setup, the rail can minimize and show it again while preserving its snapped position
and original drag-away size. Automatic restoration does not take focus.

If restoring a saved layout would replace or lose the current Snap arrangement,
the rail may refuse the restore and show a notice in Settings. This can happen when
the saved layout differs from the live arrangement, displays have changed, or a
minimized window is set to restore maximized. It also avoids replacing a preserved,
minimized Snap arrangement with an ordinary saved position.

### Minimize snapped windows on other desktops

This setting is on by default, including when upgrading a configuration that did
not have it. With automatic restoration enabled:

- A snapped window stays minimized on a desktop whose saved layout does not match
  its live arrangement, even if that desktop has an ordinary saved position.
- A matching saved Snap layout can still restore.
- Turning this setting off leaves the window as it is when an incompatible restore
  is refused; it may therefore remain visible. Desktops with no saved layout still
  minimize shared windows.

With the setting on, clicking a minimized snapped window's rail icon can show its
preserved Snap arrangement temporarily on another desktop. This does not replace
that desktop's saved layout or make the temporary arrangement restore automatically
on future visits.

A Snap notice clears after the affected window successfully restores or comes
forward, or when the rail confirms that its saved layout matches again. Simply
making the window visible may not clear the notice. Removing the window also clears
its notice.

For arrangements the rail cannot restore, pause automatic actions and arrange the
windows yourself. Exact restoration across different Snap layouts remains a
limitation; behavior can also vary by application.

## Troubleshooting and limitations

| Problem | What to check |
| --- | --- |
| No desktop dots or window controls | Open Settings and read the **Desktop integration** status. The app requires Windows 11 x64, version 24H2, build **26100.2605** or newer. For connection failures, try **Retry desktop integration**. An amber warning triangle replaces Pause/Resume while integration is unavailable; hover over it for details. |
| A window is missing | Check its all-desktops options in Task View, including the app-level option. Unsupported or inaccessible windows are omitted. The rail is intended for about two or three shared windows and has no scrolling or overflow controls for its icons. |
| A window button is disabled | The app may be unresponsive, or the rail may still be waiting to confirm a previous action. Check Settings for a notice. If an action times out, its button stays disabled until that action is resolved. |
| A window stays minimized when you return | Check whether automatic restoration is enabled, whether you saved a layout on this desktop, and whether you deliberately minimized it there. Click its icon to restore it; for snapped windows, check the Snap notice in Settings. |
| A layout is not reused after reopening an app | New windows start fresh layout histories. Arrange the new window to save layouts again. |
| The vertical desktop name is missing | Enable **Show desktop name** under Appearance. It stays hidden if there is not enough room to show the full name. |
| Startup uses an old folder | Turn **Start with Windows** off and back on from the new location. |

### Local storage and limits

Settings, saved layouts, a previous-state backup, and size-limited diagnostic logs
are stored under `%LOCALAPPDATA%\VirtualDesktopRail`. Paste that path into File
Explorer's address bar to open the folder.

Layout history holds up to 512 window records and 64 remembered desktops per window,
counting layouts and minimized preferences together. At the window limit, additional
windows are not added to the managed inventory. There is no history-management UI yet.

### Diagnostic reports

If you need help with an issue:

1. Open Settings and click **Save diagnostic report…**.
2. Choose where to save the ZIP file.
3. Review the archive before sharing it with your issue report.

The report contains app/build and Windows version details, settings, saved and
currently observed window positions and states, and recent events such as desktop
switches and window actions.

It excludes window titles, document contents, window handles, process IDs, full
executable paths, desktop names/IDs, and screenshots. It cannot include or verify
native Snap Group membership because Windows does not expose that information to
the rail. **Nothing is uploaded automatically.**

### Validation scope

This is a development preview. Meeting the minimum Windows build allows desktop
integration to try connecting; it does not guarantee compatibility with every later
Windows revision or application. Elevated applications and unusual shell or dialog
windows are outside the validated scope.

Physical hardware, mixed display scaling, monitor changes, Explorer restarts,
screen readers, high-contrast themes, and the full Obsidian workflow still need
broader validation. See [Status and roadmap](../.devdocs/Status-and-Roadmap.md) for
current limits. Third-party notices and license texts accompany portable packages.

## Version and build identity

For a support request, find the app version and source identity below the integration
status in Settings. A **dirty** marker means there were source changes when the app
was built; **unknown source** means Git information was unavailable. Neither changes
the release number. Windows file Properties also shows File version and Product version.

### Advanced: inspect an executable without starting the rail

Run this PowerShell command from the folder containing the executable. It writes
the version to `version.txt` and displays it:

```powershell
Start-Process ./virtual-desktop-rail.exe -ArgumentList '--version' -NoNewWindow -Wait -RedirectStandardOutput version.txt
Get-Content ./version.txt
```

Use `--version --json` for machine-readable version, full Git commit, and dirty state.
Portable packages include `BUILD.json` and `SHA256.json` to identify the executable.
The diagnostic `--status` command reports the running instance's build; `--version`
describes the executable you invoke. For build and diagnostic tools, see the
[contributor documentation](../.devdocs/README.md).
