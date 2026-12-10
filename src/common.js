// Shared helpers for NeonRemember windows.
export const { invoke } = window.__TAURI__.core;
export const { listen } = window.__TAURI__.event;
export const $ = (id) => document.getElementById(id);
export const esc = (s) => String(s ?? "").replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);

export const ACCENTS = {
  cyan: { c: "#00f0ff", glow: "rgba(0,240,255,.55)", dim: "#00a9b4" },
  magenta: { c: "#ff2bd6", glow: "rgba(255,43,214,.55)", dim: "#b31d96" },
  amber: { c: "#ffb020", glow: "rgba(255,176,32,.55)", dim: "#b37a12" },
  green: { c: "#3dff8f", glow: "rgba(61,255,143,.5)", dim: "#22a85b" },
  violet: { c: "#a77bff", glow: "rgba(167,123,255,.55)", dim: "#6f4fc0" },
};
export const COLOR_KEYS = Object.keys(ACCENTS);

/** Re-skin theme.css's cyan to the chosen accent (whole window). */
export function applyAccent(key, el = document.documentElement) {
  const a = ACCENTS[key] || ACCENTS.cyan;
  el.style.setProperty("--cyan", a.c);
  el.style.setProperty("--cyan-glow", a.glow);
  el.style.setProperty("--cyan-dim", a.dim);
}

export const pad = (n) => String(n).padStart(2, "0");
export const ymd = (d) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
export const parseYmd = (s) => {
  const [y, m, d] = s.split("-").map(Number);
  return new Date(y, m - 1, d);
};

/** Does the event occur on local date `d`? (mirrors data.rs occurs_on) */
export function occursOn(e, d) {
  const s = parseYmd(e.date);
  const day = new Date(d.getFullYear(), d.getMonth(), d.getDate());
  if (day < s) return false;
  switch (e.repeat) {
    case "daily": return true;
    case "weekly": return day.getDay() === s.getDay();
    case "monthly": return day.getDate() === s.getDate();
    case "yearly": return day.getDate() === s.getDate() && day.getMonth() === s.getMonth();
    default: return ymd(day) === e.date;
  }
}

export function fmtTime(date, s, { seconds = s.seconds, tz } = {}) {
  const o = { hour: "2-digit", minute: "2-digit", hour12: !s.hour24 };
  if (seconds) o.second = "2-digit";
  if (tz) o.timeZone = tz;
  return new Intl.DateTimeFormat(undefined, o).format(date);
}

/** Time parts for the big clocks (optionally in another zone). */
export function timeParts(date, s, tz) {
  const f = new Intl.DateTimeFormat("en-GB", { hour: "2-digit", minute: "2-digit", second: "2-digit", hour12: !s.hour24, timeZone: tz });
  const p = Object.fromEntries(f.formatToParts(date).map((x) => [x.type, x.value]));
  return { h: pad(p.hour === "24" ? 0 : p.hour), m: p.minute, s: p.second, ap: (p.dayPeriod || "").toUpperCase() };
}

export function fmtDate(date, s, style = "long") {
  const d = pad(date.getDate()), m = pad(date.getMonth() + 1), y = date.getFullYear();
  if (style === "short") {
    return s.date_fmt === "mdy" ? `${m}/${d}/${y}` : s.date_fmt === "ymd" ? `${y}-${m}-${d}` : `${d}.${m}.${y}`;
  }
  const mon = date.toLocaleString(undefined, { month: "short" }).toUpperCase();
  return s.date_fmt === "mdy" ? `${mon} ${date.getDate()}, ${y}` : s.date_fmt === "ymd" ? `${y} ${mon} ${d}` : `${date.getDate()} ${mon} ${y}`;
}

export const weekday = (date, len = "short") => date.toLocaleString(undefined, { weekday: len }).toUpperCase();

export function fmtDur(ms) {
  ms = Math.max(0, ms);
  const t = Math.ceil(ms / 1000), h = Math.floor(t / 3600), m = Math.floor((t % 3600) / 60), s = t % 60;
  return h ? `${h}:${pad(m)}:${pad(s)}` : `${pad(m)}:${pad(s)}`;
}

/** ISO week number */
export function isoWeek(d) {
  const t = new Date(Date.UTC(d.getFullYear(), d.getMonth(), d.getDate()));
  const day = t.getUTCDay() || 7;
  t.setUTCDate(t.getUTCDate() + 4 - day);
  const y0 = new Date(Date.UTC(t.getUTCFullYear(), 0, 1));
  return Math.ceil(((t - y0) / 86400000 + 1) / 7);
}

/** Next thing coming up (event/alarm/timer) for the strip. */
export function nextUp(data, now = new Date()) {
  const cands = [];
  for (const t of data.timers) if (t.ends_at) cands.push({ at: t.ends_at, kind: "timer", label: t.label || "Timer" });
  for (const a of data.alarms) {
    if (!a.enabled) continue;
    const [hh, mm] = a.time.split(":").map(Number);
    for (let i = 0; i < 8; i++) {
      const d = new Date(now.getFullYear(), now.getMonth(), now.getDate() + i, hh, mm);
      if (d <= now) continue;
      if (a.days.length && !a.days.includes(d.getDay())) continue;
      cands.push({ at: d.getTime(), kind: "alarm", label: a.label || "Alarm" });
      break;
    }
  }
  for (const e of data.events) {
    for (let i = 0; i < 32; i++) {
      const day = new Date(now.getFullYear(), now.getMonth(), now.getDate() + i);
      if (!occursOn(e, day)) continue;
      if (!e.time) {
        // all-day: today or the next day it occurs
        cands.push({ at: day.getTime(), kind: "event", label: e.title || "Event", allDay: true });
        break;
      }
      const [hh, mm] = e.time.split(":").map(Number);
      const d = new Date(day.getFullYear(), day.getMonth(), day.getDate(), hh, mm);
      if (d > now) {
        cands.push({ at: d.getTime(), kind: "event", label: e.title || "Event", allDay: false });
        break;
      }
    }
  }
  cands.sort((a, b) => a.at - b.at);
  return cands[0] || null;
}

export const COMMON_ZONES = [
  ["London", "Europe/London"], ["Paris", "Europe/Paris"], ["Berlin", "Europe/Berlin"], ["Istanbul", "Europe/Istanbul"],
  ["Dubai", "Asia/Dubai"], ["Tehran", "Asia/Tehran"], ["Mumbai", "Asia/Kolkata"], ["Singapore", "Asia/Singapore"],
  ["Shanghai", "Asia/Shanghai"], ["Tokyo", "Asia/Tokyo"], ["Seoul", "Asia/Seoul"], ["Sydney", "Australia/Sydney"],
  ["Auckland", "Pacific/Auckland"], ["Honolulu", "Pacific/Honolulu"], ["Los Angeles", "America/Los_Angeles"],
  ["Denver", "America/Denver"], ["Chicago", "America/Chicago"], ["New York", "America/New_York"], ["Toronto", "America/Toronto"],
  ["São Paulo", "America/Sao_Paulo"], ["UTC", "UTC"],
];
