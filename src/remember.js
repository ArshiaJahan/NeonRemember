import {
  invoke, listen, $, esc, ACCENTS, COLOR_KEYS, applyAccent, pad, ymd, parseYmd, occursOn,
  timeParts, fmtTime, fmtDate, weekday, fmtDur, isoWeek, nextUp, COMMON_ZONES,
} from "./common.js";

let data = await invoke("get_data");
let expanded = await invoke("get_expanded");
let view = new Date(); view.setDate(1);           // month shown in the calendar
let sel = ymd(new Date());                         // selected day (YYYY-MM-DD)
let editing = null;                                // event being edited
let alarmDays = [];                                // day toggles for a new alarm

const S = () => data.settings;
const DAY_LETTERS = ["S", "M", "T", "W", "T", "F", "S"];

// ───────────── strip / panel switching ─────────────
function setMode(exp) {
  expanded = exp;
  $("strip").classList.toggle("hidden", exp);
  $("panel").classList.toggle("hidden", !exp);
  if (exp) renderAll();
}
listen("expanded", (e) => setMode(e.payload));
$("s-clock").onclick = () => invoke("set_expanded", { expanded: true });
$("s-open").onclick = () => invoke("set_expanded", { expanded: true });
$("p-close").onclick = () => invoke("set_expanded", { expanded: false });
$("s-note").onclick = () => invoke("note_new", { date: null });
$("p-note").onclick = () => invoke("note_new", { date: null });

listen("data", (e) => {
  data = e.payload;
  applyAccent(S().accent);
  document.body.classList.toggle("no-sec", !S().seconds);
  if (expanded) renderAll();
  tick(true);
});

// ───────────── clocks (every 250 ms) ─────────────
let lastMinute = -1;
function tick(force = false) {
  const now = new Date(), s = S();
  const p = timeParts(now, s);
  // strip
  $("s-h").textContent = p.h;
  $("s-m").textContent = p.m;
  $("s-s").textContent = p.s;
  $("s-ap").textContent = s.hour24 ? "" : p.ap;
  $("s-wd").textContent = weekday(now);
  $("s-day").textContent = pad(now.getDate());
  $("s-mon").textContent = now.toLocaleString(undefined, { month: "short" }).toUpperCase();
  $("s-world").innerHTML = s.world
    .slice(0, 3)
    .map((w) => `<div class="s-wc">${esc((w.label || w.tz.split("/").pop().replace("_", " ")).toUpperCase())}<b>${esc(fmtTime(now, s, { tz: w.tz, seconds: false }))}</b></div>`)
    .join("");
  const nx = nextUp(data, now);
  $("s-next").innerHTML = nx
    ? `${nx.kind.toUpperCase()}<b>${nx.kind === "timer" ? fmtDur(nx.at - now) : nx.allDay ? "TODAY" : relTime(nx.at - now)}</b><span>${esc(nx.label)}</span>`
    : `NOTHING<br>SCHEDULED`;

  if (!expanded) return;
  // panel big clock
  renderBigClock(now, p);
  $("p-wd").textContent = weekday(now, "long");
  $("p-date").textContent = fmtDate(now, s);
  $("p-week").textContent = s.week_numbers ? `· W${isoWeek(now)}` : "";
  $("p-world").innerHTML = s.world
    .map((w) => {
      const there = new Date(now.toLocaleString("en-US", { timeZone: w.tz }));
      const dd = Math.round((new Date(there.getFullYear(), there.getMonth(), there.getDate()) - new Date(now.getFullYear(), now.getMonth(), now.getDate())) / 864e5);
      return `<span class="wc-chip">${esc(w.label || w.tz.split("/").pop().replace("_", " "))}<b>${esc(fmtTime(now, s, { tz: w.tz, seconds: false }))}</b>${dd ? `<i>${dd > 0 ? "+1" : "−1"}d</i>` : ""}</span>`;
    })
    .join("");
  // timers count down live
  renderTimers(now);
  if (now.getMinutes() !== lastMinute || force) {
    lastMinute = now.getMinutes();
    if (ymd(now) !== $("cal").dataset.today) renderCalendar();
  }
}
function relTime(ms) {
  const m = Math.round(ms / 60000);
  if (m < 60) return `IN ${m} MIN`;
  const h = Math.floor(m / 60);
  if (h < 24) return `IN ${h}H ${pad(m % 60)}`;
  return `IN ${Math.round(h / 24)} D`;
}

