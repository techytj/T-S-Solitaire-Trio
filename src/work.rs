//! Slow jobs done away from the screen, so it never freezes: drawing a set of cards
//! or the home cards, and finding a deal. The desktop uses threads. The web has none,
//! so there a background worker (packaging/web/worker.js) runs a second copy of the
//! game, and the job and its answer travel as bytes. If that worker can't start, the
//! job is simply done on the spot.

use crate::art::{self, CardPixels, CardSet};
use serde::{Deserialize, Serialize};
use std::sync::mpsc::Receiver;
use tstrio_core::cards::{Difficulty, GameKind};
use tstrio_core::{klondike, season, Game};

#[derive(Clone, Serialize, Deserialize)]
pub enum Job {
    Cards { px: u32, face: art::Face, back: String },
    /// the three home cards, `px` wide
    Tiles { px: u32 },
    Deal { kind: GameKind, seed: u32, difficulty: Difficulty, options: klondike::Options, wrap: bool, target: Option<season::Target> },
}

pub fn tile_pixels(px: u32) -> Vec<Vec<u8>> {
    art::home_cards(px, tile_h(px))
}
pub fn tile_h(px: u32) -> u32 {
    (px as f32 * 4.0 / 3.0).round() as u32
}

fn find_deal(kind: GameKind, seed: u32, difficulty: Difficulty, options: klondike::Options, wrap: bool, target: Option<season::Target>) -> (Game, bool) {
    if let Some(t) = target {
        return Game::new_for_goal(kind, seed, difficulty, &t);
    }
    // every hand must be solvable: if no proven deal turned up, try fresh seeds
    // (challenge seeds are fixed, so those keep their deal)
    let mut g = Game::new_free(kind, seed, difficulty, options, wrap);
    let mut tries = 0;
    while !g.1 && tries < 8 {
        g = Game::new_free(kind, crate::app::random_seed(), difficulty, options, wrap);
        tries += 1;
    }
    g
}

pub fn cards(px: u32, face: art::Face, back: &str) -> Option<Receiver<CardPixels>> {
    let b = back.to_string();
    start(Job::Cards { px, face, back: b.clone() }, move || CardSet::raster(px, face, &b), CardPixels::from_bytes)
}
pub fn tiles(px: u32) -> Option<Receiver<Vec<Vec<u8>>>> {
    start(Job::Tiles { px }, move || tile_pixels(px), move |b| {
        let n = (px * tile_h(px) * 4) as usize;
        (b.len() == n * 3).then(|| b.chunks(n).map(|c| c.to_vec()).collect())
    })
}
pub fn deal(kind: GameKind, seed: u32, difficulty: Difficulty, options: klondike::Options, wrap: bool, target: Option<season::Target>) -> Option<Receiver<(Game, bool)>> {
    start(Job::Deal { kind, seed, difficulty, options, wrap, target }, move || find_deal(kind, seed, difficulty, options, wrap, target), |b| serde_json::from_slice(&b).ok())
}

#[cfg(not(target_arch = "wasm32"))]
fn start<T: Send + 'static>(_: Job, here: impl FnOnce() -> T + Send + 'static, _: impl FnOnce(Vec<u8>) -> Option<T> + 'static) -> Option<Receiver<T>> {
    crate::web::job(here)
}
#[cfg(target_arch = "wasm32")]
use worker::start;
#[cfg(target_arch = "wasm32")]
pub use worker::{busy, collect};

/// Hands finished jobs over (web only; threads do it by themselves).
#[cfg(not(target_arch = "wasm32"))]
pub fn collect() {}
#[cfg(not(target_arch = "wasm32"))]
pub fn busy() -> bool {
    false
}

#[cfg(any(target_arch = "wasm32", test))]
fn run(job: Job) -> Vec<u8> {
    match job {
        Job::Cards { px, face, back } => CardSet::raster(px, face, &back).to_bytes(),
        Job::Tiles { px } => tile_pixels(px).concat(),
        Job::Deal { kind, seed, difficulty, options, wrap, target } => serde_json::to_vec(&find_deal(kind, seed, difficulty, options, wrap, target)).unwrap_or_default(),
    }
}

#[cfg(target_arch = "wasm32")]
mod worker {
    use super::*;
    use std::cell::RefCell;
    use std::sync::mpsc::channel;

    extern "C" {
        /// passes a job (JSON) to the worker: its number, or -1 if there's no worker
        fn tstrio_work_start(ptr: *const u8, len: u32) -> i32;
        /// the size of a finished job's answer; -1 not finished, -2 it failed
        fn tstrio_work_len(id: i32) -> i32;
        /// copies the answer out and forgets the job
        fn tstrio_work_take(id: i32, dst: *mut u8);
    }

