// The Install card. Android: one tap. iPhone and iPad, where a page can't install
// itself: the steps. Windows, Mac and Linux: the version made for that system.
// Also says when the game is saved for offline play.
(function () {
  const store = { get: k => { try { return localStorage.getItem(k); } catch (e) { return null; } }, set: (k, v) => { try { localStorage.setItem(k, v); } catch (e) {} } };
  const ua = navigator.userAgent;
  const apple = /iPad|iPhone|iPod/.test(ua) || (navigator.platform === "MacIntel" && navigator.maxTouchPoints > 1);
  const android = /Android/.test(ua);
  const installed = navigator.standalone || matchMedia("(display-mode: standalone), (display-mode: fullscreen)").matches;
  const device = /iPad/.test(ua) || (apple && !/iPhone|iPod/.test(ua)) ? "iPad" : apple ? "iPhone" : android ? "phone" : "computer";
  // the desktop versions, from this version's release (PCs with an ARM chip on Linux have none)
  const RELEASE = "https://github.com/techytj/T-S-Solitaire-Trio/releases/download/v@VERSION@/";
  const os = apple || android || /CrOS/.test(ua) ? null : /Windows/.test(ua) ? "Windows" : /Macintosh/.test(ua) ? "Mac"
    : /Linux/.test(ua) && !/aarch64|armv/.test(ua) ? "Linux" : null;
  const LINUX = [
    [/Ubuntu|Debian|Mint/i, "Ubuntu, Debian or Mint", "tstrio_@VERSION@_amd64.deb"],
    [/Fedora/i, "Fedora", "tstrio-@VERSION@-1.x86_64.rpm"],
    [/Arch|Manjaro/i, "Arch", "tstrio-@VERSION@-1-x86_64.pkg.tar.zst"],
    [/./, "Any other Linux (AppImage)", "tstrio-@VERSION@-x86_64.AppImage"],
  ];
  const saved = "serviceWorker" in navigator ? navigator.serviceWorker.ready : new Promise(() => {});
  let offer = null, done = false;

  const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text) e.textContent = text; return e; };
  const share = '<svg viewBox="0 0 24 24"><path d="M12 3v12M8 6.5 12 3l4 3.5M7 10H5.5v10.5h13V10H17"/></svg>';
  const plus = '<svg viewBox="0 0 24 24"><rect x="4" y="4" width="16" height="16" rx="4"/><path d="M12 8.5v7M8.5 12h7"/></svg>';
  const dots = '<svg viewBox="0 0 24 24"><path d="M12 5.5v.01M12 12v.01M12 18.5v.01"/></svg>';
  const down = '<svg viewBox="0 0 24 24"><path d="M12 4v11M7.5 11 12 15.5 16.5 11M5 19.5h14"/></svg>';
  const play = '<svg viewBox="0 0 24 24"><path d="M8 5.5v13l10-6.5z"/></svg>';

  let card = null;
  function closeCard() { if (card) { const c = card; card = null; c.classList.remove("in"); setTimeout(() => c.remove(), 350); } }
  function showCard(title, text, button, act, keep) {
    closeCard();
    const c = card = el("div", "ts-card");
    const img = el("img"); img.src = "icon-192.png"; img.alt = "";
    const words = el("div", "ts-words"); words.append(el("b", "", title), el("span", "", text));
    c.append(img, words);
    if (button) { const b = el("button", "ts-gold", button); b.onclick = act; c.append(b); }
    const x = el("button", "ts-x", "\u00d7"); x.setAttribute("aria-label", "Close");
    x.onclick = () => { if (button) store.set("tstrio.install-later", "1"); closeCard(); };
    c.append(x); document.body.append(c);
    requestAnimationFrame(() => requestAnimationFrame(() => c.classList.add("in")));
    setTimeout(() => { if (card === c) closeCard(); }, keep);
  }

  function showSteps(title, intro, steps, note, link, choices) {
    closeCard();
    const back = el("div", "ts-back"), s = el("div", "ts-sheet");
    const close = () => { back.classList.remove("in"); setTimeout(() => back.remove(), 300); };
    s.setAttribute("role", "dialog"); s.setAttribute("aria-label", title);
    s.append(el("h2", "", title), el("p", "", intro));
    if (steps.length) {
      const ol = el("ol");
      for (const [icon, text] of steps) { const li = el("li"), i = el("i"); i.innerHTML = icon; li.append(i, el("span", "", text)); ol.append(li); }
      s.append(ol);
    }
    for (const [i, [name, act]] of (choices || []).entries()) {
      const c = el("button", i ? "ts-plain" : "ts-gold", name);
      c.onclick = () => { close(); act(); };
      s.append(c);
    }
    if (note) s.append(el("p", "ts-note", note));
    if (link) { const a = el("a", "ts-gold", "Open the secure address"); a.href = link; s.append(a); }
    const b = el("button", link || choices ? "ts-plain" : "ts-gold", link || choices ? "Not now" : "Got it");
    b.onclick = close; back.onclick = e => { if (e.target === back) close(); };
    s.append(b); back.append(s); document.body.append(back);
    requestAnimationFrame(() => requestAnimationFrame(() => back.classList.add("in")));
  }

  function download(file) {
    const a = el("a"); a.href = RELEASE + file; a.rel = "noopener";
    document.body.append(a); a.click(); a.remove();
  }
  const own = "The app keeps its own progress, separate from this page.";
  function desktop() {
    closeCard();
    if (os === "Windows") {
      download("TS-Solitaire-Trio-Setup-@VERSION@.exe");
      showSteps("Downloading for Windows", "The installer is on its way to your Downloads folder.", [
        [down, "Open TS-Solitaire-Trio-Setup-@VERSION@.exe when it finishes."],
        [play, "If Windows shows a warning, click More info, then Run anyway."],
      ], own);
    } else if (os === "Mac") {
      download("TS-Solitaire-Trio-@VERSION@-macOS.dmg");
      showSteps("Downloading for Mac", "Works on Apple Silicon and Intel, macOS 11 or newer.", [
        [down, "Open the downloaded file and drag the game onto Applications."],
        [play, "Open it. If your Mac blocks it, click Done."],
        [plus, "Then go to System Settings > Privacy & Security and click Open Anyway. You only do this once."],
      ], own);
    } else {
      const mine = LINUX.find(l => l[0].test(ua));
      const list = [mine, ...LINUX.filter(l => l !== mine)];
      showSteps("Install on Linux", "Pick your system to download its version.", [], own, null, list.map(([, name, file]) => [name, () => {
        download(file);
        showSteps("Downloading", file, [
          [down, file.endsWith("AppImage") ? "When it finishes, allow the file to run (Properties > Permissions)." : "When it finishes, open it with your software installer."],
          [play, file.endsWith("AppImage") ? "Double-click it to play. There's nothing to install." : "Start the game from your apps menu."],
        ], own);
      }]));
    }
  }

  async function install() {
    if (os) return desktop();
    if (!window.isSecureContext) {
      // only the secure address can keep a copy on the device
      let url = null;
      try { url = (await (await fetch("secure.json")).json()).url; } catch (e) {}
      showSteps("One step first", "To play without a connection, the game has to be installed from a secure (https) address.", [],
        "Progress made at this address stays here and won't move across.", url);
      return;
    }
    if (offer && !apple) {
      const o = offer; offer = null; closeCard();
      try { await o.prompt(); } catch (e) { offer = o; return; }
      const { outcome } = await o.userChoice;
      if (outcome !== "accepted") store.set("tstrio.install-later", "1");
      return;
    }
    if (apple) {
      showSteps("Install on your " + device, "It gets its own icon, fills the screen and plays without a connection.", [
        [share, "Tap Share in the browser's bar. It may be behind the \u2022\u2022\u2022 button."],
        [plus, "Choose Add to Home Screen, then Add. Leave Open as Web App on if you see it."],
        [play, "Open the game from its new icon while you're still connected, and wait for \u201cReady to play offline\u201d."],
      ], store.get("tstrio.progress") ? (tstrioBackup.on() ? "When it opens, tap Restore to bring your progress along." : "The icon keeps its own progress, so it starts fresh.") : "Always play from the icon: it keeps its own progress.");
    } else {
      showSteps("Install the game", "It gets its own icon and plays without a connection.", [
        [dots, "Open the browser's menu."],
        [plus, "Choose Install app or Add to Home screen."],
        [play, "Open the game from its new icon."],
      ], "If it's already installed, open it from its icon.");
    }
  }

  const can = () => !installed && !done && (!!offer || apple || android || !!os);
  window.tstrioInstall = { can, install };

  function suggest() {
    if (can() && !card && !store.get("tstrio.install-later"))
      showCard(os ? "Get the " + os + " app" : "Install the game", os ? "Made for your computer" : "Plays offline", apple ? "How" : "Install", install, 25000);
  }
  addEventListener("beforeinstallprompt", e => { e.preventDefault(); offer = e; if (window.tstrioReady) suggest(); });
  addEventListener("appinstalled", () => {
    done = true; offer = null;
    showCard("Installing", "Saving the game to this device\u2026", null, null, 60000);
    saved.then(() => showCard("Ready to play offline", "Open it from its new icon", null, null, 9000));
  });
  // called once the game is on screen
  window.tstrioShown = () => {
    window.tstrioReady = true;
    setTimeout(suggest, 6000);
    if (installed && !store.get("tstrio.offline-told")) saved.then(() => {
      store.set("tstrio.offline-told", "1");
      showCard("Ready to play offline", "The game is saved on this device", null, null, 9000);
    });
  };
})();