function renderBigClock(now, p) {
  const s = S(), el = $("big-clock");
  if (s.clock_style === "analog") {
    const h = now.getHours() % 12, m = now.getMinutes(), sec = now.getSeconds() + now.getMilliseconds() / 1000;
    const ah = (h + m / 60) * 30, am = (m + sec / 60) * 6, as = sec * 6;
    let ticks = "";
    for (let i = 0; i < 60; i++) {
      const big = i % 5 === 0, r0 = big ? 66 : 71, a = (i * 6 * Math.PI) / 180;
      ticks += `<line x1="${(r0 * Math.sin(a)).toFixed(1)}" y1="${(-r0 * Math.cos(a)).toFixed(1)}" x2="${(76 * Math.sin(a)).toFixed(1)}" y2="${(-76 * Math.cos(a)).toFixed(1)}" stroke="${big ? "var(--cyan)" : "#36414d"}" stroke-width="${big ? 2.5 : 1}"/>`;
    }
    el.className = "big-clock";
    el.innerHTML = `<svg class="analog" viewBox="-85 -85 170 170">
      <circle r="80" fill="#07090c" stroke="var(--cyan)" stroke-width="2" style="filter:drop-shadow(0 0 6px var(--cyan-glow))"/>
      ${ticks}
      <line y2="-42" stroke="#d8f6ff" stroke-width="5" stroke-linecap="round" transform="rotate(${ah})"/>
      <line y2="-62" stroke="var(--cyan)" stroke-width="3" stroke-linecap="round" transform="rotate(${am})" style="filter:drop-shadow(0 0 4px var(--cyan))"/>
      ${s.seconds ? `<line y1="12" y2="-68" stroke="#ff2bd6" stroke-width="1.5" transform="rotate(${as})" style="filter:drop-shadow(0 0 4px #ff2bd6)"/>` : ""}
      <circle r="4" fill="#ff2bd6"/></svg>`;
  } else if (s.clock_style === "minimal") {
    el.className = "big-clock";
    el.innerHTML = `<span class="minimal">${p.h}:${p.m}</span>${s.hour24 ? "" : `<span class="dig ap">${p.ap}</span>`}`;
  } else {
    el.className = "big-clock";
    el.innerHTML = `<span class="dig">${p.h}</span><span class="dig colon">:</span><span class="dig">${p.m}</span>${s.seconds ? `<span class="dig sec">${p.s}</span>` : ""}${s.hour24 ? "" : `<span class="dig ap">${p.ap}</span>`}`;
  }
}

// ───────────── calendar ─────────────
function renderCalendar() {
  const s = S(), today = ymd(new Date());
  $("cal").dataset.today = today;
  $("cal-title").textContent = view.toLocaleString(undefined, { month: "long", year: "numeric" }).toUpperCase();
  const cols = s.week_numbers ? 8 : 7;
  $("cal").style.gridTemplateColumns = s.week_numbers ? "22px repeat(7, 1fr)" : "repeat(7, 1fr)";
  let html = s.week_numbers ? `<span></span>` : "";
  for (let i = 0; i < 7; i++) html += `<span class="dow">${["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"][(i + s.week_start) % 7]}</span>`;
  const first = new Date(view.getFullYear(), view.getMonth(), 1);
  const offset = (first.getDay() - s.week_start + 7) % 7;
  const start = new Date(first.getFullYear(), first.getMonth(), 1 - offset);
  for (let i = 0; i < 42; i++) {
    const d = new Date(start.getFullYear(), start.getMonth(), start.getDate() + i);
    if (i % 7 === 0 && s.week_numbers) html += `<span class="wn">${isoWeek(d)}</span>`;
    const key = ymd(d);
    const evs = data.events.filter((e) => occursOn(e, d));
    const pinned = data.notes.filter((n) => n.date === key);
    const dots = [...evs.map((e) => ACCENTS[e.category]?.c || ACCENTS.cyan.c), ...pinned.map((n) => ACCENTS[n.color]?.c)].slice(0, 4);
    const cls = ["day", d.getMonth() !== view.getMonth() ? "out" : "", key === today ? "today" : "", key === sel ? "sel" : ""].join(" ");
    html += `<button class="${cls}" data-d="${key}"><span>${d.getDate()}</span><span class="dots">${dots.map((c) => `<i style="color:${c}"></i>`).join("")}</span></button>`;
  }
  $("cal").innerHTML = html;
  for (const b of $("cal").querySelectorAll(".day")) {
    b.onclick = () => { sel = b.dataset.d; renderCalendar(); renderAgenda(); };
    b.ondblclick = () => openEvent(null, b.dataset.d);
  }
  void cols;
}
$("cal-prev").onclick = () => { view = new Date(view.getFullYear(), view.getMonth() - 1, 1); renderCalendar(); };
$("cal-next").onclick = () => { view = new Date(view.getFullYear(), view.getMonth() + 1, 1); renderCalendar(); };
$("cal-today").onclick = () => { const t = new Date(); view = new Date(t.getFullYear(), t.getMonth(), 1); sel = ymd(t); renderCalendar(); renderAgenda(); };

