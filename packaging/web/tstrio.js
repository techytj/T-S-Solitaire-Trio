// The browser side of src/web.rs: local time, randomness and saved progress.
let restFor = 0; // the game has nothing moving: how long the next frame can wait (ms)

// The other side of src/work.rs: slow jobs go to a worker (worker.js), so the screen
// never freezes. If it can't start, the game does them itself.
const work = {
  worker: null, broken: !window.Worker, next: 1, jobs: new Map(), // id -> null, or the answer
  open() {
    if (this.worker || this.broken) return;
    try {
      this.worker = new Worker("worker.js");
      this.worker.onmessage = (e) => { if (this.jobs.has(e.data.id)) this.jobs.set(e.data.id, e.data.out || "failed"); };
      this.worker.onerror = () => this.fail();
    } catch (e) { this.fail(); }
  },
  fail() {
    this.broken = true;
    if (this.worker) this.worker.terminate();
    this.worker = null;
    for (const id of this.jobs.keys()) if (this.jobs.get(id) === null) this.jobs.set(id, "failed");
  },
  start(job) {
    this.open();
    if (this.broken) return -1;
    const id = this.next++;
    this.jobs.set(id, null);
    this.worker.postMessage({ id, job }, [job.buffer]);
    setTimeout(() => { if (this.jobs.get(id) === null) this.fail(); }, 20000);
    return id;
  },
  len(id) {
    const out = this.jobs.get(id);
    if (out === null) return -1;
    if (!out || out === "failed") { this.jobs.delete(id); return -2; }
    return out.length;
  },
  take(id) { const out = this.jobs.get(id); this.jobs.delete(id); return out; },
};
miniquad_add_plugin({
  name: "tstrio",
  version: 1,
  register_plugin: function (importObject) {
    const enc = new TextEncoder(), dec = new TextDecoder();
    const bytes = (ptr, len) => new Uint8Array(wasm_memory.buffer, ptr, len);
    const str = (ptr, len) => dec.decode(bytes(ptr, len));
    const get = (k) => { try { return localStorage.getItem(k); } catch (e) { return null; } };
    let pending = null; // the encoded value between store_len and store_read

    importObject.env.tstrio_tz_offset = (secs) => -new Date(secs * 1000).getTimezoneOffset();
    importObject.env.tstrio_random = () => crypto.getRandomValues(new Uint32Array(1))[0] / 4294967296;
    // without this, F11 or the menu would throw and stop the game where it's missing
    const canvas = HTMLCanvasElement.prototype, canFull = !!canvas.requestFullscreen;
    if (!canFull) canvas.requestFullscreen = () => {};
    if (!document.exitFullscreen) document.exitFullscreen = () => {};
    const standalone = navigator.standalone || matchMedia("(display-mode: standalone), (display-mode: fullscreen)").matches;
    importObject.env.tstrio_can_fullscreen = () => (canFull && !standalone ? 1 : 0);
    importObject.env.tstrio_can_install = () => (window.tstrioInstall && tstrioInstall.can() ? 1 : 0);
    importObject.env.tstrio_install = () => { if (window.tstrioInstall) tstrioInstall.install(); };
    importObject.env.tstrio_rest = (ms) => { restFor = ms; };
    importObject.env.tstrio_work_start = (ptr, len) => work.start(bytes(ptr, len).slice());
    importObject.env.tstrio_work_len = (id) => work.len(id);
    importObject.env.tstrio_work_take = (id, dst) => { const b = work.take(id); if (b) bytes(dst, b.length).set(b); };
    importObject.env.tstrio_store_len = (kp, kl) => {
      const v = get(str(kp, kl));
      if (v === null) { pending = null; return -1; }
      pending = enc.encode(v);
      return pending.length;
    };
    importObject.env.tstrio_store_read = (kp, kl, dst) => {
      if (pending) bytes(dst, pending.length).set(pending);
      pending = null;
    };
    importObject.env.tstrio_store_write = (kp, kl, vp, vl) => {
      if (tstrioBackup.restoring) return; // the page is about to start again with other progress
      const k = str(kp, kl);
      try { localStorage.setItem(k, str(vp, vl)); } catch (e) { console.warn("Couldn't save progress", e); }
      tstrioBackup.changed(k);
    };
    importObject.env.tstrio_can_restore = () => (tstrioBackup.on() ? 1 : 0);
    importObject.env.tstrio_restore = () => tstrioBackup.choose();
  },
});

// Turning an iPad: Safari can settle the page's new size after its only resize
// event, so the size is checked before every frame, and taps are always matched to
// the picture that's on screen.
{
  const drawFrame = animation;
  const held = new Map(); // fingers on the table: id -> where it was last seen
  // Let go of a finger off the top of the screen: a held card goes back, nothing is tapped
  const lift = (id) => {
    const at = held.get(id);
    if (!at || !held.delete(id) || !wasm_exports) return;
    wasm_exports.touch(SAPP_EVENTTYPE_TOUCHES_MOVED, id, at.x, -10000);
    wasm_exports.touch(SAPP_EVENTTYPE_TOUCHES_ENDED, id, at.x, -10000);
  };
  let resting = 0;
  const wake = () => { restFor = 0; if (resting) { clearTimeout(resting); resting = 0; requestAnimationFrame(animation); } };
  for (const type of ["pointerdown", "pointermove", "mousemove", "touchstart", "touchmove", "touchend", "wheel", "keydown", "keyup", "resize", "focus", "pageshow"])
    window.addEventListener(type, wake, { capture: true, passive: true });
  document.addEventListener("visibilitychange", wake);
  animation = function () {
    if (restFor > 0) {
      const ms = restFor;
      restFor = 0;
      resting = setTimeout(() => { resting = 0; requestAnimationFrame(animation); }, ms);
      return;
    }
    if (window.scrollX || window.scrollY) window.scrollTo(0, 0); // Safari can leave the page shifted
    const w = Math.floor(canvas.clientWidth * dpi_scale()), h = Math.floor(canvas.clientHeight * dpi_scale());
    if (w > 0 && h > 0 && (canvas.width !== w || canvas.height !== h)) resize(canvas, wasm_exports.resize);
    drawFrame();
  };
  mouse_relative_position = function (clientX, clientY) {
    const r = canvas.getBoundingClientRect();
    return { x: (clientX - r.left) * canvas.width / (r.width || 1), y: (clientY - r.top) * canvas.height / (r.height || 1) };
  };
  const seen = (e) => { for (const t of e.changedTouches) held.set(t.identifier, mouse_relative_position(t.clientX, t.clientY)); };
  // (on the window, so these run before the game's own handlers on the canvas)
  const first = (type, f) => window.addEventListener(type, (e) => { if (e.target === canvas) f(e); }, { capture: true, passive: true });
  first("touchstart", (e) => {
    // a finger whose lift was never reported would otherwise stay down for good
    const down = new Set(Array.from(e.touches, (t) => t.identifier));
    for (const [id, at] of held) {
      if (down.has(id)) continue;
      held.delete(id);
      wasm_exports.touch(SAPP_EVENTTYPE_TOUCHES_CANCELED, id, at.x, at.y);
    }
    seen(e);
  });
  first("touchmove", seen);
  first("touchend", (e) => { for (const t of e.changedTouches) held.delete(t.identifier); });
  first("touchcancel", (e) => { e.stopPropagation(); for (const t of e.changedTouches) lift(t.identifier); });
  // the table is laid out afresh, so whatever a finger was holding has moved
  matchMedia("(orientation: portrait)").addEventListener("change", () => { for (const id of [...held.keys()]) lift(id); });
}
