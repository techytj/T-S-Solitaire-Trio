//! The app state and game flow: dealing, moves, undo, hints, scoring,
//! daily challenges and achievements. Drawing and input live in `table.rs`
//! and `screens.rs`.

use crate::art::{self, CardSet, Icon};
use crate::celebrate;
use crate::layout::{self, CardPos, Geo};
use crate::sound::Sfx;
use crate::store::{self, Saved};
use crate::ui::*;
use tstrio_core::progress::{check_achievements, Achievement, DailyRecord, Date, Finish, Progress};
use tstrio_core::season::{self, ObjKind, Objective};
use tstrio_core::{klondike, pyramid, tripeaks, Difficulty, Game, GameKind, Move};
use macroquad::audio::{load_sound_from_bytes, play_sound, PlaySoundParams, Sound};
use macroquad::prelude::*;
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver};

/// Win celebration timing (seconds): cards fly into the pattern one after another,
/// hold it, then sweep off the screen.
/// Games of each kind, at the start, dealt as relaxed (casual-player) deals.
pub const SUPER_EASY_GAMES: u32 = 5;
pub const CELEBRATE_FORM: f64 = 52.0 * 0.018 + 0.9;
pub const CELEBRATE_HOLD: f64 = 0.6;
pub const CELEBRATE_EXIT_SPREAD: f64 = 0.55;
pub const CELEBRATE_EXIT_DUR: f64 = 0.75;