// ───────────── agenda ─────────────
function renderAgenda() {
  const d = parseYmd(sel), s = S();
  $("ag-title").textContent = `${weekday(d, "long")} ${fmtDate(d, s)}`;
  const evs = data.events.filter((e) => occursOn(e, d)).sort((a, b) => (a.time || "").localeCompare(b.time || ""));
  const notes = data.notes.filter((n) => n.date === sel);
  const rows = evs.map(
    (e) => `<div class="item click" data-ev="${e.id}" style="color:${ACCENTS[e.category]?.c || ACCENTS.cyan.c}">
      <span class="bar"></span>
      <div class="main"><div class="t">${esc(e.title || "Untitled")}</div>
      <div class="s">${e.time ? esc(e.time) + (e.end_time ? "–" + esc(e.end_time) : "") : "All day"}${e.repeat !== "none" ? " · repeats " + esc(e.repeat) : ""}${e.remind_min != null ? " · ⏰ " + (e.remind_min ? e.remind_min + " min before" : "at start") : ""}</div></div>
      <div class="acts"><button class="ibtn" data-edit="${e.id}">Edit</button></div></div>`
  );
  rows.push(
    ...notes.map(
      (n) => `<div class="item" style="color:${ACCENTS[n.color]?.c}"><span class="bar"></span>
      <div class="main"><div class="t">📌 ${esc(n.title || "Note")}</div><div class="s">${esc((n.mode === "check" ? n.items.map((i) => (i.done ? "✓ " : "□ ") + i.t).join("  ") : n.text).slice(0, 90))}</div></div>
      <div class="acts"><button class="ibtn" data-shownote="${n.id}">${n.open ? "Shown" : "Show"}</button></div></div>`
    )
  );
  $("agenda").innerHTML = rows.join("") || `<div class="empty">Nothing on this day · double-click a day or press ＋ Event</div>`;
  $("agenda").querySelectorAll("[data-ev]").forEach((r) => (r.onclick = () => openEvent(data.events.find((e) => e.id === r.dataset.ev))));
  $("agenda").querySelectorAll("[data-shownote]").forEach((b) => (b.onclick = () => invoke("note_set_open", { id: b.dataset.shownote, open: true })));
}
$("ag-add").onclick = () => openEvent(null, sel);

// ───────────── event editor ─────────────
let evColor = "cyan";
function swatchRow(el, current, onPick) {
  el.innerHTML = COLOR_KEYS.map((k) => `<button data-k="${k}" class="${k === current ? "on" : ""}" style="--c:${ACCENTS[k].c}" title="${k}"></button>`).join("");
  el.querySelectorAll("button").forEach((b) => (b.onclick = () => { el.querySelectorAll("button").forEach((x) => x.classList.toggle("on", x === b)); onPick(b.dataset.k); }));
}
function openEvent(ev, date) {
  editing = ev ? { ...ev } : { id: "", title: "", date: date || sel, time: "09:00", end_time: "10:00", category: "cyan", remind_min: 10, repeat: "none", notes: "" };
  $("ev-mode").textContent = ev ? "Edit event" : "New event";
  $("ev-title").value = editing.title;
  $("ev-date").value = editing.date;
  $("ev-allday").checked = !editing.time;
  $("ev-time").value = editing.time || "09:00";
  $("ev-end").value = editing.end_time || "";
  $("ev-repeat").value = editing.repeat || "none";
  $("ev-remind").value = editing.remind_min == null ? "" : String(editing.remind_min);
  $("ev-notes").value = editing.notes || "";
  $("ev-times").classList.toggle("hidden", !editing.time);
  evColor = editing.category || "cyan";
  swatchRow($("ev-color"), evColor, (k) => (evColor = k));
  $("ev-del").classList.toggle("hidden", !ev);
  $("ev-modal").classList.remove("hidden");
  $("ev-title").focus();
}
$("ev-allday").onchange = () => $("ev-times").classList.toggle("hidden", $("ev-allday").checked);
$("ev-cancel").onclick = () => $("ev-modal").classList.add("hidden");
$("ev-save").onclick = async () => {
  const allDay = $("ev-allday").checked;
  const ev = {
    ...editing,
    title: $("ev-title").value.trim() || "Untitled",
    date: $("ev-date").value || sel,
    time: allDay ? null : $("ev-time").value || "09:00",
    end_time: allDay || !$("ev-end").value ? null : $("ev-end").value,
    repeat: $("ev-repeat").value,
    remind_min: $("ev-remind").value === "" ? null : Number($("ev-remind").value),
    category: evColor,
    notes: $("ev-notes").value,
  };
  await invoke("upsert_event", { event: ev });
  sel = ev.date;
  $("ev-modal").classList.add("hidden");
};
$("ev-del").onclick = async () => {
  if (editing?.id) await invoke("delete_event", { id: editing.id });
  $("ev-modal").classList.add("hidden");
};
window.addEventListener("keydown", (e) => {
  if (e.key === "Escape") $("ev-modal").classList.add("hidden");
});