    type Finish = Box<dyn FnOnce(Option<Vec<u8>>)>;
    thread_local! {
        static WAITING: RefCell<Vec<(i32, Finish)>> = const { RefCell::new(Vec::new()) };
        // the worker's side: a job or the artwork coming in, the answer going out
        static IN: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
        static OUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    }

    pub fn start<T: Send + 'static>(job: Job, here: impl FnOnce() -> T + Send + 'static, read: impl FnOnce(Vec<u8>) -> Option<T> + 'static) -> Option<Receiver<T>> {
        let (tx, rx) = channel();
        let msg = serde_json::to_vec(&job).unwrap_or_default();
        let id = unsafe { tstrio_work_start(msg.as_ptr(), msg.len() as u32) };
        if id < 0 {
            let _ = tx.send(here());
        } else {
            let done: Finish = Box::new(move |bytes| {
                let _ = tx.send(bytes.and_then(read).unwrap_or_else(here));
            });
            WAITING.with(|w| w.borrow_mut().push((id, done)));
        }
        Some(rx)
    }

    pub fn busy() -> bool {
        WAITING.with(|w| !w.borrow().is_empty())
    }

    pub fn collect() {
        let mut ready = vec![];
        WAITING.with(|w| {
            let mut w = w.borrow_mut();
            let mut i = 0;
            while i < w.len() {
                let n = unsafe { tstrio_work_len(w[i].0) };
                if n == -1 {
                    i += 1;
                    continue;
                }
                let (id, done) = w.remove(i);
                let bytes = (n >= 0).then(|| {
                    let mut b = vec![0u8; n as usize];
                    unsafe { tstrio_work_take(id, b.as_mut_ptr()) };
                    b
                });
                ready.push((done, bytes));
            }
        });
        for (done, bytes) in ready {
            done(bytes);
        }
    }

    // ---------- called by worker.js, in its own copy of the game ----------

    #[no_mangle]
    pub extern "C" fn tstrio_worker_in(len: u32) -> *mut u8 {
        IN.with(|b| {
            let mut b = b.borrow_mut();
            *b = vec![0; len as usize];
            b.as_mut_ptr()
        })
    }
    #[no_mangle]
    pub extern "C" fn tstrio_worker_art() {
        art::prebuilt::load(&IN.with(|b| std::mem::take(&mut *b.borrow_mut())));
    }
    /// Does the job; returns the size of the answer (0: it couldn't be read).
    #[no_mangle]
    pub extern "C" fn tstrio_worker_run() -> u32 {
        let msg = IN.with(|b| std::mem::take(&mut *b.borrow_mut()));
        let out = serde_json::from_slice(&msg).map(run).unwrap_or_default();
        OUT.with(|o| {
            *o.borrow_mut() = out;
            o.borrow().len() as u32
        })
    }
    #[no_mangle]
    pub extern "C" fn tstrio_worker_out() -> *const u8 {
        OUT.with(|o| o.borrow().as_ptr())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the web worker sends back reads as exactly what the job makes here.
    #[test]
    fn answers_survive_the_trip() {
        let sent = |j: &Job| run(serde_json::from_slice(&serde_json::to_vec(j).unwrap()).unwrap());
        let a = CardSet::raster(40, art::Face::Small, "trio");
        let b = CardPixels::from_bytes(sent(&Job::Cards { px: 40, face: art::Face::Small, back: "trio".into() })).unwrap();
        assert_eq!(a.to_bytes(), b.to_bytes());
        assert!(CardPixels::from_bytes(vec![1, 2, 3]).is_none());
        let options = klondike::Options { draw: 1, scoring: Default::default() };
        for o in season::challenges_for("2026-12-22", [1; 3]) {
            let j = Job::Deal { kind: o.game, seed: o.seed, difficulty: o.difficulty, options, wrap: false, target: Some(o.target) };
            let got: (Game, bool) = serde_json::from_slice(&sent(&j)).unwrap();
            let want = Game::new_for_goal(o.game, o.seed, o.difficulty, &o.target);
            assert_eq!(serde_json::to_string(&got).unwrap(), serde_json::to_string(&want).unwrap());
        }
        // free play passes the TriPeaks wrap-around choice along; challenges ignore it
        for wrap in [true, false] {
            let j = Job::Deal { kind: GameKind::Tripeaks, seed: 7, difficulty: Difficulty::Hard, options, wrap, target: None };
            let got: (Game, bool) = serde_json::from_slice(&sent(&j)).unwrap();
            assert!(got.1 && matches!(got.0, Game::Tripeaks(s) if s.wrap == wrap));
        }
    }
}
