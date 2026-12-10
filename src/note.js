import { invoke, listen, $, esc, ACCENTS, COLOR_KEYS } from "./common.js";

const id = new URLSearchParams(location.search).get("id");
const win = window.__TAURI__.window.getCurrentWindow();
let note = (await invoke("get_data")).notes.find((n) => n.id === id);
let saveTimer = null;

function paint() {
  if (!note) return;
  const a = ACCENTS[note.color] || ACCENTS.amber;
  const el = $("note");
  el.style.setProperty("--nc", a.c);
  el.style.setProperty("--nglow", a.glow);
  document.body.classList.toggle("collapsed", note.collapsed);
  document.body.classList.toggle("ghost", note.ghost);
  $("b-collapse").textContent = note.collapsed ? "▸" : "▾";
  $("b-mode").classList.toggle("on", note.mode === "check");
  $("b-pin").classList.toggle("on", !!note.date);
  $("b-ghost").classList.toggle("on", note.ghost);
  if (document.activeElement !== $("title")) $("title").value = note.title;
  $("text").classList.toggle("hidden", note.mode === "check");
  $("check").classList.toggle("hidden", note.mode !== "check");
  if (document.activeElement !== $("text")) $("text").value = note.text;
  $("date-chip").classList.toggle("hidden", !note.date);
  $("date-chip").textContent = note.date ? `📌 ${note.date}` : "";
  renderItems();
}

function renderItems() {
  if (note.mode !== "check") return;
  if ($("items").contains(document.activeElement)) return; // don't clobber typing
  $("items").innerHTML = note.items
    .map((it, i) => `<div class="ci ${it.done ? "done" : ""}"><span class="box" data-i="${i}">${it.done ? "✓" : ""}</span><span class="txt" contenteditable="true" data-t="${i}">${esc(it.t)}</span><button class="rm" data-rm="${i}">✕</button></div>`)
    .join("");
  $("items").querySelectorAll("[data-i]").forEach((b) => (b.onclick = () => { note.items[+b.dataset.i].done = !note.items[+b.dataset.i].done; push(true); }));
  $("items").querySelectorAll("[data-rm]").forEach((b) => (b.onclick = () => { note.items.splice(+b.dataset.rm, 1); push(true); }));
  $("items").querySelectorAll("[data-t]").forEach((t) => {
    t.oninput = () => { note.items[+t.dataset.t].t = t.textContent; push(); };
    t.onkeydown = (e) => { if (e.key === "Enter") { e.preventDefault(); $("new-item").focus(); } };
  });
}

/** Send to Rust (debounced while typing). */
function push(now = false) {
  clearTimeout(saveTimer);
  const send = () => invoke("note_update", { note });
  if (now) { send(); paint(); } else saveTimer = setTimeout(send, 350);
}

$("title").oninput = () => { note.title = $("title").value; push(); };
$("text").oninput = () => { note.text = $("text").value; push(); };
$("new-item").onkeydown = (e) => {
  if (e.key === "Enter" && $("new-item").value.trim()) {
    note.items.push({ t: $("new-item").value.trim(), done: false });
    $("new-item").value = "";
    push(true);
  }
};
$("b-mode").onclick = () => {
  if (note.mode === "text") {
    // turn existing lines into checklist items the first time
    if (!note.items.length && note.text.trim()) note.items = note.text.split("\n").map((l) => l.replace(/^\s*[-*•]\s*/, "").trim()).filter(Boolean).map((t) => ({ t, done: false }));
    note.mode = "check";
  } else {
    note.mode = "text";
  }
  push(true);
};
$("b-collapse").onclick = () => { note.collapsed = !note.collapsed; push(true); };
$("b-ghost").onclick = () => { note.ghost = true; push(true); };
$("b-close").onclick = () => invoke("note_set_open", { id, open: false });
$("b-color").onclick = () => {
  $("colors").classList.toggle("hidden");
  $("pinrow").classList.add("hidden");
};
$("colors").innerHTML = COLOR_KEYS.map((k) => `<button data-k="${k}" style="--c:${ACCENTS[k].c}" title="${k}"></button>`).join("");
$("colors").querySelectorAll("button").forEach((b) => (b.onclick = () => { note.color = b.dataset.k; $("colors").classList.add("hidden"); push(true); }));
$("b-pin").onclick = () => {
  $("pinrow").classList.toggle("hidden");
  $("colors").classList.add("hidden");
  $("pin-date").value = note.date || new Date().toISOString().slice(0, 10);
};
$("pin-date").onchange = () => { note.date = $("pin-date").value || null; push(true); };
$("pin-clear").onclick = () => { note.date = null; $("pinrow").classList.add("hidden"); push(true); };
$("resize").onmousedown = (e) => { e.preventDefault(); win.startResizeDragging("SouthEast"); };

listen("data", (e) => {
  const n = e.payload.notes.find((x) => x.id === id);
  if (!n) return win.close();
  // keep local text while the user is typing in this window
  const typing = document.activeElement && ["title", "text", "new-item"].includes(document.activeElement.id);
  note = typing ? { ...n, title: note.title, text: note.text } : n;
  paint();
});

paint();
if (!note.text && note.mode === "text") $("text").focus();
