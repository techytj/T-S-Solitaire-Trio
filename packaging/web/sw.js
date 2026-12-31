// The whole game is saved on the first visit, so it starts with no connection.
// Newest version first when the server answers; the saved copy when it doesn't.
const CACHE = "tstrio-@VERSION@-@BUILD@";
const FILES = @FILES@;
let away = false; // the page came from the saved copy: take the rest from there too
self.addEventListener("install", e => { e.waitUntil(caches.open(CACHE).then(c => c.addAll(FILES))); self.skipWaiting(); });
self.addEventListener("activate", e => {
  // (only this game's own old copies: other games may live at the same address)
  e.waitUntil(caches.keys().then(ks => Promise.all(ks.filter(k => k.startsWith("tstrio-") && k !== CACHE).map(k => caches.delete(k)))).then(() => self.clients.claim()));
});
async function answer(req) {
  const kept = await caches.match(req, { ignoreSearch: true, cacheName: CACHE });
  const page = req.mode === "navigate";
  if (page) away = false;
  if (away && kept) return kept;
  // away from the server a request can hang for a minute, so don't wait long for it
  const stop = new AbortController();
  const timer = kept ? setTimeout(() => stop.abort(), 3000) : 0;
  try {
    const r = await fetch(req, { signal: stop.signal });
    clearTimeout(timer);
    if (r.ok || !kept) return r;
  } catch (e) {
    clearTimeout(timer);
    if (!kept) throw e;
  }
  if (page) away = true;
  return kept;
}
self.addEventListener("fetch", e => {
  if (e.request.method === "GET" && new URL(e.request.url).origin === location.origin) e.respondWith(answer(e.request));
});