// ───────────── tabs ─────────────
for (const b of $("tabs").querySelectorAll("button")) {
  b.onclick = () => {
    for (const x of $("tabs").querySelectorAll("button")) x.classList.toggle("on", x === b);
    for (const t of ["alarms", "timers", "notes", "settings"]) $("tab-" + t).classList.toggle("on", t === b.dataset.tab);
  };
}

// ───────────── alarms ─────────────
function renderAlarmDays() {
  const s = S();
  $("al-days").innerHTML = [...Array(7)].map((_, i) => (i + s.week_start) % 7)
    .map((d) => `<button data-d="${d}" class="${alarmDays.includes(d) ? "on" : ""}">${["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"][d]}</button>`).join("");
  $("al-days").querySelectorAll("button").forEach((b) => (b.onclick = () => {
    const d = +b.dataset.d;
    alarmDays = alarmDays.includes(d) ? alarmDays.filter((x) => x !== d) : [...alarmDays, d];
    renderAlarmDays();
  }));
}
function daysText(days) {
  if (!days.length) return "Once";
  if (days.length === 7) return "Every day";
  const wk = [1, 2, 3, 4, 5];
  if (days.length === 5 && wk.every((d) => days.includes(d))) return "Weekdays";
  if (days.length === 2 && days.includes(0) && days.includes(6)) return "Weekends";
  return days.slice().sort().map((d) => ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"][d]).join(" ");
}
function renderAlarms() {
  const list = data.alarms.slice().sort((a, b) => a.time.localeCompare(b.time));
  $("alarms").innerHTML = list.map((a) => `<div class="item ${a.enabled ? "" : "off"}" style="color:${a.enabled ? "var(--cyan)" : "var(--steel-4)"}">
      <span class="bar"></span>
      <div class="main"><div class="big">${esc(a.time)}</div><div class="s">${esc(a.label || "Alarm")} · ${daysText(a.days)}${a.snooze_until ? " · snoozed" : ""}</div></div>
      <div class="acts"><span class="tog ${a.enabled ? "on" : ""}" data-tog="${a.id}"></span><button class="ibtn del" data-del="${a.id}">✕</button></div></div>`)
    .join("") || `<div class="empty">No alarms yet</div>`;
  $("alarms").querySelectorAll("[data-tog]").forEach((t) => (t.onclick = () => {
    const a = data.alarms.find((x) => x.id === t.dataset.tog);
    invoke("upsert_alarm", { alarm: { ...a, enabled: !a.enabled } });
  }));
  $("alarms").querySelectorAll("[data-del]").forEach((b) => (b.onclick = () => invoke("delete_alarm", { id: b.dataset.del })));
}
$("al-add").onclick = () => {
  invoke("upsert_alarm", { alarm: { id: "", time: $("al-time").value || "07:00", days: alarmDays, label: $("al-label").value.trim(), enabled: true, snooze_until: null } });
  $("al-label").value = "";
};

// ───────────── timers ─────────────
function renderTimers(now = new Date()) {
  const el = $("timers");
  const html = data.timers.map((t) => {
    const running = !!t.ends_at;
    const left = running ? t.ends_at - now.getTime() : t.remaining_ms ?? (t.done ? 0 : t.duration_ms);
    const frac = t.duration_ms ? Math.min(1, Math.max(0, 1 - left / t.duration_ms)) : 1;
    const color = t.done ? "var(--magenta)" : running ? "var(--cyan)" : "var(--amber)";
    return `<div class="item" style="color:${color}"><span class="bar"></span>
      <div class="main"><div class="big" style="color:${color}">${t.done ? "DONE" : fmtDur(left)}</div>
      <div class="s">${esc(t.label || "Timer")} · ${fmtDur(t.duration_ms)}${running ? "" : t.done ? "" : " · paused"}</div>
      <div class="meter"><i style="width:${(frac * 100).toFixed(1)}%"></i></div></div>
      <div class="acts"><button class="ibtn" data-tt="${t.id}">${running ? "❚❚" : "▶"}</button><button class="ibtn" data-tr="${t.id}">↺</button><button class="ibtn del" data-td="${t.id}">✕</button></div></div>`;
  }).join("") || `<div class="empty">No timers · pick a preset or set your own</div>`;
  if (el.dataset.html !== html) {
    el.innerHTML = html;
    el.dataset.html = html;
    el.querySelectorAll("[data-tt]").forEach((b) => (b.onclick = () => invoke("timer_toggle", { id: b.dataset.tt })));
    el.querySelectorAll("[data-tr]").forEach((b) => (b.onclick = () => invoke("timer_reset", { id: b.dataset.tr })));
    el.querySelectorAll("[data-td]").forEach((b) => (b.onclick = () => invoke("timer_delete", { id: b.dataset.td })));
  }
}
$("tm-presets").querySelectorAll("button").forEach((b) => (b.onclick = () => invoke("timer_add", { label: `${b.textContent}`, durationMs: +b.dataset.m * 60000 })));
$("tm-add").onclick = () => {
  const ms = (Number($("tm-min").value) * 60 + Number($("tm-sec").value)) * 1000;
  if (ms > 0) invoke("timer_add", { label: $("tm-label").value.trim(), durationMs: ms });
  $("tm-label").value = "";
};

// ───────────── notes list ─────────────
function renderNotes() {
  $("notes").innerHTML = data.notes.slice().sort((a, b) => b.created - a.created).map((n) => `<div class="item" style="color:${ACCENTS[n.color]?.c}">
      <span class="bar"></span>
      <div class="main"><div class="t">${esc(n.title || "Note")}${n.date ? ` <span class="dim">· 📌 ${esc(n.date)}</span>` : ""}</div>
      <div class="s">${esc((n.mode === "check" ? `${n.items.filter((i) => i.done).length}/${n.items.length} done` : n.text || "empty").slice(0, 70))}</div></div>
      <div class="acts">
        <button class="ibtn ${n.open ? "on" : ""}" data-open="${n.id}" title="Show / hide on screen">${n.open ? "◉" : "○"}</button>
        <button class="ibtn ${n.ghost ? "on" : ""}" data-ghost="${n.id}" title="Click-through (ghost)">👻</button>
        <button class="ibtn del" data-ndel="${n.id}" title="Delete">✕</button>
      </div></div>`).join("") || `<div class="empty">No sticky notes yet</div>`;
  $("notes").querySelectorAll("[data-open]").forEach((b) => (b.onclick = () => {
    const n = data.notes.find((x) => x.id === b.dataset.open);
    invoke("note_set_open", { id: n.id, open: !n.open });
  }));
  $("notes").querySelectorAll("[data-ghost]").forEach((b) => (b.onclick = () => {
    const n = data.notes.find((x) => x.id === b.dataset.ghost);
    invoke("note_update", { note: { ...n, ghost: !n.ghost } });
  }));
  $("notes").querySelectorAll("[data-ndel]").forEach((b) => (b.onclick = () => invoke("note_delete", { id: b.dataset.ndel })));
}
$("nt-new").onclick = () => invoke("note_new", { date: null });
$("nt-show").onclick = () => invoke("notes_show_all", { show: true });
$("nt-hide").onclick = () => invoke("notes_show_all", { show: false });
$("nt-unghost").onclick = () => invoke("notes_unghost_all");

// ───────────── settings ─────────────
function seg(id, val, apply) {
  const el = $(id);
  el.querySelectorAll("button").forEach((b) => {
    b.classList.toggle("on", b.dataset.v === String(val));
    b.onclick = () => apply(b.dataset.v);
  });
}
const save = (patch) => invoke("set_settings", { settings: { ...S(), ...patch } });
function renderSettings() {
  const s = S();
  seg("set-style", s.clock_style, (v) => save({ clock_style: v }));
  seg("set-24", s.hour24 ? 1 : 0, (v) => save({ hour24: v === "1" }));
  seg("set-sec", s.seconds ? 1 : 0, (v) => save({ seconds: v === "1" }));
  seg("set-date", s.date_fmt, (v) => save({ date_fmt: v }));
  seg("set-week", s.week_start, (v) => save({ week_start: Number(v) }));
  seg("set-wn", s.week_numbers ? 1 : 0, (v) => save({ week_numbers: v === "1" }));
  seg("set-sound", s.sound ? 1 : 0, (v) => save({ sound: v === "1" }));
  seg("set-auto", s.autostart ? 1 : 0, (v) => save({ autostart: v === "1" }));
  swatchRow($("set-accent"), s.accent, (k) => save({ accent: k }));
  $("wc-list").innerHTML = s.world.map((w, i) => `<div class="item" style="color:var(--cyan)"><span class="bar"></span>
      <div class="main"><div class="t">${esc(w.label || w.tz)}</div><div class="s">${esc(w.tz)}</div></div>
      <div class="acts"><button class="ibtn del" data-wdel="${i}">✕</button></div></div>`).join("");
  $("wc-list").querySelectorAll("[data-wdel]").forEach((b) => (b.onclick = () => save({ world: s.world.filter((_, i) => i !== +b.dataset.wdel) })));
}
$("wc-zone").innerHTML = COMMON_ZONES.map(([n, z]) => `<option value="${z}">${n} (${z})</option>`).join("");
$("wc-add").onclick = () => {
  const tz = $("wc-zone").value;
  const label = $("wc-label").value.trim() || COMMON_ZONES.find((z) => z[1] === tz)?.[0] || tz;
  save({ world: [...S().world, { label, tz }] });
  $("wc-label").value = "";
};
$("ics-import").onclick = async () => {
  const path = await window.__TAURI__.dialog.open({ multiple: false, filters: [{ name: "Calendar", extensions: ["ics"] }] });
  if (path) {
    const n = await invoke("import_ics", { path });
    alert(`Imported ${n} event${n === 1 ? "" : "s"}`);
  }
};
$("ics-export").onclick = async () => {
  const path = await window.__TAURI__.dialog.save({ defaultPath: "NeonRemember.ics", filters: [{ name: "Calendar", extensions: ["ics"] }] });
  if (path) {
    const n = await invoke("export_ics", { path });
    alert(`Exported ${n} event${n === 1 ? "" : "s"}`);
  }
};
$("quit").onclick = () => invoke("quit");

// ───────────── boot ─────────────
function renderAll() {
  renderCalendar();
  renderAgenda();
  renderAlarmDays();
  renderAlarms();
  renderTimers();
  renderNotes();
  renderSettings();
}
applyAccent(S().accent);
document.body.classList.toggle("no-sec", !S().seconds);
setMode(expanded);
tick(true);
setInterval(tick, 250);


// ───────────── strip: fit to width ─────────────
// Windows' "Text size" setting enlarges text but not the 104 px strip, so labels used to spill
// past its edge. Measure the text scale and zoom the strip's contents just enough to fit.
(function stripFit() {
  const strip = $("strip");
  const fit = document.createElement("div");
  fit.className = "s-fit";
  while (strip.firstChild) fit.appendChild(strip.firstChild);
  strip.appendChild(fit);
  const DESIGN_W = 104;
  const textScale = () => {
    const p = document.createElement("span");
    p.style.cssText = "position:absolute;visibility:hidden;font-size:100px;line-height:1;white-space:nowrap";
    p.textContent = "M";
    document.body.appendChild(p);
    const s = p.getBoundingClientRect().height / 100;
    p.remove();
    return Math.max(1, s);
  };
  const apply = () => {
    if (strip.classList.contains("hidden")) return;
    let z = Math.min(1, innerWidth / DESIGN_W / textScale());
    fit.style.zoom = z;
    for (let i = 0; i < 3; i++) {
      const last = fit.lastElementChild, room = strip.clientHeight - 18;
      const need = last ? last.getBoundingClientRect().bottom - fit.getBoundingClientRect().top : 0;
      if (need <= room || need <= 0) break;
      z = z * room / need;
      fit.style.zoom = z;
    }
  };
  window.addEventListener("resize", apply);
  new MutationObserver(apply).observe(strip, { attributes: true, attributeFilter: ["class"] });
  apply();
  setTimeout(apply, 300);
})();