/// Height of the in-game top area: the bar (back, XP, score) plus the line
/// under it (level on the left, moves and time on the right).
pub fn hud_h(w: f32) -> f32 {
    top_bar_h(w) + if w < 640.0 { 34.0 } else { 44.0 }
}
pub fn top_bar_h(w: f32) -> f32 {
    if w < 640.0 {
        56.0
    } else {
        64.0
    }
}
/// Height of the in-game toolbar along the bottom (New, Solver, Hint, Undo All, Undo, More).
pub fn tool_bar_h(w: f32) -> f32 {
    if w < 640.0 {
        64.0
    } else {
        74.0
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vis {
    pub x: f32,
    pub y: f32,
    pub rot: f32,
    pub face: f32,
}
impl Vis {
    pub fn lerp(a: Vis, b: Vis, t: f32) -> Vis {
        Vis { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t, rot: a.rot + (b.rot - a.rot) * t, face: a.face + (b.face - a.face) * t }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Anim {
    pub from: Vis,
    pub to: Vis,
    pub t0: f64,
    pub dur: f64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct CardView {
    pub cur: Vis,
    pub anim: Option<Anim>,
    pub target: Vis,
    pub z: i32,
}

pub struct Play {
    pub game: Game,
    pub history: Vec<Game>,
    pub started: bool,
    pub finished: bool,
    pub won: bool,
    pub elapsed_base: f64,
    run_from: Option<f64>,
    pub obj: Option<Objective>,
    /// the deal as it was first dealt, for Restart
    pub initial: Game,
    /// Pyramid / TriPeaks rounds: board number and score carried from earlier boards
    pub round: u32,
    pub carry: i32,
    /// Pyramid / TriPeaks: boards in this set (1-3); the set's XP is paid on the last
    pub boards: u8,
    pub sel: Option<(u8, pyramid::Ref)>,
    pub auto: bool,
    pub hint_ids: Vec<u8>,
    pub hint_stock: bool,
    pub hint_t: f64,
    /// the highlight is the solver's standing suggestion (no fade-out)
    pub hint_hold: bool,
    pub shake: Option<(u8, f64)>,
    /// the "No more moves" box was already shown for this position
    pub stuck_told: bool,
    /// Rising-tone counter for pairs (Pyramid) and foundation moves (Klondike);
    /// back to the lowest note whenever a card is drawn from the deck.
    pub sound_run: u8,
    /// the solver showed moves in this deal: no XP, achievements, crowns or stats
    pub solver_used: bool,
    /// skill feats so far this board (skill awards)
    pub feats: tstrio_core::feats::Feats,
}

impl Play {
    pub fn elapsed(&self, now: f64) -> f64 {
        self.elapsed_base + self.run_from.map_or(0.0, |t| now - t)
    }
    pub fn start_timer(&mut self, now: f64) {
        if self.run_from.is_none() && !self.finished {
            self.run_from = Some(now);
        }
    }
    pub fn pause(&mut self, now: f64) {
        if let Some(t) = self.run_from.take() {
            self.elapsed_base += now - t;
        }
    }
    pub fn kind(&self) -> GameKind {
        self.game.kind()
    }
    /// Score shown to the player: this board plus earlier rounds.
    pub fn total(&self) -> i32 {
        self.carry + self.game.score()
    }
}

#[derive(Clone)]
pub struct WinInfo {
    pub kind: GameKind,
    pub difficulty: Difficulty,
    pub secs: u32,
    pub base: i32,
    pub bonus: i32,
    pub moves: u32,
    pub unlocked: Vec<&'static Achievement>,
    /// the challenge or event stage completed by this win
    pub obj_done: Option<String>,
    pub event_done: Option<&'static str>,
    pub xp: u64,
    pub level_up: Option<u32>,
    /// the game's own level, when this win raised it
    pub game_level_up: Option<u32>,
    pub best: bool,
    pub round: u32,
    pub carry: i32,
    pub boards: u8,
    pub can_next: bool,
    /// Today's event: the stage that comes next, when this win cleared one
    pub next_stage: Option<Objective>,
    /// the game ended because a live challenge goal was reached, not a cleared board
    pub goal: bool,
    /// a daily challenge was played: its day, so the win box returns to that day's calendar
    pub challenge_day: Option<tstrio_core::progress::Date>,
}

pub enum Modal {
    Settings { confirm_reset: bool },
    Stats,
    Achievements { tab: usize },
    Calendar { y: i32, m: u32, sel: Date },
    Win(WinInfo),
    Stuck,
    /// level picker for a new deal of this game
    NewGame(GameKind),
    /// the main menu (home) or the More menu (in a game)
    Menu { in_game: bool },
    /// a game is in progress: ask before ending it for a new one
    ConfirmNew(NewChoice),
}

/// The New game box's pending choices (Cancel drops them).
#[derive(Clone, Copy)]
pub struct Draft {
    pub kind: GameKind,
    pub level: Difficulty,
    pub scoring: klondike::Scoring,
    pub draw: u8,
    pub boards: u8,
}

/// What to start once the player agrees to leave the game in progress.
pub enum NewChoice {
    Play(GameKind, Difficulty),
    Obj(Objective),
}

pub struct Toast {
    pub title: String,
    pub text: String,
    pub icon: Icon,
    pub gold: bool,
    pub t0: f64,
    pub dur: f64,
}

pub enum Event {
    Finish,
    Stuck,
    Win(WinInfo),
    Sound(Sfx),
    AutoStep,
    Toast(Toast),
    Relayout,
    /// End of a win celebration: the cards fly off the screen.
    CelebrateExit,
}

/// What the Solver's background search found.
pub struct SolverAnswer {
    /// a winning line (or one best-looking move when none was found)
    pub line: Vec<Move>,
    /// moves to take back first: the current position can no longer be won,
    /// so the Solver rewinds to the latest one that can
    pub rewind: usize,
    /// no kept position can be won (e.g. the game was resumed after closing the
    /// app, which drops the undo history): restart the deal and win from there
    pub from_start: bool,
}

/// Furthest back the Solver looks for a winnable position, and its search
/// budget per position while doing so.
const SOLVER_REWIND_LIMIT: usize = 80;
const SOLVER_REWIND_BUDGET: u32 = 15_000;

pub struct Pending {
    pub rx: Receiver<(Game, bool)>,
    pub obj: Option<Objective>,
    pub round: u32,
    pub carry: i32,
    pub boards: u8,
    /// the earlier board of this run used the solver
    pub solver_used: bool,
    pub t0: f64,
}

pub struct Drag {
    pub id: u8,
    pub loc: layout::Loc,
    pub cards: Vec<u8>,
    pub start: Vec<Vis>,
    pub press: Vec2,
    pub active: bool,
    pub delta: Vec2,
}

pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub rot: f32,
    pub vr: f32,
    pub w: f32,
    pub h: f32,
    pub color: Color,
    pub t0: f64,
}

#[derive(Clone, Debug)]
pub enum Script {
    /// `--bench [seconds]`: the home screen and each game with vsync off, timed.
    Bench,
    SelfTest { out: Option<String>, step: u32, t: f64 },
    Shot { scene: String, out: String, step: u32, t: f64 },
    /// `--screenshot <png>`: start normally, draw about 120 frames, save, exit.
    Screenshot { out: String, frames: u32 },
    /// `--self-test <json>`: play a Klondike deal through the tap path and
    /// report move / act / hud results as JSON.
    Check { out: String, step: u32, t: f64, tries: u32, results: Vec<CheckStep> },
}

#[derive(Clone, Debug)]
pub struct CheckStep {
    pub step: &'static str,
    pub passed: bool,
    pub detail: String,
}

pub struct App {
    pub ui: Ui,
    pub prog: Progress,
    pub home: bool,
    pub modal: Option<Modal>,
    pub play: Option<Play>,
    pub pending: Option<Pending>,
    pub views: Vec<CardView>,
    pub cards: Option<CardSet>,
    pub want_px: u32,
    pub want_since: f64,
    pub felt: Option<(String, Texture2D)>,
    /// the T&S logo in a row (cards, "T&S", "SOLITAIRE TRIO") for the home header
    pub logo: Texture2D,
    /// the T&S app icon
    pub logo_icon: Texture2D,
    pub thumbs: Option<(u32, Vec<Texture2D>)>,
    /// menu tile illustrations at one pixel width
    pub tile_tex: Option<(u32, Vec<Texture2D>)>,
    pub sounds: HashMap<Sfx, Sound>,
    pub sound_rx: Option<Receiver<HashMap<Sfx, Vec<u8>>>>,
    pub events: Vec<(f64, Event)>,
    pub toasts: Vec<Toast>,
    pub confetti: Vec<Particle>,
    pub drag: Option<Drag>,
    pub scroll: f32,
    pub modal_scroll: f32,
    pub modal_press: u64,
    /// when the current dialog opened (slide-in of the side menu)
    pub modal_t: f64,
    pub now: f64,
    pub today: Date,
    pub geo: Geo,
    pub table_y: f32,
    pub dirty: bool,
    pub instant: bool,
    pub last_size: (f32, f32),
    pub celebrating_until: f64,
    /// The last win pattern shown, so the next one is different.
    pub last_celebration: usize,
    pub quit: bool,
    pub exit_code: i32,
    pub script: Option<Script>,
    /// what the HUD drew this frame ("SCORE 0", "TIME 0:03", ...), for the self-test
    pub hud_seen: Vec<String>,
    /// Klondike solver: bumped whenever the position changes
    pub solver_gen: u64,
    /// the position the solver last answered for
    pub solver_done: u64,
    /// a solver run in flight: (position, answer)
    pub solver_req: Option<(u64, Receiver<SolverAnswer>)>,
    /// the Solver's planned winning line from the current position (the
    /// "golden" path: its first move is the one highlighted)
    pub solver_line: Vec<Move>,
    pub fullscreen: bool,
    /// a new card set being rasterised on a worker thread: (size, compact, back, result)
    pub cards_job: Option<(u32, bool, String, std::sync::mpsc::Receiver<art::CardPixels>)>,
    /// Settings > Updates: checks GitHub only when the player asks
    pub updater: crate::update::Updater,
    pub selected_level: HashMap<GameKind, Difficulty>,
    /// the Klondike game-type list in the New game box is open
    pub mode_menu: bool,
    /// choices made in the New game box, applied only when Play is pressed
    pub draft: Option<Draft>,
    /// the intro screen, while it shows at launch
    pub intro: Option<crate::intro::Intro>,
}

pub fn today() -> Date {
    use chrono::Datelike;
    let d = chrono::Local::now().date_naive();
    Date { y: d.year(), m: d.month(), d: d.day() }
}

fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn random_seed() -> u32 {
    let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let mut x = (n as u64) ^ ((n >> 64) as u64) ^ (std::process::id() as u64).rotate_left(32);
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
    x ^= x >> 33;
    (x as u32) & 0x7fff_ffff
}

impl App {
    pub fn new(script: Option<Script>) -> App {
        // scripted runs (self-test, screenshots) never touch the player's real progress
        let prog = if script.is_some() { Progress::default() } else { store::load() };
        let no_audio = script.is_some() || std::env::var_os("TSTRIO_NO_AUDIO").is_some();
        let sound_rx = if no_audio {
            None
        } else {
            let (tx, rx) = channel();
            std::thread::spawn(move || {
                let _ = tx.send(crate::sound::render_all());
            });
            Some(rx)
        };
        let logo = art::texture(&art::logo_lockup_svg(), 1160, 370);
        let logo_icon = art::texture(&art::logo_svg(), 192, 192);
        let mut selected_level = HashMap::new();
        for k in GameKind::ALL {
            selected_level.insert(k, prog.difficulty(k));
        }
        App {
            ui: Ui::new(),
            prog,
            home: true,
            modal: None,
            play: None,
            pending: None,
            views: vec![CardView::default(); 52],
            cards: None,
            want_px: 0,
            want_since: 0.0,
            felt: None,
            logo,
            logo_icon,
            // scripted runs (pictures, self-tests) start straight at the menu
            intro: script.is_none().then(|| crate::intro::Intro::new(get_time(), false)),
            thumbs: None,
            tile_tex: None,
            sounds: HashMap::new(),
            sound_rx,
            events: vec![],
            toasts: vec![],
            confetti: vec![],
            drag: None,
            scroll: 0.0,
            modal_scroll: 0.0,
            modal_press: 0,
            modal_t: 0.0,
            now: 0.0,
            today: today(),
            geo: Geo::default(),
            table_y: 64.0,
            dirty: true,
            instant: true,
            last_size: (0.0, 0.0),
            celebrating_until: 0.0,
            last_celebration: celebrate::COUNT,
            quit: false,
            exit_code: 0,
            script,
            hud_seen: vec![],
            solver_gen: 1,
            solver_done: 0,
            solver_req: None,
            solver_line: vec![],
            fullscreen: false,
            cards_job: None,
            updater: crate::update::Updater::new(),
            selected_level,
            mode_menu: false,
            draft: None,
        }
    }

    // ---------- sound, events, toasts ----------

    pub async fn load_sounds(&mut self) {
        let Some(rx) = &self.sound_rx else { return };
        if let Ok(map) = rx.try_recv() {
            self.sound_rx = None;
            for (k, bytes) in map {
                if let Ok(s) = load_sound_from_bytes(&bytes).await {
                    self.sounds.insert(k, s);
                }
            }
        }
    }

    pub fn sfx(&self, fx: Sfx) {
        if !self.prog.settings.sound {
            return;
        }
        if let Some(s) = self.sounds.get(&fx.norm()) {
            play_sound(s, PlaySoundParams { looped: false, volume: self.prog.settings.volume.clamp(0.0, 1.0) });
        }
    }

    pub fn later(&mut self, secs: f64, e: Event) {
        self.events.push((self.now + secs, e));
    }

    pub fn toast(&mut self, icon: Icon, title: &str, text: &str, gold: bool, short: bool) {
        self.toasts.push(Toast { title: title.into(), text: text.into(), icon, gold, t0: self.now, dur: if short { 2.0 } else { 3.4 } });
        if self.toasts.len() > 3 {
            self.toasts.remove(0);
        }
    }

    pub fn persist(&mut self) {
        let Some(is_obj) = self.play.as_ref().map(|p| p.obj.is_some()) else {
            if self.script.is_none() {
                store::save(&self.prog);
            }
            return;
        };
        let saved = self.play.as_ref().filter(|p| !p.finished).map(|p| Saved {
            game: p.game.clone(),
            elapsed: p.elapsed(self.now),
            daily: p.obj.as_ref().map(|o| o.id()),
            started: p.started,
            initial: Some(p.initial.clone()),
            round: p.round,
            carry: p.carry,
            boards: p.boards,
            solver_used: p.solver_used,
            feats: p.feats.clone(),
        });
        // free play and daily goals each keep their own game in progress
        if is_obj {
            store::set_saved_obj(&mut self.prog, saved.as_ref());
        } else {
            store::set_saved(&mut self.prog, saved.as_ref());
        }
        if self.script.is_none() {
            store::save(&self.prog);
        }
    }

    pub fn motion(&self) -> f64 {
        if self.prog.settings.reduce_motion {
            0.12
        } else {
            0.27
        }
    }

    pub fn open_modal(&mut self, m: Modal) {
        self.modal = Some(m);
        self.modal_scroll = 0.0;
        self.mode_menu = false;
        self.draft = None;
        // a click that was already under way when the dialog opened must not close it
        self.modal_press = self.ui.press_id;
        self.modal_t = self.now;
        self.drag = None;
    }
    pub fn close_modal(&mut self) {
        self.modal = None;
    }

    pub fn run_events(&mut self) {
        let now = self.now;
        let mut due = vec![];
        let mut i = 0;
        while i < self.events.len() {
            if self.events[i].0 <= now {
                due.push(self.events.remove(i).1);
            } else {
                i += 1;
            }
        }
        for e in due {
            match e {
                Event::Finish => self.finish(true),
                Event::Stuck => {
                    if self.modal.is_none() && self.play.as_ref().is_some_and(|p| !p.finished && p.game.is_stuck()) {
                        self.sfx(Sfx::Lose);
                        self.open_modal(Modal::Stuck);
                    }
                }
                Event::Win(w) => self.open_modal(Modal::Win(w)),
                Event::Sound(s) => self.sfx(s),
                Event::AutoStep => self.auto_step(),
                Event::Toast(t) => self.toasts.push(Toast { t0: now, ..t }),
                Event::Relayout => self.dirty = true,
                Event::CelebrateExit => self.celebrate_exit(),
            }
        }
        self.toasts.retain(|t| now - t.t0 < t.dur);
    }

    // ---------- starting and leaving games ----------

    /// A free-play game has been started (a move made) and not finished, on
    /// screen or saved. Daily challenges and events never count here.
    pub fn game_in_progress(&self) -> bool {
        self.free_in_progress().is_some()
    }

    /// The kind of the free-play game in progress, if any.
    pub fn free_in_progress(&self) -> Option<GameKind> {
        match self.play.as_ref().filter(|p| p.obj.is_none()) {
            Some(p) => (p.started && !p.finished).then(|| p.kind()),
            None => store::saved_game(&self.prog).filter(|s| s.started).map(|s| s.game.kind()),
        }
    }

    /// The kind of a different daily challenge or event stage in progress, if any.
    pub fn other_obj_in_progress(&self, o: &Objective) -> Option<GameKind> {
        let id = o.id();
        match self.play.as_ref().filter(|p| p.obj.is_some()) {
            Some(p) => (p.started && !p.finished && p.obj.as_ref().is_some_and(|q| q.id() != id)).then(|| p.kind()),
            None => store::saved_obj(&self.prog).filter(|s| s.started && s.daily.as_deref() != Some(id.as_str())).map(|s| s.game.kind()),
        }
    }

    fn abandon_current(&mut self) {
        let now = self.now;
        if let Some(p) = &self.play {
            if p.started && !p.finished {
                let (k, e, s) = (p.kind(), p.elapsed(now), p.game.score());
                self.prog.record_result(k, false, e.round() as u32, s);
                self.bank_vegas();
            }
        }
    }

    /// Cumulative Vegas: carry this Klondike game's money into the bank.
    fn bank_vegas(&mut self) {
        if let Some(Game::Klondike(st)) = self.play.as_ref().map(|p| &p.game) {
            if st.scoring == klondike::Scoring::Cumulative {
                self.prog.vegas_bank += st.score as i64;
            }
        }
    }

    /// The player's Klondike options for a free-play deal.
    pub fn k_options(&self) -> klondike::Options {
        let s = &self.prog.settings;
        klondike::Options { draw: if s.k_draw == 3 { 3 } else { 1 }, scoring: s.k_scoring }
    }

    pub fn new_game(&mut self, kind: GameKind, difficulty: Difficulty, obj: Option<Objective>) {
        self.deal(kind, difficulty, obj, 1, 0, false);
    }

    fn deal(&mut self, kind: GameKind, difficulty: Difficulty, obj: Option<Objective>, round: u32, carry: i32, solver_used: bool) {
        if self.pending.is_some() {
            return;
        }
        // Draw 3 has no Easy deals (as in the APK)
        let difficulty = if kind == GameKind::Klondike && obj.is_none() { klondike::fit_level(difficulty, self.k_options().draw) } else { difficulty };
        // boards in the set: daily goals are one board; the next board keeps its set
        let boards = if let Some(o) = &obj {
            // a Board Challenge asks for more than one board in a row
            o.target.boards.unwrap_or(1).max(1)
        } else if kind == GameKind::Klondike {
            1
        } else if round > 1 {
            self.play.as_ref().map_or(1, |p| p.boards)
        } else {
            self.prog.boards(kind)
        };
        // a free-play game and a daily goal are kept apart: switching between
        // them saves the one on screen instead of ending it
        let same_slot = self.play.as_ref().is_some_and(|p| p.obj.is_some() == obj.is_some());
        if same_slot {
            self.abandon_current();
        } else {
            if let Some(p) = &mut self.play {
                p.pause(self.now);
            }
            self.persist();
        }
        self.close_modal();
        if obj.is_none() {
            self.prog.settings.difficulty.insert(kind, difficulty);
            self.selected_level.insert(kind, difficulty);
        }
        // each board of a multi-board challenge gets its own fixed deal
        let seed = obj.as_ref().map_or_else(random_seed, |o| o.seed.wrapping_add((round.max(1) - 1) * 7_919));
        // a player's first few games of each kind get a relaxed deal, so
        // newcomers start with wins (daily deals are always relaxed)
        let winnable = obj.is_some();
        // (only on Easy, so a harder choice is never swapped for an easier deal)
        let starter = !winnable && difficulty == Difficulty::Easy && self.prog.stats(kind).played < SUPER_EASY_GAMES;
        let kopts = self.k_options();
        let (tx, rx) = channel();
        // the solvers recurse deeply, so deal on a thread with a roomy stack
        let spawned = std::thread::Builder::new().stack_size(64 << 20).spawn(move || {
            let mut g = if winnable {
                Game::new_winnable(kind, seed, difficulty)
            } else if starter {
                Game::new_starter(kind, seed, kopts)
            } else {
                Game::new_with(kind, seed, difficulty, kopts)
            };
            // every hand must be solvable: if no proven deal turned up, try fresh seeds
            // (challenge seeds are fixed, so those keep their deal)
            let mut tries = 0;
            while !g.1 && !winnable && tries < 8 {
                g = Game::new_with(kind, random_seed(), difficulty, kopts);
                tries += 1;
            }
            let _ = tx.send(g);
        });
        if spawned.is_err() {
            return;
        }
        self.sfx(Sfx::Shuffle);
        self.pending = Some(Pending { rx, obj, round, carry, boards, solver_used, t0: self.now });
    }

    pub fn start_objective(&mut self, o: Objective) {
        // the day's goals were built for the player's levels now; keep them fixed
        // for the rest of the day even if a level-up happens mid-day
        self.prog.lock_day(&o.date);
        // the same goal already under way: carry on with it
        if store::saved_obj(&self.prog).is_some_and(|s| s.daily.as_deref() == Some(o.id().as_str()))
            || self.play.as_ref().is_some_and(|p| !p.finished && p.obj.as_ref().is_some_and(|q| q.id() == o.id()))
        {
            if let Some(sv) = store::saved_obj(&self.prog) {
                self.resume_from(sv);
                return;
            }
        }
        let (k, d) = (o.game, o.difficulty);
        self.new_game(k, d, Some(o));
    }

    /// Pyramid and TriPeaks: deal the next board and keep the running score.
    pub fn next_round(&mut self) {
        let Some(p) = &self.play else { return };
        if !p.finished || !p.won {
            return;
        }
        let (k, d, round, carry, used, obj) = (p.kind(), p.game.difficulty(), p.round + 1, p.total(), p.solver_used, p.obj.clone());
        self.deal(k, d, obj, round, carry, used);
    }

    /// Starts the same deal again from the beginning.
    pub fn restart(&mut self) {
        let Some(p) = &self.play else { return };
        if p.history.is_empty() && !p.finished {
            self.toast(Icon::Recycle, "Already at the start", "Make a move first, then Restart takes you back here.", false, true);
            return;
        }
        self.abandon_current();
        let p = self.play.as_ref().unwrap();
        let (g, obj, round, carry, used) = (p.initial.clone(), p.obj.clone(), p.round, p.carry, p.solver_used);
        self.set_game(g, obj, 0.0, false, true, vec![], None, round, carry);
        // starting over does not wipe out having seen the solution
        self.play.as_mut().unwrap().solver_used = used;
        self.toast(Icon::Recycle, "Deal restarted", "Same cards, fresh start.", false, true);
    }

    pub fn poll_pending(&mut self) {
        let Some(p) = &self.pending else { return };
        if self.now - p.t0 < 0.65 {
            return;
        }
        if let Ok((game, _verified)) = p.rx.try_recv() {
            let p = self.pending.take().unwrap();
            self.set_game(game, p.obj, 0.0, false, true, vec![], None, p.round, p.carry);
            let play = self.play.as_mut().unwrap();
            play.solver_used = p.solver_used;
            play.boards = p.boards;
        }
    }

    /// Carries on with the saved free-play game.
    pub fn resume(&mut self) {
        let Some(sv) = store::saved_game(&self.prog) else { return };
        self.resume_from(sv);
    }

    fn resume_from(&mut self, sv: Saved) {
        // the game on screen belongs to the other slot: save it before switching
        let switching = self.play.as_ref().is_some_and(|p| !p.finished && p.obj.is_some() != sv.daily.is_some());
        if switching {
            if let Some(p) = &mut self.play {
                p.pause(self.now);
            }
            self.persist();
        }
        self.close_modal();
        let now = self.now;
        if let Some(p) = &mut self.play {
            if !p.finished && p.game.seed() == sv.game.seed() && p.kind() == sv.game.kind() {
                self.home = false;
                self.dirty = true;
                self.instant = true;
                if p.started {
                    p.start_timer(now);
                }
                return;
            }
        }
        let obj = sv.daily.as_ref().and_then(|k| self.prog.objective(k));
        if let Some(o) = obj.clone() {
            // a daily deal saved before daily deals were made relaxed: deal the new one
            let first = sv.initial.as_ref().unwrap_or(&sv.game);
            let (fresh, _) = Game::new_winnable(o.game, o.seed, o.difficulty);
            if fresh.seed() != first.seed() || fresh.difficulty() != first.difficulty() {
                store::set_saved_obj(&mut self.prog, None);
                self.start_objective(o);
                self.toast(Icon::Recycle, "Fresh deal", "Daily deals are now relaxed and always winnable.", false, true);
                return;
            }
        }
        self.set_game(sv.game, obj, sv.elapsed, sv.started, false, vec![], sv.initial, sv.round.max(1), sv.carry);
        let p = self.play.as_mut().unwrap();
        p.solver_used = sv.solver_used;
        p.feats = sv.feats;
        p.boards = sv.boards.clamp(1, 3);
    }

    #[allow(clippy::too_many_arguments)]
    fn set_game(&mut self, game: Game, obj: Option<Objective>, elapsed: f64, started: bool, fresh: bool, history: Vec<Game>, initial: Option<Game>, round: u32, carry: i32) {
        self.solver_gen += 1;
        self.solver_line.clear();
        let now = self.now;
        let initial = initial.unwrap_or_else(|| game.clone());
        let mut p = Play {
            game,
            history,
            started,
            finished: false,
            won: false,
            elapsed_base: elapsed,
            run_from: None,
            obj,
            initial,
            round: round.max(1),
            carry,
            boards: 1,
            sel: None,
            auto: false,
            hint_ids: vec![],
            hint_stock: false,
            hint_t: -10.0,
            hint_hold: false,
            shake: None,
            stuck_told: false,
            sound_run: 0,
            solver_used: false,
            feats: Default::default(),
        };
        if started {
            p.start_timer(now);
        }
        self.play = Some(p);
        self.home = false;
        self.modal = None;
        self.events.clear();
        self.drag = None;
        self.celebrating_until = 0.0;
        self.update_geometry();
        self.ensure_cards();
        if fresh {
            // every new deal (and Restart) starts with the solver off
            self.prog.settings.k_solver = false;
            self.deal_animation();
            self.sfx(Sfx::Deal);
        } else {
            self.instant = true;
            self.dirty = true;
            self.update_views();
        }
        self.persist();
    }

    pub fn go_home(&mut self) {
        let now = self.now;
        if let Some(p) = &mut self.play {
            p.pause(now);
        }
        self.persist();
        self.home = true;
        self.scroll = 0.0;
        self.drag = None;
        self.close_modal();
    }

    // ---------- geometry and card views ----------

    pub fn update_geometry(&mut self) {
        let Some(p) = &self.play else { return };
        let (w, h) = (self.ui.w, self.ui.h);
        let hh = hud_h(w);
        if (w, h) != self.last_size {
            if self.last_size.0 > 0.0 {
                self.instant = true;
            }
            self.last_size = (w, h);
            self.dirty = true;
        }
        self.table_y = hh;
        let s = &self.prog.settings;
        let g = layout::geometry(&p.game, w, h - hh - tool_bar_h(w), s.k_compact, s.k_right);
        if g.compact != self.geo.compact || g.mirror != self.geo.mirror || (g.w - self.geo.w).abs() > 0.01 || (g.height - self.geo.height).abs() > 0.01 || (g.width - self.geo.width).abs() > 0.01 {
            self.dirty = true;
        }
        self.geo = g;
    }

    /// (Re)rasterises the card faces when the on-screen card size changes.
    pub fn ensure_cards(&mut self) {
        let card_w = if self.play.is_some() && !self.home { self.geo.w } else { 96.0 };
        let px = (card_w * self.ui.u).round().max(16.0) as u32;
        let compact = card_w < 66.0;
        let back = self.prog.settings.back.clone();
        let needs = match &self.cards {
            None => true,
            Some(c) => c.px_w != px || c.compact != compact || c.back_key != back,
        };
        if !needs {
            return;
        }
        let first = self.cards.is_none();
        if let Some(c) = self.cards.as_mut().filter(|c| c.px_w == px && c.compact == compact) {
            c.back = art::texture(&art::back_svg(&back), px, (px as f32 * 1.4).round() as u32);
            c.back_key = back;
            return;
        }
        // wait until a window resize settles before re-rasterising
        if px != self.want_px {
            self.want_px = px;
            self.want_since = self.now;
        }
        let scripted = self.script.is_some() && !matches!(self.script, Some(Script::Bench));
        if first || scripted {
            self.cards = Some(CardSet::build(px, compact, &back));
            return;
        }
        // a finished job for this size: swap it in
        if let Some((jp, jc, jb, rx)) = &self.cards_job {
            if (*jp, *jc, jb.as_str()) == (px, compact, back.as_str()) {
                if let Ok(p) = rx.try_recv() {
                    self.cards = Some(CardSet::upload(p));
                    self.cards_job = None;
                }
                return;
            }
        }
        // otherwise start one (the old cards stay on screen, scaled, until it's ready;
        // making a set takes long enough on the main thread to be a visible hitch)
        if self.now - self.want_since > 0.18 || matches!(self.script, Some(Script::Bench)) {
            let (tx, rx) = std::sync::mpsc::channel();
            let b = back.clone();
            std::thread::spawn(move || {
                let _ = tx.send(CardSet::raster(px, compact, &b));
            });
            self.cards_job = Some((px, compact, back, rx));
        }
    }

    fn target_of(&self, cp: &CardPos) -> Vis {
        Vis { x: cp.x, y: cp.y + self.table_y, rot: cp.rot, face: if cp.up { 1.0 } else { 0.0 } }
    }

    pub fn update_views(&mut self) {
        let now = self.now;
        if self.dirty && now >= self.celebrating_until {
            if let Some(p) = &self.play {
                let (pos, _) = layout::layout(&p.game, &self.geo);
                let dur = self.motion();
                for (id, cp) in pos.iter().enumerate() {
                    let t = self.target_of(cp);
                    let instant = self.instant;
                    let v = &mut self.views[id];
                    v.z = cp.z;
                    if instant {
                        v.cur = t;
                        v.anim = None;
                        v.target = t;
                    } else if v.target != t {
                        v.anim = Some(Anim { from: v.cur, to: t, t0: now, dur });
                        v.target = t;
                    }
                }
            }
            self.dirty = false;
            self.instant = false;
        }
        for v in &mut self.views {
            if let Some(a) = v.anim {
                let t = ((now - a.t0) / a.dur) as f32;
                if t <= 0.0 {
                    v.cur = a.from;
                } else if t >= 1.0 {
                    v.cur = a.to;
                    v.anim = None;
                } else {
                    v.cur = Vis::lerp(a.from, a.to, ease_out(t));
                }
            }
        }
    }

    fn deal_animation(&mut self) {
        let Some(p) = &self.play else { return };
        let (pos, _) = layout::layout(&p.game, &self.geo);
        let (ox, oy) = layout::deal_origin(&p.game, &self.geo);
        let origin = Vis { x: ox, y: oy + self.table_y, rot: 0.0, face: 0.0 };
        let order = layout::deal_order(&p.game);
        let step = if self.prog.settings.reduce_motion { 0.012 } else { 0.034 };
        let dur = self.motion() + 0.08;
        let targets: Vec<(Vis, i32)> = pos.iter().map(|cp| (self.target_of(cp), cp.z)).collect();
        for (id, (t, z)) in targets.into_iter().enumerate() {
            let v = &mut self.views[id];
            v.z = z;
            v.target = t;
            v.cur = t;
            v.anim = None;
        }
        for (i, &c) in order.iter().enumerate() {
            let v = &mut self.views[c as usize];
            v.cur = origin;
            v.anim = Some(Anim { from: origin, to: v.target, t0: self.now + i as f64 * step, dur });
        }
        self.dirty = false;
        self.instant = false;
    }

    // ---------- moves ----------

    pub fn do_move(&mut self, mv: Move, silent: bool, from_auto: bool) -> bool {
        let now = self.now;
        let Some(p) = self.play.as_mut() else { return false };
        if p.finished || !p.game.is_legal(&mv) {
            if !silent {
                self.sfx(Sfx::Invalid);
            }
            return false;
        }
        p.history.push(p.game.clone());
        if p.history.len() > 400 {
            p.history.remove(0);
        }
        let res = p.game.apply(&mv);
        if let Some(before) = p.history.last() {
            p.feats.observe(before, &mv, &p.game);
        }
        // the Solver's golden path: following it keeps the plan, leaving it
        // means a new plan (and a tip, as the player strayed)
        let on_path = self.solver_line.first().is_some_and(|&m| same_move(m, mv));
        let strayed = !on_path && !from_auto && self.prog.settings.k_solver && !self.solver_line.is_empty();
        if on_path {
            self.solver_line.remove(0);
        } else {
            self.solver_line.clear();
        }
        let Some(p) = self.play.as_mut() else { return false };
        let first = !p.started;
        p.started = true;
        p.start_timer(now);
        p.sel = None;
        p.hint_ids.clear();
        p.hint_stock = false;
        p.hint_hold = false;
        self.solver_gen += 1;
        let kind = p.kind();
        if first {
            self.prog.record_start(kind);
        }
        if on_path && self.prog.settings.k_solver {
            // no new search needed: highlight the next golden move straight away
            self.solver_done = self.solver_gen;
            if let Some(&next) = self.solver_line.first() {
                self.show_move(next, true);
            }
        } else if strayed {
            self.toast(Icon::Key, "Off the Solver's path", "Follow the golden cards. The Solver is working out a new plan.", false, true);
        }
        let is_draw = matches!(mv, Move::K(klondike::Move::Draw) | Move::P(pyramid::Move::Draw) | Move::T(tripeaks::Move::Draw));
        // the rising tone starts again from the bottom each time a card comes from the deck
        // (a Pyramid King clearing alone keeps a fixed note and doesn't move the run)
        let pitched = matches!(mv, Move::P(pyramid::Move::Pair(..)) | Move::K(klondike::Move::Move { to: klondike::To::Found, .. }));
        let run = {
            let p = self.play.as_mut().unwrap();
            if is_draw {
                p.sound_run = 0;
            }
            let r = p.sound_run;
            if pitched && !is_draw {
                p.sound_run = p.sound_run.saturating_add(1);
            }
            r
        };
        let p = self.play.as_ref().unwrap();
        if is_draw {
            self.sfx(if res.recycle { Sfx::Slide } else { Sfx::Flip });
        } else {
            match (&p.game, mv) {
                (Game::Klondike(st), Move::K(klondike::Move::Move { to, .. })) => {
                    let _ = st;
                    if to == klondike::To::Found {
                        self.sfx(Sfx::Foundation(run));
                    } else {
                        self.sfx(Sfx::Place);
                    }
                    if !res.flipped.is_empty() {
                        self.later(0.12, Event::Sound(Sfx::Flip));
                    }
                }
                (Game::Pyramid(_), Move::P(pyramid::Move::King(_))) => self.sfx(Sfx::Pair(0)),
                (Game::Pyramid(_), _) => self.sfx(Sfx::Pair(run)),
                (Game::Tripeaks(st), _) => {
                    self.sfx(Sfx::Streak(st.streak.min(255) as u8));
                    if res.peak {
                        self.later(0.15, Event::Sound(Sfx::Peak));
                    }
                }
                _ => {}
            }
        }
        self.dirty = true;
        self.after_move(from_auto);
        true
    }

    fn finish_ctx(&self, won: bool, secs: u32, final_score: i32, base: i32) -> Finish {
        let p = self.play.as_ref().unwrap();
        let (pyramid_pass, best_streak, peaks_cleared, stock_left) = match &p.game {
            Game::Pyramid(s) => (s.pass, 0, 0, s.stock.len()),
            Game::Tripeaks(s) => (0, s.best_streak, s.peaks_cleared, s.stock.len()),
            Game::Klondike(s) => (0, 0, 0, s.stock.len()),
        };
        Finish {
            game: p.kind(),
            won,
            seconds: secs,
            final_score,
            moves: p.game.moves(),
            difficulty: p.game.difficulty(),
            used_undo: p.game.used_undo(),
            pyramid_pass,
            best_streak,
            peaks_cleared,
            stock_left,
            score_before_bonus: base,
            feats: p.feats.clone(),
            challenge: p.obj.as_ref().filter(|o| self.objective_done(o)).and_then(|o| match o.kind {
                ObjKind::Challenge(t) => Some(t),
                _ => None,
            }),
            round: p.round,
            draw3: matches!(&p.game, Game::Klondike(s) if s.draw_count == 3),
            cleared: p.game.cleared(),
        }
    }

    fn after_move(&mut self, from_auto: bool) {
        let now = self.now;
        let p = self.play.as_ref().unwrap();
        if p.game.is_won() {
            self.persist();
            self.later(0.38, Event::Finish);
            return;
        }
        let secs = p.elapsed(now).round() as u32;
        let score = p.game.score();
        // streak and peak goals complete the moment they are reached
        if let Some(o) = &p.obj {
            if !o.target.needs_finish() && !self.objective_done(o) {
                let f = self.finish_ctx(false, secs, score, score);
                if o.target.met(&f) {
                    // the goal is reached: the game ends and the results open
                    self.persist();
                    self.later(0.38, Event::Finish);
                    return;
                }
            }
        }
        if self.play.as_ref().unwrap().kind() == GameKind::Tripeaks {
            self.unlock(false, secs, score, false);
        }
        let p = self.play.as_ref().unwrap();
        if let Game::Klondike(st) = &p.game {
            if !from_auto && !p.auto && self.prog.settings.auto_complete && klondike::can_auto_complete(st) {
                self.play.as_mut().unwrap().auto = true;
                self.toast(Icon::Play, "Finishing up", "Sending every card home…", false, true);
                self.later(0.25, Event::AutoStep);
            }
        }
        let p = self.play.as_ref().unwrap();
        if !p.stuck_told && p.game.is_stuck() {
            self.play.as_mut().unwrap().stuck_told = true;
            self.later(0.5, Event::Stuck);
        }
        self.persist();
    }

    /// The solver has shown moves in the game being played.
    pub fn solver_used(&self) -> bool {
        self.play.as_ref().is_some_and(|p| p.solver_used)
    }

    pub fn objective_done(&self, o: &Objective) -> bool {
        match o.kind {
            ObjKind::Challenge(_) => self.prog.challenge_done(&o.date, o.slot()),
            ObjKind::Event(s) => self.prog.event_stage(&o.date) > s,
        }
    }

    fn auto_step(&mut self) {
        let Some(p) = &self.play else { return };
        let Game::Klondike(st) = &p.game else { return };
        if p.finished {
            self.play.as_mut().unwrap().auto = false;
            return;
        }
        match klondike::auto_step(st) {
            Some(mv) => {
                self.do_move(Move::K(mv), true, true);
                if self.play.as_ref().unwrap().game.is_won() {
                    self.play.as_mut().unwrap().auto = false;
                } else {
                    let d = if self.prog.settings.reduce_motion { 0.04 } else { 0.095 };
                    self.later(d, Event::AutoStep);
                }
            }
            None => self.play.as_mut().unwrap().auto = false,
        }
    }

    /// Records the current challenge or event stage as done and awards its XP.
    /// Returns (description, event name if the whole event is now finished).
    fn complete_objective(&mut self, quiet: bool) -> Option<(String, Option<&'static str>)> {
        let now = self.now;
        let p = self.play.as_ref()?;
        let o = p.obj.clone()?;
        if self.objective_done(&o) {
            return None;
        }
        let rec = DailyRecord { score: p.total(), seconds: p.elapsed(now).round() as u32 };
        let (secs, score) = (rec.seconds, rec.score);
        let mut xp = o.xp;
        let mut event_done = None;
        let desc = match o.kind {
            ObjKind::Challenge(t) => {
                self.prog.mark_challenge(&o.date, o.slot(), rec);
                format!("{} challenge complete", t.label())
            }
            ObjKind::Event(st) => {
                if self.prog.mark_event_stage(&o.date, st) {
                    xp += season::EVENT_BONUS_XP;
                    event_done = Some(self.prog.event(&o.date).name);
                }
                format!("Event stage {} complete", st + 1)
            }
        };
        self.give_xp(xp, quiet);
        if !quiet {
            self.sfx(Sfx::Achievement);
            let text = match event_done {
                Some(n) => format!("{n} finished! Trophy earned · +{xp} XP"),
                None => format!("Crown earned · +{xp} XP"),
            };
            self.toast(Icon::Crown, &format!("{desc}!"), &text, true, false);
        }
        self.unlock(false, secs, score, quiet);
        Some((desc, event_done))
    }

    /// Adds XP and announces a new level.
    /// Adds XP to the game being played (the APK levels each game on its own; the
    /// player level shown in the header is the best of the three). Returns the new
    /// level when the game levelled up.
    fn give_xp(&mut self, xp: u64, quiet: bool) -> Option<u32> {
        if xp == 0 {
            return None;
        }
        let k = self.play.as_ref().map(|p| p.kind())?;
        self.prog.xp += xp;
        let (ga, gb) = self.prog.add_game_xp(k, xp);
        if gb <= ga {
            return None;
        }
        let title = format!("{} level {gb}!", k.name());
        let text = format!("You are a {} {}.", k.name(), season::game_level_title(k, gb));
        if quiet {
            self.later(3.0, Event::Toast(Toast { title, text, icon: Icon::Trophy, gold: true, t0: 0.0, dur: 3.4 }));
        } else {
            self.toast(Icon::Trophy, &title, &text, true, false);
        }
        Some(gb)
    }

    fn unlock(&mut self, won: bool, secs: u32, final_score: i32, quiet: bool) -> Vec<&'static Achievement> {
        let base = self.play.as_ref().map_or(final_score, |p| p.game.score());
        let f = self.finish_ctx(won, secs, final_score, base);
        let list = check_achievements(&mut self.prog, Some(&f), self.today, unix_now());
        if quiet {
            if !list.is_empty() {
                self.later(2.2, Event::Sound(Sfx::Achievement));
            }
        } else {
            for (i, a) in list.iter().enumerate() {
                let d = 0.4 + i as f64 * 0.9;
                self.later(d, Event::Sound(Sfx::Achievement));
                self.later(d, Event::Toast(Toast { title: "Victory unlocked!".into(), text: format!("{} · +{} pts", a.name, a.points()), icon: Icon::Medal, gold: true, t0: 0.0, dur: 3.6 }));
            }
        }
        list
    }

    pub fn finish(&mut self, won: bool) {
        let now = self.now;
        let Some(p) = self.play.as_mut() else { return };
        if p.finished {
            return;
        }
        p.pause(now);
        p.finished = true;
        p.won = won;
        // a live goal ends the game before the board is cleared
        let solved = won && p.game.is_won();
        let goal = won && !solved;
        let secs = (p.elapsed(now).round() as u32).max(1);
        let kind = p.kind();
        let bonus = if solved {
            match kind {
                // Vegas pays per card only, no time bonus
                GameKind::Klondike if matches!(&p.game, Game::Klondike(s) if s.scoring.is_vegas()) => 0,
                GameKind::Klondike => ((70000.0 / (secs.max(30) as f64)).round() as i32) * 10,
                GameKind::Pyramid => (300 - secs as i32).max(0) * 2,
                GameKind::Tripeaks => (180 - secs as i32).max(0) * 5,
            }
        } else {
            0
        };
        let base = p.game.score();
        match &mut p.game {
            Game::Klondike(s) => s.score += bonus,
            Game::Pyramid(s) => s.score += bonus,
            Game::Tripeaks(s) => s.score += bonus,
        }
        let total = p.game.score();
        if let Game::Klondike(s) = &p.game {
            if s.scoring == klondike::Scoring::Cumulative {
                self.prog.vegas_bank += total as i64;
            }
        }
        let p = self.play.as_mut().unwrap();
        let moves = p.game.moves();
        let difficulty = p.game.difficulty();
        let (round, carry) = (p.round, p.carry);
        let has_obj = p.obj.is_some();
        let prev_best = self.prog.stats(kind).best_score;
        // as in the APK, using the Solver costs nothing: the game counts in the
        // statistics and pays its XP like any other win
        self.prog.record_result(kind, solved, secs, carry + total);
        let level_before = self.prog.level().level;
        let game_level_before = self.prog.game_level(kind).level;
        let mut xp = 0;
        // Pyramid / TriPeaks pay the set's XP when its last board is cleared
        let boards = self.play.as_ref().unwrap().boards.max(1);
        let set_done = kind == GameKind::Klondike || round >= boards as u32;
        if solved && set_done {
            let draw3 = matches!(&self.play.as_ref().unwrap().game, Game::Klondike(s) if s.draw_count == 3);
            let w = season::win_xp(kind, difficulty, draw3, if has_obj { 1 } else { boards });
            xp += w;
            self.give_xp(w, true);
        }
        let mut obj_done = None;
        let mut event_done = None;
        if let Some(o) = self.play.as_ref().unwrap().obj.clone() {
            if won && !self.objective_done(&o) {
                let f = self.finish_ctx(true, secs, total, base);
                if o.target.met(&f) {
                    if let Some((d, e)) = self.complete_objective(true) {
                        xp += o.xp + if e.is_some() { season::EVENT_BONUS_XP } else { 0 };
                        obj_done = Some(d);
                        event_done = e;
                    }
                }
            }
        }
        // an event stage was just cleared: offer the next one straight away
        let next_stage = match self.play.as_ref().unwrap().obj.as_ref() {
            Some(o) if obj_done.is_some() && matches!(o.kind, ObjKind::Event(_)) => {
                let st = self.prog.event_stage(&o.date) as usize;
                self.prog.event(&o.date).stages.get(st).cloned()
            }
            _ => None,
        };
        let challenge_day = match self.play.as_ref().unwrap().obj.as_ref() {
            Some(o) if matches!(o.kind, ObjKind::Challenge(_)) => tstrio_core::progress::Date::parse(&o.date),
            _ => None,
        };
        let unlocked = self.unlock(solved, secs, total, true);
        let level_after = self.prog.level().level;
        // the player level is the best game level, so its level-up is the game's
        let _ = (level_before, level_after);
        let level_up = None;
        let game_level_after = self.prog.game_level(kind).level;
        let game_level_up = (game_level_after > game_level_before).then_some(game_level_after);
        if has_obj {
            store::set_saved_obj(&mut self.prog, None);
        } else {
            store::set_saved(&mut self.prog, None);
        }
        if self.script.is_none() {
            store::save(&self.prog);
        }
        if won {
            self.sfx(Sfx::Win);
            self.celebrate();
            let can_next = kind != GameKind::Klondike && !set_done && !goal;
            let info = WinInfo { kind, difficulty, secs, base, bonus, moves, unlocked, obj_done, event_done, xp, level_up, game_level_up, best: carry + total > prev_best, round, carry, boards, can_next, goal, next_stage, challenge_day };
            // the results open as the last cards leave the screen
            let show_at = CELEBRATE_FORM + CELEBRATE_HOLD + CELEBRATE_EXIT_SPREAD + CELEBRATE_EXIT_DUR * 0.6;
            self.later(if self.prog.settings.reduce_motion { 0.4 } else { show_at }, Event::Win(info));
        }
    }

    /// After the pattern is shown, every card flies outwards off the screen,
    /// sweeping round from the top.
    fn celebrate_exit(&mut self) {
        if !self.celebrating_until.is_infinite() {
            return; // a new game started meanwhile
        }
        let (w, h) = (self.ui.w, self.ui.h);
        let (cw, ch) = (self.geo.w, self.geo.h);
        let cx = w / 2.0;
        let cy = self.table_y + (h - tool_bar_h(w) - self.table_y) / 2.0;
        let far = (w * w + h * h).sqrt() * 0.75 + cw.max(ch) * 1.5;
        let now = self.now;
        for (id, v) in self.views.iter_mut().enumerate() {
            let (px, py) = (v.cur.x + cw / 2.0, v.cur.y + ch / 2.0);
            let (mut dx, mut dy) = (px - cx, py - cy);
            let len = (dx * dx + dy * dy).sqrt();
            if len < 1.0 {
                // a card right in the middle leaves along its own fixed direction
                let a = id as f32 * 2.399;
                (dx, dy) = (a.cos(), a.sin());
            } else {
                (dx, dy) = (dx / len, dy / len);
            }
            // sweep clockwise from the top
            let sweep = (dx.atan2(-dy) + std::f32::consts::PI) / std::f32::consts::TAU;
            let spin = if id % 2 == 0 { 160.0 } else { -160.0 };
            let to = Vis { x: px + dx * far - cw / 2.0, y: py + dy * far - ch / 2.0, rot: v.cur.rot + spin, face: v.cur.face };
            v.anim = Some(Anim { from: v.cur, to, t0: now + sweep as f64 * CELEBRATE_EXIT_SPREAD, dur: CELEBRATE_EXIT_DUR });
            v.target = to;
        }
    }

    pub fn celebrate(&mut self) {
        if self.prog.settings.reduce_motion {
            return;
        }
        let (w, h) = (self.ui.w, self.ui.h);
        let colors = ["#ffd75e", "#ffffff", "#7ef0d8", "#ff7aa8", "#a58bff", "#ffb347"];
        let mut seed = 0x1234_5678u32 ^ (self.now * 1000.0) as u32 ^ random_seed();
        let mut rnd = move || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as f32 / u32::MAX as f32
        };
        // a different card pattern each win (scripted pictures may ask for one)
        let forced = self.script.as_ref().and(std::env::var("TSTRIO_CELEBRATION").ok()).and_then(|v| v.parse::<usize>().ok());
        let pattern = forced.map_or_else(|| celebrate::pick(self.last_celebration, rnd()), |p| p % celebrate::COUNT);
        self.last_celebration = pattern;
        let bottom = h - tool_bar_h(w);
        let spots = celebrate::spots(pattern, 0.0, self.table_y, w, bottom - self.table_y, self.geo.w, self.geo.h);
        for (id, sp) in spots.iter().enumerate() {
            let to = Vis { x: sp.x - self.geo.w / 2.0, y: sp.y - self.geo.h / 2.0, rot: sp.rot, face: 1.0 };
            let now = self.now;
            let v = &mut self.views[id];
            v.anim = Some(Anim { from: v.cur, to, t0: now + sp.order as f64 * 0.018, dur: 0.9 });
            v.target = to;
            v.z = 600 + sp.order as i32;
        }
        // the cards stay off the table until the next deal (set_game resets this)
        self.celebrating_until = f64::INFINITY;
        self.later(CELEBRATE_FORM + CELEBRATE_HOLD, Event::CelebrateExit);
        for i in 0..180 {
            let c = rgba(colors[i % colors.len()], 1.0);
            self.confetti.push(Particle {
                x: rnd() * w,
                y: -20.0 - rnd() * h * 0.5,
                vx: (rnd() - 0.5) * 120.0,
                vy: 80.0 + rnd() * 160.0,
                rot: rnd() * 6.0,
                vr: (rnd() - 0.5) * 10.0,
                w: 6.0 + rnd() * 6.0,
                h: 3.0 + rnd() * 4.0,
                color: c,
                t0: self.now + rnd() as f64 * 0.8,
            });
        }
    }

    pub fn undo(&mut self) {
        let Some(p) = self.play.as_mut() else { return };
        if p.history.is_empty() || p.finished || p.auto {
            self.sfx(Sfx::Invalid);
            return;
        }
        p.game = p.history.pop().unwrap();
        p.game.set_used_undo();
        self.solver_line.clear();
        let Some(p) = self.play.as_mut() else { return };
        p.stuck_told = false;
        // step the rising tone back with the move
        p.sound_run = p.sound_run.saturating_sub(1);
        p.sel = None;
        p.hint_ids.clear();
        p.hint_stock = false;
        p.hint_hold = false;
        self.solver_gen += 1;
        self.sfx(Sfx::Undo);
        self.dirty = true;
        self.persist();
    }

    pub fn hint(&mut self) {
        let Some(p) = self.play.as_mut() else { return };
        if p.finished {
            return;
        }
        let Some(mv) = p.game.hint() else {
            // nothing to suggest: offer the way out (Solver, Undo, Restart, New game)
            self.sfx(Sfx::Invalid);
            if self.modal.is_none() {
                self.open_modal(Modal::Stuck);
            }
            return;
        };
        self.show_move(mv, false);
        self.sfx(Sfx::Hint);
    }

    /// Solver option (every game): keeps the next move of a solution highlighted.
    /// The solver runs on a thread; its answer is used only if the position
    /// has not changed meanwhile.
    pub fn run_solver(&mut self) {
        let on = self.prog.settings.k_solver;
        let Some(p) = &self.play else { return };
        if !on || self.home || p.finished || p.auto || self.pending.is_some() {
            return;
        }
        if !p.solver_used {
            // the solution is on screen from here on (shown on the win box; rewards are unchanged, as in the APK)
            self.play.as_mut().unwrap().solver_used = true;
            self.persist();
            return;
        }
        let Some(p) = &self.play else { return };
        if let Some((gen, rx)) = &self.solver_req {
            match rx.try_recv() {
                Ok(ans) => {
                    let gen = *gen;
                    self.solver_req = None;
                    if gen == self.solver_gen {
                        if ans.from_start {
                            self.solver_restart();
                        } else if ans.rewind > 0 {
                            self.solver_rewind(ans.rewind);
                        }
                        self.solver_done = self.solver_gen;
                        self.solver_line = ans.line;
                        if let Some(&m) = self.solver_line.first() {
                            self.show_move(m, true);
                        } else {
                            // no winning line anywhere in this game: say so rather than stay silent
                            self.sfx(Sfx::Invalid);
                            self.toast(Icon::Key, "No win on this deal", "The Solver can't find a way to win from here. Restart or deal a new game.", false, false);
                        }
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.solver_req = None,
                Err(_) => {}
            }
            return;
        }
        if self.solver_done == self.solver_gen {
            return;
        }
        let g = p.game.clone();
        let back: Vec<Game> = p.history.iter().rev().cloned().collect();
        let start = p.initial.clone();
        let (tx, rx) = channel();
        let spawned = std::thread::Builder::new().stack_size(64 << 20).spawn(move || {
            let _ = tx.send(solver_search(&g, &back, Some(&start)));
        });
        if spawned.is_ok() {
            self.solver_req = Some((self.solver_gen, rx));
        }
    }

    /// Takes back `n` moves at once, to where the Solver can still win.
    fn solver_rewind(&mut self, n: usize) {
        let Some(p) = self.play.as_mut() else { return };
        let n = n.min(p.history.len());
        if n == 0 {
            return;
        }
        let at = p.history.len() - n;
        p.game = p.history[at].clone();
        p.history.truncate(at);
        p.game.set_used_undo();
        p.stuck_told = false;
        p.sel = None;
        self.solver_gen += 1;
        self.sfx(Sfx::Undo);
        self.dirty = true;
        let s = if n == 1 { "" } else { "s" };
        self.toast(Icon::Undo, "Solver rewound", &format!("Took back {n} move{s} to where this deal can still be won."), false, true);
        self.persist();
    }

    /// Back to the deal's first position (when the undo history can't reach a winnable spot).
    fn solver_restart(&mut self) {
        let Some(p) = self.play.as_mut() else { return };
        p.game = p.initial.clone();
        p.history.clear();
        p.game.set_used_undo();
        p.stuck_told = false;
        p.sel = None;
        self.solver_gen += 1;
        self.sfx(Sfx::Undo);
        self.dirty = true;
        self.toast(Icon::Undo, "Solver rewound", "Back to the start of this deal. Follow the golden cards to win.", false, true);
        self.persist();
    }

    /// Highlights the cards (or the stock) a move uses.
    fn show_move(&mut self, mv: Move, hold: bool) {
        let now = self.now;
        let Some(p) = self.play.as_mut() else { return };
        if !p.game.is_legal(&mv) {
            return;
        }
        let mut ids = vec![];
        let mut stock = false;
        match (&p.game, mv) {
            (Game::Klondike(st), Move::K(klondike::Move::Move { from, to })) => {
                if let Some(cs) = klondike::pickup(st, from) {
                    ids.extend(cs);
                }
                match to {
                    klondike::To::Tab(t) => ids.extend(st.tableau[t].last().copied()),
                    klondike::To::Found => {
                        if let Some(&c) = ids.first() {
                            ids.extend(st.foundations[tstrio_core::cards::suit(c)].last().copied());
                        }
                    }
                }
            }
            (Game::Pyramid(st), Move::P(pyramid::Move::King(a))) => ids.extend(pyramid::card_at(st, a)),
            (Game::Pyramid(st), Move::P(pyramid::Move::Pair(a, b))) => {
                ids.extend(pyramid::card_at(st, a));
                ids.extend(pyramid::card_at(st, b));
            }
            (Game::Tripeaks(st), Move::T(tripeaks::Move::Play(pos))) => {
                ids.push(st.cards[pos]);
                ids.extend(st.waste.last().copied());
            }
            _ => stock = true,
        }
        p.hint_ids = ids;
        p.hint_stock = stock;
        p.hint_t = now;
        p.hint_hold = hold;
    }

    pub fn tap_stock(&mut self) {
        let Some(p) = &self.play else { return };
        if p.finished || p.auto {
            return;
        }
        let mv = match p.game {
            Game::Klondike(_) => Move::K(klondike::Move::Draw),
            Game::Pyramid(_) => Move::P(pyramid::Move::Draw),
            Game::Tripeaks(_) => Move::T(tripeaks::Move::Draw),
        };
        if !self.do_move(mv, true, false) {
            self.sfx(Sfx::Invalid);
        }
    }

    pub fn saved(&self) -> Option<Saved> {
        store::saved_game(&self.prog)
    }

    pub fn reset_progress(&mut self) {
        let settings = self.prog.settings.clone();
        self.prog = Progress { settings, system: tstrio_core::progress::SYSTEM, ..Default::default() };
        self.persist();
    }

    /// Rasterises the three menu tile illustrations (300×400 art) at `px` wide.
    pub fn ensure_tiles(&mut self, px: u32) {
        let px = px.clamp(64, 1200);
        if self.tile_tex.as_ref().is_some_and(|(p, _)| *p == px) {
            return;
        }
        let ph = (px as f32 * 4.0 / 3.0).round() as u32;
        let v = (0..3).map(|i| art::texture(&art::tile_svg(i), px, ph)).collect();
        self.tile_tex = Some((px, v));
    }

    pub fn ensure_thumbs(&mut self, px: u32) {
        if self.thumbs.as_ref().is_some_and(|(p, _)| *p == px) {
            return;
        }
        let ph = (px as f32 * 1.4).round() as u32;
        let v = art::BACKS.iter().map(|b| art::texture(&art::back_svg(b.key), px, ph)).collect();
        self.thumbs = Some((px, v));
    }


}

/// The Solver's search. A winning line from the position if there is one;
/// otherwise the latest earlier position (newest first in `back`) that can
/// still be won, with how many moves to take back; failing both, the
/// best-looking single move.
fn solver_search(g: &Game, back: &[Game], start: Option<&Game>) -> SolverAnswer {
    if let Some(line) = g.solve(60_000).filter(|l| !l.is_empty()) {
        return SolverAnswer { line, rewind: 0, from_start: false };
    }
    for (i, earlier) in back.iter().enumerate().take(SOLVER_REWIND_LIMIT) {
        if let Some(line) = earlier.solve(SOLVER_REWIND_BUDGET).filter(|l| !l.is_empty()) {
            return SolverAnswer { line, rewind: i + 1, from_start: false };
        }
    }
    // the oldest kept position (the deal's start, which was proven winnable)
    if let Some(first) = back.last() {
        if let Some(line) = first.solve(200_000).filter(|l| !l.is_empty()) {
            return SolverAnswer { line, rewind: back.len(), from_start: false };
        }
    }
    // undo history is not kept when the app closes: go back to the deal's start,
    // which every deal is proven winnable from
    if let Some(line) = start.and_then(|s| s.solve(400_000)).filter(|l| !l.is_empty()) {
        return SolverAnswer { line, rewind: back.len().max(1), from_start: true };
    }
    SolverAnswer { line: g.hint().into_iter().collect(), rewind: 0, from_start: false }
}

/// The same play, whichever order a Pyramid pair's two cards were picked in.
fn same_move(a: Move, b: Move) -> bool {
    match (a, b) {
        (Move::P(pyramid::Move::Pair(x, y)), Move::P(pyramid::Move::Pair(u, v))) => (x, y) == (u, v) || (x, y) == (v, u),
        _ => a == b,
    }
}

#[cfg(test)]
mod solver_tests {
    use super::*;
    use tstrio_core::{Difficulty, GameKind};

    /// Play a deal into a dead end, then check the Solver rewinds to a position
    /// it can still win from, and that its golden line really wins from there.
    #[test]
    fn solver_rewinds_to_a_winnable_position() {
        let mut checked = 0;
        for seed in 1..400u32 {
            let (start, _) = Game::new(GameKind::Pyramid, seed, Difficulty::Hard);
            // a careless player: always the first legal pair, else draw
            let mut g = start.clone();
            let mut history = vec![];
            while !g.is_won() && !g.is_stuck() && history.len() < 300 {
                let Game::Pyramid(st) = &g else { break };
                let m = match pyramid::legal_moves(st).first() {
                    Some(&m) => Move::P(m),
                    None if pyramid::can_draw(st) => Move::P(pyramid::Move::Draw),
                    None => break,
                };
                history.push(g.clone());
                g.apply(&m);
            }
            if !g.is_stuck() || g.solve(60_000).is_some() {
                continue;
            }
            let back: Vec<Game> = history.iter().rev().cloned().collect();
            let ans = solver_search(&g, &back, Some(&start));
            assert!(ans.rewind > 0, "seed {seed}: a dead end must rewind");
            let mut r = history[history.len() - ans.rewind].clone();
            for m in &ans.line {
                assert!(r.is_legal(m), "seed {seed}: golden move not legal");
                r.apply(m);
            }
            assert!(r.is_won(), "seed {seed}: golden line does not win");
            checked += 1;
            if checked >= 5 {
                break;
            }
        }
        assert!(checked >= 3, "only {checked} dead ends found");
    }

    /// A real report: an Easy TriPeaks daily resumed after closing the app (no undo
    /// history), stuck with one card left. The Solver must go back to the start and win.
    #[test]
    fn solver_recovers_a_resumed_dead_end() {
        let g: Game = serde_json::from_str(r#"{"Tripeaks": {"best_streak": 4, "cards": [42, 32, 1, 18, 7, 2, 37, 29, 40, 36, 51, 21, 50, 4, 43, 0, 46, 12, 47, 33, 34, 44, 3, 49, 26, 20, 6, 19], "difficulty": "easy", "moves": 50, "peaks_cleared": 2, "removed": [true, true, false, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true], "score": 3550, "seed": 3662559895, "stock": [], "streak": 0, "used_undo": false, "waste": [8, 33, 47, 20, 34, 16, 10, 30, 44, 6, 46, 21, 24, 36, 17, 3, 39, 51, 50, 49, 27, 26, 14, 0, 28, 29, 4, 18, 43, 13, 31, 19, 7, 45, 41, 42, 2, 11, 12, 37, 15, 40, 38, 35, 5, 32, 23, 22, 48, 25, 9], "wrap": true}}"#).unwrap();
        let start: Game = serde_json::from_str(r#"{"Tripeaks": {"best_streak": 0, "cards": [42, 32, 1, 18, 7, 2, 37, 29, 40, 36, 51, 21, 50, 4, 43, 0, 46, 12, 47, 33, 34, 44, 3, 49, 26, 20, 6, 19], "difficulty": "easy", "moves": 0, "peaks_cleared": 0, "removed": [false, false, false, false, false, false, false, false, false, false, false, false, false, false, false, false, false, false, false, false, false, false, false, false, false, false, false, false], "score": 0, "seed": 3662559895, "stock": [9, 25, 48, 22, 23, 5, 35, 38, 15, 11, 41, 45, 31, 13, 28, 14, 27, 39, 17, 24, 30, 10, 16], "streak": 0, "used_undo": false, "waste": [8], "wrap": true}}"#).unwrap();
        assert!(g.is_stuck());
        let ans = solver_search(&g, &[], Some(&start));
        assert!(ans.from_start, "must go back to the deal's start");
        let mut r = start.clone();
        for m in &ans.line {
            assert!(r.is_legal(m), "golden move not legal");
            r.apply(m);
        }
        assert!(r.is_won(), "golden line does not win");
    }
}
