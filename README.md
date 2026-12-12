<p align="center">
  <img src="art/logo_wordmark.png" alt="NEONREMEMBER" width="560" />
</p>

<p align="center"><b>A neon clock, calendar, alarms, timers and always-on-top sticky notes, in a slim strip in the bottom-right corner of your screen.</b><br/>
Part of <b>NeonTools</b>. Windows and macOS (Apple Silicon).</p>

<p align="center"><img src="art/splash.png" alt="" width="860" /></p>

---

## Quick start

1. **Download** from [Releases](../../releases/latest):
   - **Windows:** run `NEONREMEMBER_<version>_x64-setup.exe`.
   - **macOS:** open `NEONREMEMBER_<version>_aarch64.dmg` and drag NEONREMEMBER to Applications.
2. A slim **neon clock strip** appears in the bottom-right corner, right above the taskbar, showing your system time and date, extra time zones, and whatever is coming up next.
3. **Click the clock** (or press <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>C</kbd>) to open the full panel. Press **›** to fold it back into the strip.
4. **New sticky note:** use the note button, <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>N</kbd>, or the tray icon.

<p align="center"><img src="docs/img/neonremember-guide.png" alt="Quick guide: strip, panel, sticky notes, alerts" width="980" /></p>
<p align="center"><sub>Shown with demo data.</sub></p>

### The panel
| Part | What it does |
|---|---|
| **Clock** | Digital, analog or minimal. 12 or 24 h, seconds on or off, and a choice of neon accent (cyan, magenta, amber, green or violet). It always follows your system time. |
| **World clocks** | Add any time zone. They show in both the strip and the panel, and mark when that zone is already on the next or previous day. |
| **Calendar** | Month view. Dots show events and pinned notes in their colours. Click a day to see its agenda; double-click a day to add an event. Options: week starts Monday or Sunday, and week numbers. |
| **Agenda** | The selected day's events, which can repeat daily, weekly, monthly or yearly and have a reminder, plus any notes pinned to that day. |
| **Alarms** | One-off or repeating on chosen days (weekdays, weekends, any mix). Switch each on or off. |
| **Timers** | One tap for 1, 5, 10 or 25 minutes or 1 hour, or set any length. Pause, resume or reset each. |
| **Notes** | Every sticky note in one list. Show or hide each, ghost it, delete it, or make all notes clickable again. |
| **Settings (⚙)** | Clock style, accent, hours, seconds, date format, week options, world clocks, alert sound (off by default), start at login, and **.ics import/export** to bring events in from Google or Outlook, or back them up. |

### Sticky notes
- Notes **stay on top of everything**. Drag one by its bar and resize it from the corner.
- **Text or checklist** (☑): switching a text note to a checklist turns each line into an item.
- **Colour** (◐): every note glows in its own neon colour.
- **Pin to a date** (📌): the note also appears in that day's agenda and on the calendar.
- **Ghost** (👻): the note goes translucent and click-through, so it floats over your work without getting in the way. Make it clickable again from the panel's **Notes** tab or the tray menu.
- **Collapse** (▾) to just the title bar, or **hide** (✕) it without deleting it.
- Notes, with their position and size, are saved and come back after a restart.

### Alerts
Alarms, timers and event reminders open a pulsing **neon popup** on top of everything, with **Snooze 5**, **Snooze 10** and **Dismiss**. A sound is **optional and off by default**: turn on **Settings › Alert sound** for a neon chirp. NEONREMEMBER runs from the **tray** and **starts at login** (you can turn that off in Settings), so alerts fire even when the panel is closed. It never touches the Windows taskbar clock.

### Your data
Everything is stored **locally** in one file: `%APPDATA%\NeonRemember\data.json` on Windows, `~/Library/Application Support/NeonRemember/data.json` on macOS. Nothing is sent online. Use **.ics export** for backups.

## Works with the other Neon apps

The NeonTools apps can see each other's windows and arrange themselves so they never overlap. Nothing needs setting up.

- **NEONREMEMBER** and **NEONCAP** sit in the **bottom-right corner, right above the taskbar**, stacked on top of each other. Whichever you opened first sits at the bottom. Close one and the others slide down. If the screen is too short for both, the newer one gets a little shorter, or moves into a second column.
- **NEONCLIPBOARD** docks to its edge right beside that corner stack.
- **Big windows** (NEONTASKS, NEONWORKSPACE, NEONDISK) keep out of the space those panels use. The maximize button fills only the free area, and a window that had to shrink grows back when a panel closes. Drop one next to another Neon window and it snaps alongside.
- If you have Windows' **Text size** setting enlarged, the narrow panels zoom their contents to fit instead of cutting text off.

<p align="center"><img src="docs/img/neon-docking.png" alt="Neon apps docked together: corner stack, clipboard beside it, big window making room" width="980" /></p>

## NeonTools plugin
NEONREMEMBER works standalone and is also a **NeonTools** plugin. [`neontools.json`](neontools.json) tells the NeonTools sidebar how to install and launch it from this repo's releases.

## Build from source
You need Rust (stable), Node 18+ and, on Windows, Visual Studio Build Tools (C++).

```powershell
npm install
npm run tauri dev               # run
npm run tauri build             # installer → src-tauri/target/release/bundle
cd src-tauri; cargo test        # scheduler + .ics tests
```

Developer helpers:
- `NEONREMEMBER_DATA=<folder>` uses a different data folder.
- `NEONREMEMBER_NO_AUTOSTART=1` stops dev runs from registering themselves at login.
- `NEONREMEMBER_TEST=smoke` drives the real app through timers, alerts, notes and the panel, then exits.

### Releasing
Push a `vX.Y.Z` tag. The **Release** workflow builds the Windows `.exe` and the macOS `.dmg` and attaches both to the release. Bump the version in `package.json`, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json` first. macOS signing works the same way as in NEONCAP: add the Apple secrets to the repo, and without them the DMG is ad-hoc signed.

## License
GPL-3.0-or-later. Art generated locally with ComfyUI (FLUX).
