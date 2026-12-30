// A copy of this device's progress on the game's own server (serve.py --saves). Deleting
// the app from the Home Screen erases everything it kept, so a copy has to live elsewhere:
// a fresh app asks whether to bring one back. On any other server none of this shows.
window.tstrioBackup = (() => {
  const MINE = /^tstrio\.(progress(-[23])?|player)$/;
  const get = k => { try { return localStorage.getItem(k); } catch (e) { return null; } };
  const set = (k, v) => { try { localStorage.setItem(k, v); } catch (e) {} };
  const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text) e.textContent = text; return e; };
  const ua = navigator.userAgent;
  const kind = /iPhone/.test(ua) ? "iPhone" : /iPad/.test(ua) || (/Mac/.test(ua) && navigator.maxTouchPoints > 1) ? "iPad"
    : /Android/.test(ua) ? (/Mobile/.test(ua) ? "Android phone" : "Android tablet") : /Windows/.test(ua) ? "Windows PC" : /Mac/.test(ua) ? "Mac" : "Computer";
  const app = navigator.standalone || matchMedia("(display-mode: standalone), (display-mode: fullscreen)").matches;
  const api = { restoring: false };
  let there = false, timer = 0, sent = "", busy = false;

  // known only to this device: nobody else can replace its copy
  const id = () => {
    let v = get("tstrio.device");
    if (!/^[0-9a-f]{32}$/.test(v || "")) {
      v = [...crypto.getRandomValues(new Uint8Array(16))].map(b => b.toString(16).padStart(2, "0")).join("");
      set("tstrio.device", v);
    }
    return v;
  };
  const files = () => {
    const out = {};
    try { for (let i = 0; i < localStorage.length; i++) { const k = localStorage.key(i); if (MINE.test(k)) out[k] = localStorage.getItem(k); } } catch (e) {}
    return out;
  };
  const played = data => Object.entries(data).some(([k, v]) => {
    try { const p = JSON.parse(v); return p.xp > 0 || Object.values(p.stats || {}).some(s => s.won > 0); } catch (e) { return false; }
  });
  async function list() {
    const stop = new AbortController(), t = setTimeout(() => stop.abort(), 5000);
    try {
      const r = await fetch("saves", { signal: stop.signal, cache: "no-store" });
      const v = r.ok && /json/.test(r.headers.get("Content-Type") || "") ? await r.json() : null;
      there = Array.isArray(v);
      return there ? v : [];
    } catch (e) { return []; } finally { clearTimeout(t); }
  }
  async function send(leaving) {
    clearTimeout(timer); timer = 0;
    if (!there || api.restoring || busy) return;
    const data = files(), body = JSON.stringify({ device: kind + (app ? "" : " browser"), data });
    if (body === sent || !played(data)) return;
    busy = true;
    try {
      // (a page being closed can still send a small one)
      const r = await fetch("saves/" + id(), { method: "PUT", body, headers: { "Content-Type": "application/json" }, keepalive: !!leaving && body.length < 60000 });
      if (r.ok) { sent = body; set("tstrio.copy", (await r.json()).name); }
    } catch (e) { /* away from home: the next change tries again */ } finally { busy = false; }
  }
  api.on = () => there;
  api.changed = k => { if (MINE.test(k) && !timer) timer = setTimeout(send, 4000); };
  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "hidden") send(true);
    else if (!there) list().then(() => send()); // back home again
  });

  const when = at => {
    const d = new Date(at * 1000), days = Math.round((new Date().setHours(0, 0, 0, 0) - new Date(at * 1000).setHours(0, 0, 0, 0)) / 864e5);
    return days <= 0 ? "today at " + d.toLocaleTimeString([], { hour: "numeric", minute: "2-digit" }) : days === 1 ? "yesterday" : d.toLocaleDateString([], { month: "short", day: "numeric" });
  };
  const num = n => Number(n).toLocaleString();
  const ICON = '<svg viewBox="0 0 24 24"><path d="M4 12a8 8 0 1 0 2.6-5.9M4 4v4.5h4.5M12 8v4l3 2"/></svg>';

  async function restore(name, tell) {
    try {
      const r = await fetch("saves/" + name, { cache: "no-store" });
      const data = r.ok ? await r.json() : null;
      if (!data || !played(data)) throw new Error("no copy");
      api.restoring = true;
      for (const k of Object.keys(files())) localStorage.removeItem(k);
      for (const [k, v] of Object.entries(data)) if (MINE.test(k)) localStorage.setItem(k, v);
      location.reload();
    } catch (e) {
      if (api.restoring) return location.reload();
      tell("That didn't work. Check that you're on your home network, then try again.");
    }
  }
  function sheet(saves, fresh) {
    if (document.querySelector(".ts-back")) return;
    const back = el("div", "ts-back"), s = el("div", "ts-sheet");
    const close = () => { back.classList.remove("in"); setTimeout(() => back.remove(), 300); };
    const title = fresh ? "Welcome back?" : "Restore progress", here = get("tstrio.copy");
    s.setAttribute("role", "dialog"); s.setAttribute("aria-label", title);
    const say = el("p", "", !saves.length ? "There are no copies yet. One is made after your first win."
      : fresh ? "Pick up where you left off. Everyone's levels, victories and games in progress come back."
      : "This replaces everything on this device, for every player.");
    s.append(el("h2", "", title), say);
    const all = el("div", "ts-saves");
    for (const v of saves.slice(0, 6)) {
      const b = el("button", "ts-save"), i = el("i"), words = el("span");
      i.innerHTML = ICON;
      const who = v.players.map(p => p.name).join(", ");
      const wins = v.players.reduce((n, p) => n + p.wins, 0), xp = v.players.reduce((n, p) => n + p.xp, 0);
      words.append(el("b", "", who), el("span", "", `${num(wins)} wins \u00b7 ${num(xp)} XP`), el("span", "", `${v.device}${v.name === here ? " (this one)" : ""} \u00b7 ${when(v.at)}`));
      b.append(i, words);
      let sure = fresh;
      b.onclick = () => {
        if (!sure) { sure = true; words.firstChild.textContent = "Tap again to restore " + who; return; }
        say.textContent = "Restoring\u2026"; restore(v.name, t => { say.textContent = t; });
      };
      all.append(b);
    }
    const no = el("button", "ts-plain", fresh ? "Start fresh" : "Close");
    no.onclick = close; back.onclick = e => { if (e.target === back && !fresh) close(); };
    if (saves.length) s.append(all);
    s.append(no); back.append(s); document.body.append(back);
    requestAnimationFrame(() => requestAnimationFrame(() => back.classList.add("in")));
  }
  // the game is on screen: offer a copy to an app with nothing in it, else make one
  api.welcome = async () => {
    const saves = await list();
    if (!there) return;
    if (played(files())) send(); else if (saves.length) sheet(saves, true);
  };
  api.choose = async () => { await send(); sheet(await list(), false); };
  return api;
})();
