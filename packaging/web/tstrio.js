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
