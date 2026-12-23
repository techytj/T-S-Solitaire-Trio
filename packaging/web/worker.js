// A second copy of the game, off to the side, that draws card pictures and finds
// deals while the first one keeps the screen moving (see src/work.rs and tstrio.js).
const nothing = () => 0;
const real = {
  now: () => Date.now() / 1000,
  tstrio_random: () => crypto.getRandomValues(new Uint32Array(1))[0] / 4294967296,
};
// it has no screen, sound or storage, so everything else it might ask for does nothing
const env = new Proxy(real, { get: (t, k) => t[k] || nothing });
const get = async (name) => {
  const r = await fetch(name);
  if (!r.ok) throw new Error(name + " " + r.status);
  return r;
};
let game;
const give = (data) => {
  const at = game.tstrio_worker_in(data.length); // first: this can move the memory
  new Uint8Array(game.memory.buffer, at, data.length).set(data);
};
const ready = (async () => {
  const module = await WebAssembly.compile(await (await get("tstrio.wasm")).arrayBuffer());
  game = (await WebAssembly.instantiate(module, { env })).exports;
  for (const name of ["art.bin", "art-extra.bin"]) {
    give(new Uint8Array(await (await get(name)).arrayBuffer()));
    game.tstrio_worker_art();
  }
})();
ready.catch((e) => setTimeout(() => { throw e; })); // tells the page to do without
onmessage = async (e) => {
  const { id, job } = e.data;
  try {
    await ready;
    give(job);
    const n = game.tstrio_worker_run();
    const out = new Uint8Array(game.memory.buffer, game.tstrio_worker_out(), n).slice();
    postMessage({ id, out: n ? out : null }, [out.buffer]);
  } catch (err) {
    console.warn("work", err);
    postMessage({ id, out: null });
  }
};
