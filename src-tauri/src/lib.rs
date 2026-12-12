// NEONREMEMBER — neon clock, calendar, alarms, timers and sticky notes. Part of NeonTools.
// SPDX-License-Identifier: GPL-3.0-or-later

mod data;
mod neondock;
mod sched;

use data::{Alarm, Data, Event, Note, Settings, Timer};
use parking_lot::Mutex;
use sched::Alert;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::time::Duration;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, PhysicalSize, WebviewUrl,
    WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

const STRIP_W: f64 = 104.0;
const STRIP_H: f64 = 560.0;
const PANEL_W: f64 = 420.0;
const NOTE_COLLAPSED_H: f64 = 46.0;

struct State {
    data: Data,
    alerts: Vec<Alert>,
    expanded: bool,
}

fn st() -> &'static Mutex<State> {
    static S: OnceLock<Mutex<State>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(State { data: data::load(), alerts: vec![], expanded: false }))
}

static DIRTY: AtomicBool = AtomicBool::new(false);

/// Persist soon (a saver thread flushes once a second) and push the new data to every window.
fn changed(app: &AppHandle) {
    DIRTY.store(true, Ordering::SeqCst);
    let d = st().lock().data.clone();
    let _ = app.emit("data", d);
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

// ───────────────────────── docking ─────────────────────────

fn dock_main(app: &AppHandle) {
    let Some(w) = app.get_webview_window("main") else { return };
    let expanded = st().lock().expanded;
    let mon = w.primary_monitor().ok().flatten().or_else(|| w.current_monitor().ok().flatten());
    let Some(m) = mon else { return };
    let s = m.scale_factor();
    let wa = m.work_area();
    let wh = wa.size.height as f64 / s;
    let (lw, lh) = if expanded { (PANEL_W, (wh - 24.0).min(980.0)) } else { (STRIP_W, STRIP_H.min(wh - 24.0)) };
    // NeonDock: bottom-right corner just above the taskbar, stacked with the other Neon corner
    // panels (whichever opened first sits at the bottom)
    let mon = [m.position().x, m.position().y, m.size().width as i32, m.size().height as i32];
    let work = [wa.position.x, wa.position.y, wa.size.width as i32, wa.size.height as i32];
    let (pw, ph) = ((lw * s).round() as i32, (lh * s).round() as i32);
    // the strip may get shorter to stay stacked with the others (its contents zoom to fit)
    let min_h = if expanded { ph } else { (380.0 * s) as i32 };
    let [x, y, ph] = neondock::corner_slot(mon, work, pw, ph, min_h);
    if w.outer_size().ok() != Some(PhysicalSize::new(pw as u32, ph as u32)) {
        let _ = w.set_size(PhysicalSize::new(pw as u32, ph as u32));
    }
    if w.outer_position().ok() != Some(PhysicalPosition::new(x, y)) {
        let _ = w.set_position(PhysicalPosition::new(x, y));
    }
}

#[tauri::command(async)]
fn set_expanded(app: AppHandle, expanded: bool) {
    st().lock().expanded = expanded;
    dock_main(&app);
    let _ = app.emit("expanded", expanded);
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        if expanded {
            let _ = w.set_focus();
        }
    }
}

fn toggle_expanded(app: &AppHandle) {
    let e = !st().lock().expanded;
    set_expanded(app.clone(), e);
}

// ───────────────────────── data commands ─────────────────────────

#[tauri::command(async)]
fn get_data() -> Data {
    st().lock().data.clone()
}

#[tauri::command(async)]
fn get_expanded() -> bool {
    st().lock().expanded
}

#[tauri::command(async)]
fn set_settings(app: AppHandle, settings: Settings) {
    let autostart = settings.autostart;
    st().lock().data.settings = settings;
    apply_autostart(&app, autostart);
    changed(&app);
}

#[tauri::command(async)]
fn upsert_event(app: AppHandle, mut event: Event) -> String {
    if event.id.is_empty() {
        event.id = data::new_id("ev");
    }
    let id = event.id.clone();
    {
        let mut s = st().lock();
        // a changed time/date should be allowed to remind again
        let prefix = format!("{id}@");
        s.data.fired.retain(|k| !k.starts_with(&prefix));
        match s.data.events.iter_mut().find(|e| e.id == id) {
            Some(e) => *e = event,
            None => s.data.events.push(event),
        }
    }
    changed(&app);
    id
}

