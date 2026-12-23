// The browser side of src/web.rs: local time, randomness and saved progress.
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
      try { localStorage.setItem(str(kp, kl), str(vp, vl)); } catch (e) { console.warn("Couldn't save progress", e); }
    };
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
  animation = function () {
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