#[tauri::command(async)]
fn delete_event(app: AppHandle, id: String) {
    st().lock().data.events.retain(|e| e.id != id);
    changed(&app);
}

#[tauri::command(async)]
fn upsert_alarm(app: AppHandle, mut alarm: Alarm) -> String {
    if alarm.id.is_empty() {
        alarm.id = data::new_id("al");
    }
    let id = alarm.id.clone();
    {
        let mut s = st().lock();
        match s.data.alarms.iter_mut().find(|a| a.id == id) {
            Some(a) => *a = alarm,
            None => s.data.alarms.push(alarm),
        }
    }
    changed(&app);
    id
}

#[tauri::command(async)]
fn delete_alarm(app: AppHandle, id: String) {
    st().lock().data.alarms.retain(|a| a.id != id);
    changed(&app);
}

#[tauri::command(async)]
fn timer_add(app: AppHandle, label: String, duration_ms: i64) {
    let t = Timer { id: data::new_id("tm"), label, duration_ms, ends_at: Some(now_ms() + duration_ms), remaining_ms: None, done: false };
    st().lock().data.timers.push(t);
    changed(&app);
}

#[tauri::command(async)]
fn timer_toggle(app: AppHandle, id: String) {
    {
        let mut s = st().lock();
        if let Some(t) = s.data.timers.iter_mut().find(|t| t.id == id) {
            let now = now_ms();
            if let Some(end) = t.ends_at.take() {
                t.remaining_ms = Some((end - now).max(0)); // pause
            } else {
                let rem = t.remaining_ms.take().unwrap_or(t.duration_ms); // resume / restart
                t.ends_at = Some(now + rem);
                t.done = false;
            }
        }
    }
    changed(&app);
}

#[tauri::command(async)]
fn timer_reset(app: AppHandle, id: String) {
    if let Some(t) = st().lock().data.timers.iter_mut().find(|t| t.id == id) {
        t.ends_at = None;
        t.remaining_ms = None;
        t.done = false;
    }
    changed(&app);
}

#[tauri::command(async)]
fn timer_delete(app: AppHandle, id: String) {
    st().lock().data.timers.retain(|t| t.id != id);
    changed(&app);
}

#[tauri::command(async)]
fn import_ics(app: AppHandle, path: String) -> Result<usize, String> {
    let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let evs = data::import_ics(&text);
    let n = evs.len();
    st().lock().data.events.extend(evs);
    changed(&app);
    Ok(n)
}

#[tauri::command(async)]
fn export_ics(path: String) -> Result<usize, String> {
    let evs = st().lock().data.events.clone();
    std::fs::write(&path, data::export_ics(&evs)).map_err(|e| e.to_string())?;
    Ok(evs.len())
}

// ───────────────────────── sticky notes ─────────────────────────

fn note_label(id: &str) -> String {
    format!("note-{}", id.replace(|c: char| !c.is_ascii_alphanumeric(), "_"))
}

fn open_note_window(app: &AppHandle, n: &Note) {
    let label = note_label(&n.id);
    if let Some(w) = app.get_webview_window(&label) {
        let _ = w.show();
        return;
    }
    let h = if n.collapsed { NOTE_COLLAPSED_H } else { n.h };
    let Ok(w) = WebviewWindowBuilder::new(app, &label, WebviewUrl::App(format!("note.html?id={}", n.id).into()))
        .title(format!("NEONREMEMBER · {}", n.title))
        .inner_size(n.w, h)
        .position(n.x, n.y)
        .min_inner_size(170.0, NOTE_COLLAPSED_H)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(true)
        .focused(false)
        .build()
    else {
        return;
    };
    if n.ghost {
        let _ = w.set_ignore_cursor_events(true);
    }
    let (app2, id) = (app.clone(), n.id.clone());
    w.on_window_event(move |ev| match ev {
        WindowEvent::Moved(p) => note_geom(&app2, &id, Some(*p), None),
        WindowEvent::Resized(sz) => note_geom(&app2, &id, None, Some(*sz)),
        _ => {}
    });
}

fn note_geom(app: &AppHandle, id: &str, pos: Option<PhysicalPosition<i32>>, size: Option<PhysicalSize<u32>>) {
    let Some(w) = app.get_webview_window(&note_label(id)) else { return };
    let s = w.scale_factor().unwrap_or(1.0);
    let mut g = st().lock();
    let Some(n) = g.data.notes.iter_mut().find(|n| n.id == id) else { return };
    if let Some(p) = pos {
        n.x = p.x as f64 / s;
        n.y = p.y as f64 / s;
    }
    if let Some(sz) = size {
        if sz.width > 0 && sz.height > 0 {
            n.w = sz.width as f64 / s;
            if !n.collapsed {
                n.h = sz.height as f64 / s;
            }
        }
    }
    DIRTY.store(true, Ordering::SeqCst);
}

#[tauri::command(async)]
fn note_new(app: AppHandle, date: Option<String>) -> String {
    // cascade new notes near the top-middle of the main screen
    let count = st().lock().data.notes.iter().filter(|n| n.open).count() as f64;
    let mut x = 260.0 + (count % 8.0) * 28.0;
    let y = 160.0 + (count % 8.0) * 28.0;
    if let Some(m) = app.get_webview_window("main").and_then(|w| w.primary_monitor().ok().flatten()) {
        x = m.size().width as f64 / m.scale_factor() / 2.0 - 140.0 + (count % 8.0) * 28.0;
    }
    let colors = ["amber", "cyan", "magenta", "green", "violet"];
    let n = Note {
        id: data::new_id("nt"),
        title: "Note".into(),
        color: colors[(count as usize) % colors.len()].into(),
        x,
        y,
        date,
        created: now_ms(),
        ..Default::default()
    };
    let id = n.id.clone();
    st().lock().data.notes.push(n.clone());
    open_note_window(&app, &n);
    if let Some(w) = app.get_webview_window(&note_label(&id)) {
        let _ = w.set_focus();
    }
    changed(&app);
    id
}

/// Content / look updates from the note window or the panel (geometry is tracked separately).
#[tauri::command(async)]
fn note_update(app: AppHandle, note: Note) {
    let mut resize: Option<(f64, f64)> = None;
    let mut ghost_change: Option<bool> = None;
    {
        let mut g = st().lock();
        if let Some(n) = g.data.notes.iter_mut().find(|n| n.id == note.id) {
            if n.collapsed != note.collapsed {
                resize = Some((n.w, if note.collapsed { NOTE_COLLAPSED_H } else { n.h }));
            }
            if n.ghost != note.ghost {
                ghost_change = Some(note.ghost);
            }
            let (x, y, w, h, open) = (n.x, n.y, n.w, n.h, n.open);
            *n = Note { x, y, w, h, open, ..note.clone() };
        }
    }
    if let Some(win) = app.get_webview_window(&note_label(&note.id)) {
        if let Some((w, h)) = resize {
            let _ = win.set_size(LogicalSize::new(w, h));
        }
        if let Some(gh) = ghost_change {
            let _ = win.set_ignore_cursor_events(gh);
        }
        let _ = win.set_title(&format!("NEONREMEMBER · {}", note.title));
    }
    changed(&app);
}

#[tauri::command(async)]
fn note_set_open(app: AppHandle, id: String, open: bool) {
    let n = {
        let mut g = st().lock();
        let Some(n) = g.data.notes.iter_mut().find(|n| n.id == id) else { return };
        n.open = open;
        n.clone()
    };
    if open {
        open_note_window(&app, &n);
    } else if let Some(w) = app.get_webview_window(&note_label(&id)) {
        let _ = w.close();
    }
    changed(&app);
}

#[tauri::command(async)]
fn note_delete(app: AppHandle, id: String) {
    st().lock().data.notes.retain(|n| n.id != id);
    if let Some(w) = app.get_webview_window(&note_label(&id)) {
        let _ = w.close();
    }
    changed(&app);
}

/// Make every ghosted (click-through) note clickable again.
#[tauri::command(async)]
fn notes_unghost_all(app: AppHandle) {
    let ids: Vec<String> = {
        let mut g = st().lock();
        g.data
            .notes
            .iter_mut()
            .filter(|n| n.ghost)
            .map(|n| {
                n.ghost = false;
                n.id.clone()
            })
            .collect()
    };
    for id in ids {
        if let Some(w) = app.get_webview_window(&note_label(&id)) {
            let _ = w.set_ignore_cursor_events(false);
        }
    }
    changed(&app);
}

#[tauri::command(async)]
fn notes_show_all(app: AppHandle, show: bool) {
    let notes: Vec<Note> = {
        let mut g = st().lock();
        for n in g.data.notes.iter_mut() {
            n.open = show;
        }
        g.data.notes.clone()
    };
    for n in &notes {
        if show {
            open_note_window(&app, n);
        } else if let Some(w) = app.get_webview_window(&note_label(&n.id)) {
            let _ = w.close();
        }
    }
    changed(&app);
}

// ───────────────────────── alerts ─────────────────────────

fn show_alert_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("alert") {
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    if let Ok(w) = WebviewWindowBuilder::new(app, "alert", WebviewUrl::App("alert.html".into()))
        .title("NEONREMEMBER · Alert")
        .inner_size(460.0, 300.0)
        .center()
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .resizable(false)
        .focused(true)
        .build()
    {
        let _ = w.set_focus();
    }
}

#[tauri::command(async)]
fn get_alerts() -> Vec<Alert> {
    st().lock().alerts.clone()
}

fn after_alert_change(app: &AppHandle) {
    let left = st().lock().alerts.clone();
    let _ = app.emit("alerts", left.clone());
    if left.is_empty() {
        if let Some(w) = app.get_webview_window("alert") {
            let _ = w.close();
        }
    }
}

#[tauri::command(async)]
fn alert_dismiss(app: AppHandle, key: String) {
    st().lock().alerts.retain(|a| a.key != key);
    after_alert_change(&app);
}

#[tauri::command(async)]
fn alert_snooze(app: AppHandle, key: String, minutes: i64) {
    {
        let mut g = st().lock();
        if let Some(pos) = g.alerts.iter().position(|a| a.key == key) {
            let a = g.alerts.remove(pos);
            let until = now_ms() + minutes * 60_000;
            if a.kind == "alarm" {
                if let Some(al) = g.data.alarms.iter_mut().find(|x| x.id == a.source_id) {
                    al.snooze_until = Some(until);
                }
            } else {
                // timers and event reminders snooze as a one-off timer
                let t = Timer {
                    id: data::new_id("tm"),
                    label: format!("{} (snoozed)", a.title),
                    duration_ms: minutes * 60_000,
                    ends_at: Some(until),
                    remaining_ms: None,
                    done: false,
                };
                g.data.timers.push(t);
            }
        }
    }
    changed(&app);
    after_alert_change(&app);
}

fn start_scheduler(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(500));
        let fired = {
            let mut g = st().lock();
            let now = chrono::Local::now().naive_local();
            let fired = sched::due(&mut g.data, now, now_ms());
            for a in &fired {
                if !g.alerts.iter().any(|x| x.key == a.key) {
                    g.alerts.push(a.clone());
                }
            }
            fired
        };
        if !fired.is_empty() {
            changed(&app);
            let _ = app.emit("alerts", st().lock().alerts.clone());
            let h = app.clone();
            let _ = app.run_on_main_thread(move || show_alert_window(&h));
        }
    });
    // saver: batches writes (note dragging fires many move events)
    std::thread::spawn(|| loop {
        std::thread::sleep(Duration::from_secs(1));
        if DIRTY.swap(false, Ordering::SeqCst) {
            let d = st().lock().data.clone();
            data::save(&d);
        }
    });
}

// ───────────────────────── app ─────────────────────────

fn apply_autostart(app: &AppHandle, on: bool) {
    if std::env::var_os("NEONREMEMBER_NO_AUTOSTART").is_some() {
        return; // dev/test runs must not register themselves at login
    }
    let al = app.autolaunch();
    let cur = al.is_enabled().unwrap_or(false);
    if on && !cur {
        let _ = al.enable();
    } else if !on && cur {
        let _ = al.disable();
    }
}

#[tauri::command(async)]
fn quit(app: AppHandle) {
    let d = st().lock().data.clone();
    data::save(&d);
    neondock::shutdown();
    app.exit(0);
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open NeonRemember", true, None::<&str>)?;
    let note = MenuItem::with_id(app, "note", "New sticky note", true, None::<&str>)?;
    let show = MenuItem::with_id(app, "shownotes", "Show all notes", true, None::<&str>)?;
    let hide = MenuItem::with_id(app, "hidenotes", "Hide all notes", true, None::<&str>)?;
    let unghost = MenuItem::with_id(app, "unghost", "Make notes clickable", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit_i = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &note, &show, &hide, &unghost, &sep, &quit_i])?;
    let mut b = TrayIconBuilder::with_id("main")
        .tooltip("NEONREMEMBER")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, ev| {
            let app = app.clone();
            let id = ev.id().as_ref().to_string();
            std::thread::spawn(move || match id.as_str() {
                "open" => set_expanded(app, true),
                "note" => {
                    note_new(app, None);
                }
                "shownotes" => notes_show_all(app, true),
                "hidenotes" => notes_show_all(app, false),
                "unghost" => notes_unghost_all(app),
                "quit" => quit(app),
                _ => {}
            });
        })
        .on_tray_icon_event(|tray, ev| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev {
                let app = tray.app_handle().clone();
                std::thread::spawn(move || toggle_expanded(&app));
            }
        });
    if let Some(icon) = app.default_window_icon() {
        b = b.icon(icon.clone());
    }
    b.build(app)?;
    Ok(())
}

fn hotkeys(app: &AppHandle) {
    let ca = Modifiers::CONTROL | Modifiers::ALT;
    let panel = Shortcut::new(Some(ca), Code::KeyC);
    let note = Shortcut::new(Some(ca), Code::KeyN);
    let _ = app.global_shortcut().on_shortcuts([panel, note], move |app, s, ev| {
        if ev.state != ShortcutState::Pressed {
            return;
        }
        let (app, s) = (app.clone(), *s);
        // shortcut callbacks run on the UI thread; window work happens off it
        std::thread::spawn(move || {
            if s == panel {
                toggle_expanded(&app);
            } else if s == note {
                note_new(app, None);
            }
        });
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            let app = app.clone();
            std::thread::spawn(move || set_expanded(app, true));
        }))
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec!["--autostart"])))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let h = app.handle().clone();
            let (autostart, notes) = {
                let g = st().lock();
                (g.data.settings.autostart, g.data.notes.clone())
            };
            apply_autostart(&h, autostart);
            neondock::start(&h, "neonremember", "main", neondock::Kind::Edge, Some(neondock::Edge::Corner), Some(dock_main));
            dock_main(&h);
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.show();
                let h2 = h.clone();
                w.on_window_event(move |ev| {
                    // closing the panel collapses it to the strip; Quit lives in the tray / settings
                    if let WindowEvent::CloseRequested { api, .. } = ev {
                        api.prevent_close();
                        let h3 = h2.clone();
                        std::thread::spawn(move || set_expanded(h3, false));
                    }
                });
            }
            for n in notes.iter().filter(|n| n.open) {
                open_note_window(&h, n);
            }
            let _ = build_tray(&h);
            hotkeys(&h);
            start_scheduler(h.clone());
            if std::env::var("NEONREMEMBER_TEST").as_deref() == Ok("smoke") {
                smoke_test(h.clone());
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_data,
            get_expanded,
            set_settings,
            set_expanded,
            upsert_event,
            delete_event,
            upsert_alarm,
            delete_alarm,
            timer_add,
            timer_toggle,
            timer_reset,
            timer_delete,
            import_ics,
            export_ics,
            note_new,
            note_update,
            note_set_open,
            note_delete,
            notes_unghost_all,
            notes_show_all,
            get_alerts,
            alert_dismiss,
            alert_snooze,
            quit
        ])
        .run(tauri::generate_context!())
        .expect("error while running NEONREMEMBER");
}

/// Dev aid (`NEONREMEMBER_TEST=smoke`, use with NEONREMEMBER_DATA=<temp dir>): drives the real
/// app — timer alert, sticky note windows, ghost/collapse, panel docking, event reminder, snooze.
fn smoke_test(app: AppHandle) {
    std::thread::spawn(move || {
        let wait = |ms: u64| std::thread::sleep(Duration::from_millis(ms));
        let ok = |name: &str, pass: bool| println!("SMOKE {} {name}", if pass { "PASS" } else { "FAIL" });
        wait(2500);
        println!("SMOKE stage strip");
        wait(2500);
        timer_add(app.clone(), "Tea".into(), 2000);
        wait(3200);
        ok("timer fired alert", st().lock().alerts.iter().any(|a| a.kind == "timer"));
        ok("alert window open", app.get_webview_window("alert").is_some());
        println!("SMOKE stage alert");
        wait(2500);
        let key = st().lock().alerts[0].key.clone();
        alert_snooze(app.clone(), key, 1);
        wait(600);
        ok("snooze queued a timer", st().lock().data.timers.iter().any(|t| t.label.contains("snoozed")));
        ok("alert window closed", app.get_webview_window("alert").is_none());
        let id = note_new(app.clone(), Some(chrono::Local::now().format("%Y-%m-%d").to_string()));
        wait(1500);
        let label = note_label(&id);
        ok("note window open", app.get_webview_window(&label).is_some());
        let mut n = st().lock().data.notes.iter().find(|n| n.id == id).cloned().unwrap();
        n.title = "Groceries".into();
        n.mode = "check".into();
        n.items = vec![data::Item { t: "Coffee beans".into(), done: true }, data::Item { t: "Oat milk".into(), done: false }, data::Item { t: "Batteries".into(), done: false }];
        n.color = "magenta".into();
        note_update(app.clone(), n.clone());
        let id2 = note_new(app.clone(), None);
        let mut n2 = st().lock().data.notes.iter().find(|n| n.id == id2).cloned().unwrap();
        n2.title = "Ideas".into();
        n2.text = "Neon sidebar host for all tools\nShip NeonRemember v1.0".into();
        n2.color = "cyan".into();
        note_update(app.clone(), n2.clone());
        wait(1500);
        println!("SMOKE stage notes");
        wait(2500);
        n2.ghost = true;
        note_update(app.clone(), n2.clone());
        n.collapsed = true;
        note_update(app.clone(), n.clone());
        wait(800);
        let h_collapsed = app.get_webview_window(&label).and_then(|w| w.inner_size().ok()).map(|s| s.height).unwrap_or(0);
        let sf = app.get_webview_window(&label).and_then(|w| w.scale_factor().ok()).unwrap_or(1.0);
        ok("note collapses", (h_collapsed as f64 / sf - NOTE_COLLAPSED_H).abs() < 4.0);
        notes_unghost_all(app.clone());
        ok("unghost all", st().lock().data.notes.iter().all(|n| !n.ghost));
        // event reminder due now
        let now = chrono::Local::now() + chrono::Duration::minutes(5);
        let ev = Event { title: "Design review".into(), date: now.format("%Y-%m-%d").to_string(), time: Some(now.format("%H:%M").to_string()), remind_min: Some(5), repeat: "none".into(), category: "violet".into(), ..Default::default() };
        upsert_event(app.clone(), ev);
        wait(1500);
        ok("event reminder fired", st().lock().alerts.iter().any(|a| a.kind == "event"));
        let keys: Vec<String> = st().lock().alerts.iter().map(|a| a.key.clone()).collect();
        for k in keys { alert_dismiss(app.clone(), k); }
        set_expanded(app.clone(), true);
        wait(1500);
        let w = app.get_webview_window("main").and_then(|w| w.inner_size().ok().map(|s| s.width as f64 / w.scale_factor().unwrap_or(1.0))).unwrap_or(0.0);
        ok("panel expands", (w - PANEL_W).abs() < 4.0);
        println!("SMOKE stage panel");
        wait(3000);
        set_expanded(app.clone(), false);
        wait(800);
        let w = app.get_webview_window("main").and_then(|w| w.inner_size().ok().map(|s| s.width as f64 / w.scale_factor().unwrap_or(1.0))).unwrap_or(0.0);
        ok("collapses to strip", (w - STRIP_W).abs() < 4.0);
        wait(1500);
        ok("data saved", data::file().exists());
        println!("SMOKE done");
        app.exit(0);
    });
}
