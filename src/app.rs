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
use std::sync::mpsc::Receiver;

/// Win celebration timing (seconds): cards fly into the pattern one after another,
/// hold it, then sweep off the screen.
pub const CELEBRATE_FORM: f64 = 52.0 * 0.018 + 0.9;
pub const CELEBRATE_HOLD: f64 = 0.6;
pub const CELEBRATE_EXIT_SPREAD: f64 = 0.55;
pub const CELEBRATE_EXIT_DUR: f64 = 0.75;

/// A phone held sideways has no height to spare: its controls stand in a rail down each
/// side, this wide, and the cards get the full height between them (0 on other screens).
pub fn rail_w(w: f32, h: f32) -> f32 {
    if w >= 640.0 && h < 500.0 {
        (w * 0.15).clamp(100.0, 124.0)
    } else {
        0.0
    }
}

/// Height of the floating controls along the top of a game (back, game, score).
pub fn hud_h(w: f32, h: f32) -> f32 {
    if rail_w(w, h) > 0.0 {
        8.0
    } else if w < 640.0 {
        66.0
    } else {
        82.0
    }
}
/// Height of the floating dock along the bottom of a game, with the gap under it.
pub fn tool_bar_h(w: f32, h: f32) -> f32 {
    if rail_w(w, h) > 0.0 {
        8.0
    } else if w < 640.0 {
        76.0
    } else {
        88.0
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
    /// starts gently as well as ending gently, for the long way off the table
    pub glide: bool,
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
    /// the moves between them: `moves[i]` leads on from `history[i]`
    pub moves: Vec<Move>,
    /// the start of the history is missing (a save from before moves were kept)
    pub gap: bool,
    /// the Solver's plan for this deal
    pub guide: crate::guide::Guide,
    pub started: bool,
    pub finished: bool,
    pub won: bool,
    pub elapsed_base: f64,
    pub run_from: Option<f64>,
    /// the clock was stopped by "How to play"
    pub help_paused: bool,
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
    /// auto-complete would win from here (None = not worked out since the last move)
    pub can_finish: Option<bool>,
    pub finish_told: bool,
    pub hint_ids: Vec<u8>,
    pub hint_stock: bool,
    /// the empty place the hinted card goes to
    pub hint_slot: Option<layout::SlotKind>,
    pub hint_t: f64,
    /// the highlight is the solver's standing suggestion (no fade-out)
    pub hint_hold: bool,
    pub shake: Option<(u8, f64)>,
    /// the "No more moves" box was already shown for this position
    pub stuck_told: bool,
    /// Rising-tone counter for pairs (Pyramid) and foundation moves (Klondike);
    /// back to the lowest note whenever a card is drawn from the deck.
    pub sound_run: u8,
    /// the Solver showed moves in this deal: the win counts, but earns no feats or mode wins
    pub solver_used: bool,
    /// hints asked for on this board
    pub hints: u32,
    /// skill feats so far this board (skill awards)
    pub feats: tstrio_core::feats::Feats,
}

impl Play {
    /// A board as dealt (`initial`), standing at `game`.
    pub fn new(game: Game, initial: Game) -> Play {
        Play {
            game,
            history: vec![],
            moves: vec![],
            gap: false,
            guide: Default::default(),
            started: false,
            finished: false,
            won: false,
            elapsed_base: 0.0,
            run_from: None,
            help_paused: false,
            obj: None,
            initial,
            round: 1,
            carry: 0,
            boards: 1,
            sel: None,
            auto: false,
            can_finish: None,
            finish_told: false,
            hint_ids: vec![],
            hint_stock: false,
            hint_slot: None,
            hint_t: -10.0,
            hint_hold: false,
            shake: None,
            stuck_told: false,
            sound_run: 0,
            solver_used: false,
            hints: 0,
            feats: Default::default(),
        }
    }
    pub fn elapsed(&self, now: f64) -> f64 {
        self.elapsed_base + self.run_from.map_or(0.0, |t| now - t)
    }
    /// The id of the daily challenge or event stage this game is for.
    pub fn goal(&self) -> Option<String> {
        self.obj.as_ref().map(|o| o.id())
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
    pub fn clear_hint(&mut self) {
        self.hint_ids.clear();
        self.can_finish = None;
        self.hint_stock = false;
        self.hint_slot = None;
        self.hint_hold = false;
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
    /// it was the last of the day's challenges, or of its event
    pub grand: Option<crate::grand::Grand>,
    pub xp: u64,
    /// a daily challenge or event stage was cleared without meeting its goal:
    /// the goal, and what was missing
    pub missed: Option<(String, String)>,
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
    /// how to play: `pos` slides after `page`; `first` when offered before a first game
    Help { kind: GameKind, page: usize, pos: f32, first: bool },
    /// the group shown (see `screens::SETTINGS`)
    Settings { tab: usize, confirm_reset: bool },
    Stats,
    Achievements { tab: usize },
    Calendar { y: i32, m: u32, sel: Date },
    Win(WinInfo),
    Stuck,
    /// the Solver found this position lost: go back, or play on?
    Rescue,
    /// level picker for a new deal of this game
    NewGame(GameKind),
    /// the same choices from the home screen: OK keeps them for the next Play
    Options(GameKind),
    /// those choices would end the game in progress: sure?
    ConfirmOptions(Draft),
    /// who is playing? `erase`: asking whether to erase this player
    Players { erase: Option<usize> },
    /// typing a player's name
    Naming { slot: usize },
    /// the main menu (home) or the More menu (in a game)
    Menu { in_game: bool },
    /// a game is in progress: ask before ending it for a new one
    /// leave the free-play game in progress for a new one?
    ConfirmNew(GameKind, Difficulty),
    /// all three dailies or a whole event done (then the results)
    Grand(WinInfo),
}

/// The New game and difficulty boxes' pending choices (Cancel drops them).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Draft {
    pub kind: GameKind,
    pub level: Difficulty,
    pub scoring: klondike::Scoring,
    pub draw: u8,
    pub boards: u8,
    /// TriPeaks: King and Ace connect. Kept as chosen at Grandmaster, which never plays it.
    pub wrap: bool,
}

impl Draft {
    /// Draw 3 has no Easy deals, Klondike is always one board, and only Klondike has rules.
    fn fitted(mut self) -> Draft {
        if self.kind == GameKind::Klondike {
            self.level = klondike::fit_level(self.level, self.draw);
            self.boards = 1;
        }
        self
    }
    /// Wrap-around as the game will really be played.
    pub fn wraps(&self) -> bool {
        self.wrap && tstrio_core::tripeaks::can_wrap(self.level)
    }
    /// Both deal the same kind of game.
    fn plays_like(self, o: Draft) -> bool {
        Draft { wrap: self.wraps(), ..self } == Draft { wrap: o.wraps(), ..o }
    }
    /// "Hard · Draw 3", "Easy · 2 boards".
    pub fn label(&self) -> String {
        let mut t = self.level.label().to_string();
        if self.kind == GameKind::Klondike {
            t += &format!(" · Draw {}", self.draw);
            match self.scoring {
                klondike::Scoring::Standard => {}
                klondike::Scoring::Vegas => t += " · Las Vegas",
                klondike::Scoring::Cumulative => t += " · Cumulative Vegas",
            }
        } else if self.boards > 1 {
            t += &format!(" · {} boards", self.boards);
        }
        if self.kind == GameKind::Tripeaks && tstrio_core::tripeaks::can_wrap(self.level) {
            t += if self.wrap { " · Wrap-around on" } else { " · Wrap-around off" };
        }
        t
    }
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
    /// gold sparks (fade away by this time) instead of confetti
    pub until: Option<f64>,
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

/// How many times longer than a normal move cards get to leave the table, the furthest one
/// going `dist`: a glide this long is never faster than a normal move (stock to waste, two
/// and a half cards) at its fastest.
fn exit_stretch(dist: f32, card: f32) -> f64 {
    (dist / (5.0 * card.max(1.0))).max(1.0) as f64
}

/// A home card ready to draw: its picture, which has the player's level written on it.
pub struct HomeCard {
    pub tex: Texture2D,
    /// the empty plate the level goes on, with its frame unlit
    plate: Vec<u8>,
    /// the level and XP shown there now (level 0: none yet)
    shown: (u32, u64),
}

impl HomeCard {
    fn new(px: &[u8], w: u32) -> HomeCard {
        let [x, y, pw, ph] = art::plate_at(w);
        let h = crate::work::tile_h(w);
        let plate = (y..y + ph).flat_map(|row| &px[((row * w + x) * 4) as usize..((row * w + x + pw) * 4) as usize]).copied().collect();
        HomeCard { tex: art::texture_of(px, w, h), plate, shown: (0, 0) }
    }
}

pub struct App {
    pub ui: Ui,
    pub prog: Progress,
    /// which player's progress this is (0-2)
    pub slot: usize,
    /// the Players box: everyone's progress, read when it opens
    pub others: [Option<Progress>; store::PLAYERS],
    /// the name being typed
    pub naming: String,
    pub home: bool,
    pub modal: Option<Modal>,
    pub play: Option<Play>,
    pub pending: Option<Pending>,
    pub views: Vec<CardView>,
    pub cards: Option<CardSet>,
    /// sets made for other sizes, kept so going back to them is instant (oldest first)
    pub spare_cards: Vec<CardSet>,
    /// the celebration's pictures, while it is open
    pub grand_art: Option<crate::grand::GrandArt>,
    pub want_px: u32,
    pub want_since: f64,
    pub felt: Option<(String, Texture2D)>,
    /// the T&S logo in a row (cards, "T&S", "SOLITAIRE TRIO") for the home header
    pub logo: Texture2D,
    pub thumbs: Option<(u32, Vec<Texture2D>)>,
    /// menu tile illustrations at one pixel width
    pub tile_tex: Option<(u32, Vec<HomeCard>)>,
    /// the last width they were made for, new ones on the way, and the width wanted (since when)
    pub spare_tiles: Option<(u32, Vec<HomeCard>)>,
    pub tiles_job: Option<(u32, Receiver<Vec<Vec<u8>>>)>,
    pub want_tiles: (u32, f64),
    /// drawing at full speed until then (see `rest`)
    pub awake: f64,
    pub sounds: HashMap<Sfx, Sound>,
    /// when a run was last heard, and how many cards have come in a hurry
    pub rolled: (f64, u8),
    pub sound_rx: Option<Receiver<HashMap<Sfx, Vec<u8>>>>,
    pub events: Vec<(f64, Event)>,
    pub toasts: Vec<Toast>,
    pub confetti: Vec<Particle>,
    pub drag: Option<Drag>,
    pub scroll: f32,
    /// home: the card in front, where the row of cards is now, and a finger moving it
    pub lobby_sel: usize,
    pub lobby_pos: f32,
    pub lobby_drag: bool,
    pub modal_scroll: f32,
    /// how tall the Settings list came out when last drawn (it varies with width)
    pub settings_h: f32,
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
    pub fullscreen: bool,
    /// a new card set being rasterised on a worker thread: (size, face, back, result)
    pub cards_job: Option<(u32, art::Face, String, std::sync::mpsc::Receiver<art::CardPixels>)>,
    /// Settings > Updates: checks GitHub only when the player asks
    pub updater: crate::update::Updater,
    pub selected_level: HashMap<GameKind, Difficulty>,
    /// the Klondike game-type list in the New game box is open
    /// choices made in the New game box, applied only when Play is pressed
    pub draft: Option<Draft>,
    /// the intro screen, while it shows at launch
    pub intro: Option<crate::intro::Intro>,
}

pub fn today() -> Date {
    use chrono::Datelike;
    let d = crate::web::local(crate::web::unix_secs() as i64).unwrap_or_default().date();
    Date { y: d.year(), m: d.month(), d: d.day() }
}

// Web: building the effects takes seconds with no thread to do it on, so the web
// build ships them ready-made in sfx/ and fetches them in the background.
#[cfg(target_arch = "wasm32")]
thread_local! {
    static WEB_SOUNDS: std::cell::RefCell<Vec<(Sfx, Sound)>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(target_arch = "wasm32")]
fn web_sounds_or<T>(_native: impl FnOnce() -> Option<T>) -> Option<T> {
    crate::web::LOADING.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    macroquad::experimental::coroutines::start_coroutine(async {
        for fx in Sfx::all() {
            let ext = if crate::sound::web_wav(fx) { "wav" } else { "mp3" };
            if let Ok(snd) = macroquad::audio::load_sound(&format!("sfx/{}.{ext}", crate::sound::file_stem(fx))).await {
                WEB_SOUNDS.with(|w| w.borrow_mut().push((fx, snd)));
            }
        }
        crate::web::LOADING.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
    });
    None
}

#[cfg(not(target_arch = "wasm32"))]
fn web_sounds_or<T>(native: impl FnOnce() -> Option<T>) -> Option<T> {
    native()
}

fn unix_now() -> u64 {
    crate::web::unix_secs() as u64
}

pub fn random_seed() -> u32 {
    let n = (crate::web::unix_secs() * 1e9) as u128;
    let mut x = (n as u64) ^ ((n >> 64) as u64) ^ crate::web::entropy().rotate_left(32);
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
    x ^= x >> 33;
    (x as u32) & 0x7fff_ffff
}

impl App {
    pub fn new(script: Option<Script>) -> App {
        // scripted runs (self-test, screenshots) never touch the player's real progress
        let slot = if script.is_some() { 0 } else { store::last_player() };
        let prog = if script.is_some() { Progress::default() } else { store::load(slot) };
        let no_audio = script.is_some() || std::env::var_os("TSTRIO_NO_AUDIO").is_some();
        let sound_rx = if no_audio {
            None
        } else {
            web_sounds_or(|| crate::web::job(crate::sound::render_all))
        };
        let logo = art::lockup(screen_dpi_scale());
        let mut selected_level = HashMap::new();
        for k in GameKind::ALL {
            selected_level.insert(k, prog.difficulty(k));
        }
        App {
            ui: Ui::new(),
            prog,
            slot,
            others: Default::default(),
            naming: String::new(),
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
            // scripted runs (pictures, self-tests) start straight at the menu
            intro: script.is_none().then(|| crate::intro::Intro::new(get_time(), false)),
            thumbs: None,
            tile_tex: None,
            sounds: HashMap::new(),
            rolled: (-10.0, 0),
            sound_rx,
            events: vec![],
            toasts: vec![],
            confetti: vec![],
            drag: None,
            scroll: 0.0,
            lobby_sel: 0,
            lobby_pos: 0.0,
            lobby_drag: false,
            modal_scroll: 0.0,
            settings_h: 1.0e7, // not drawn yet: no limit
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
            fullscreen: false,
            cards_job: None,
            spare_cards: vec![],
            grand_art: None,
            spare_tiles: None,
            tiles_job: None,
            want_tiles: (0, 0.0),
            awake: 0.0,
            updater: crate::update::Updater::new(),
            selected_level,
            draft: None,
        }
    }

    // ---------- sound, events, toasts ----------

    pub async fn load_sounds(&mut self) {
        #[cfg(target_arch = "wasm32")]
        for (k, snd) in WEB_SOUNDS.with(|w| std::mem::take(&mut *w.borrow_mut())) {
            self.sounds.insert(k, snd);
        }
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

    /// A card of a run. When they come quickly (Auto-complete, or fast fingers) the full
    /// sound would pile up on itself, so a light rippling one takes over.
    fn roll(&mut self, fx: Sfx) {
        let (last, n) = self.rolled;
        let gap = self.now - last;
        if gap > 0.40 {
            self.rolled = (self.now, 0);
            self.sfx(fx);
        } else if gap > 0.06 {
            self.rolled = (self.now, (n + 1) % 128);
            self.sfx(Sfx::Flurry(n));
        }
    }

    pub fn sfx(&self, fx: Sfx) {
        if !self.prog.settings.sound {
            return;
        }
        // a different take each time
        let take = (self.now * 977.0) as u64 as u8;
        let fx = match fx {
            Sfx::Flip(_) => Sfx::Flip(take),
            Sfx::Place(_) => Sfx::Place(take),
            f => f,
        };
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
        let Some((kind, goal)) = self.play.as_ref().map(|p| (p.kind(), p.goal())) else {
            if self.script.is_none() {
                store::save(self.slot, &self.prog);
            }
            return;
        };
        let saved = self.play.as_ref().filter(|p| !p.finished).map(|p| Saved {
            game: p.game.clone(),
            elapsed: p.elapsed(self.now),
            daily: p.obj.as_ref().map(|o| o.id()),
            started: p.started,
            initial: Some(p.initial.clone()),
            moves: if p.gap { String::new() } else { tstrio_core::record::write(&p.moves) },
            deal_v: store::DEAL_V,
            round: p.round,
            carry: p.carry,
            boards: p.boards,
            solver_used: p.solver_used,
            hints: p.hints,
            feats: p.feats.clone(),
        });
        // each game keeps its own game in progress, and so does every daily goal
        self.set_saved(kind, goal.as_deref(), saved.as_ref());
        if self.script.is_none() {
            store::save(self.slot, &self.prog);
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
        if let Modal::Help { kind, .. } = &m {
            // read once: no need to offer it before the first game
            self.prog.settings.help_seen.insert(*kind);
        }
        self.modal = Some(m);
        self.modal_scroll = 0.0;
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
                    // (with the Solver on, it asks about going back itself)
                    let asks = self.solver_on() && self.play.as_ref().is_some_and(|p| !p.guide.quiet);
                    if self.modal.is_none() && !self.home && !asks && self.play.as_ref().is_some_and(|p| !p.finished && p.game.is_stuck()) {
                        self.sfx(Sfx::Lose);
                        self.open_modal(Modal::Stuck);
                    }
                }
                // (already back on the home screen: nothing pops up over it)
                Event::Win(_) if self.home => {}
                Event::Win(w) => self.open_grand(w),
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

    /// A free-play game of `k` has been started (a move made) and not finished, on
    /// screen or saved. Daily challenges and events never count here.
    pub fn game_in_progress(&self, k: GameKind) -> bool {
        match self.play.as_ref().filter(|p| p.obj.is_none() && p.kind() == k) {
            Some(p) => p.started && !p.finished,
            None => store::saved_game(&self.prog, k).is_some_and(|s| s.started),
        }
    }

    /// The choices free play in `k` is set to.
    pub fn options(&self, k: GameKind) -> Draft {
        let o = self.k_options();
        Draft { kind: k, level: self.prog.difficulty(k), scoring: o.scoring, draw: o.draw, boards: self.prog.boards(k), wrap: self.prog.settings.t_wrap }.fitted()
    }

    /// The choices the free-play game waiting in `k` was dealt with, and whether leaving it
    /// would lose anything.
    fn waiting_options(&self, k: GameKind) -> Option<(Draft, bool)> {
        let sv = store::saved_game(&self.prog, k)?;
        let mut d = Draft { level: sv.game.difficulty(), boards: sv.boards.clamp(1, 3), ..self.options(k) };
        if let Game::Klondike(st) = &sv.game {
            (d.draw, d.scoring) = (st.draw_count as u8, st.scoring);
        }
        if let Game::Tripeaks(st) = &sv.game {
            d.wrap = st.wrap;
        }
        Some((d.fitted(), sv.started || sv.round > 1))
    }

    /// OK in the difficulty box: the choices are kept for the next Play. A game already under
    /// way with other choices is only ended once the player agrees (`sure`).
    pub fn choose_options(&mut self, d: Draft, sure: bool) {
        let k = d.kind;
        let d = d.fitted();
        if d == self.options(k) {
            return;
        }
        if let Some((_, begun)) = self.waiting_options(k).filter(|(w, _)| !w.plays_like(d)) {
            if begun && !sure {
                return self.open_modal(Modal::ConfirmOptions(d));
            }
            if self.same_slot(k, None) {
                self.abandon_current();
                self.play = None;
            } else {
                self.abandon_saved(k, None);
            }
            self.set_saved(k, None, None);
        }
        self.set_options(d);
        self.persist();
    }

    pub fn set_options(&mut self, d: Draft) {
        let s = &mut self.prog.settings;
        if d.kind == GameKind::Klondike {
            (s.k_scoring, s.k_draw) = (d.scoring, d.draw);
        } else {
            s.boards.insert(d.kind, d.boards);
        }
        if d.kind == GameKind::Tripeaks {
            s.t_wrap = d.wrap;
        }
        s.difficulty.insert(d.kind, d.level);
        self.selected_level.insert(d.kind, d.level);
    }

    /// This daily challenge or event stage has been started and not finished.
    pub fn goal_in_progress(&self, id: &str) -> bool {
        match self.play.as_ref().filter(|p| p.goal().as_deref() == Some(id)) {
            Some(p) => (p.started || p.round > 1) && !p.finished,
            // (asked every frame: a glance at the file, without reading the whole game)
            None => self.prog.saved_goals.get(id).is_some_and(|v| v["started"] == true || v["round"].as_u64() > Some(1)),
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

    /// The same for a game of `k` (free play, or a daily goal) that is saved, not on screen.
    fn abandon_saved(&mut self, k: GameKind, goal: Option<&str>) {
        let saved = goal.map_or_else(|| store::saved_game(&self.prog, k), |id| store::saved_goal(&self.prog, id));
        let Some(sv) = saved else { return };
        if sv.started {
            self.prog.record_result(k, false, sv.elapsed.round() as u32, sv.game.score());
            if let Game::Klondike(st) = &sv.game {
                if st.scoring == klondike::Scoring::Cumulative {
                    self.prog.vegas_bank += st.score as i64;
                }
            }
        }
        self.set_saved(k, goal, None);
    }

    fn set_saved(&mut self, k: GameKind, goal: Option<&str>, sv: Option<&Saved>) {
        match goal {
            Some(id) => store::set_saved_goal(&mut self.prog, id, sv),
            None => store::set_saved(&mut self.prog, k, sv),
        }
    }

    /// The game on screen is kept in the same place as this one would be: each game has
    /// one for free play, and every daily goal has its own.
    fn same_slot(&self, k: GameKind, goal: Option<&str>) -> bool {
        self.play.as_ref().is_some_and(|p| p.kind() == k && p.goal().as_deref() == goal)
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
        // the three games, and every daily goal, are kept apart: switching between them
        // saves the one on screen instead of ending it
        let goal = obj.as_ref().map(|o| o.id());
        if self.same_slot(kind, goal.as_deref()) {
            self.abandon_current();
        } else {
            self.abandon_saved(kind, goal.as_deref());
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
        // the next board of a set keeps the rule the set started with
        let wrap = match self.play.as_ref().map(|p| &p.game) {
            Some(Game::Tripeaks(s)) if round > 1 => s.wrap,
            _ => self.prog.settings.t_wrap,
        };
        // each board of a multi-board challenge gets its own fixed deal
        let seed = obj.as_ref().map_or_else(random_seed, |o| o.seed.wrapping_add((round.max(1) - 1) * 7_919));
        let spawned = crate::work::deal(kind, seed, difficulty, self.k_options(), wrap, obj.as_ref().map(|o| o.target));
        let Some(rx) = spawned else { return };
        self.sfx(Sfx::Shuffle);
        self.pending = Some(Pending { rx, obj, round, carry, boards, solver_used, t0: self.now });
    }

    pub fn start_objective(&mut self, o: Objective) {
        // the day's goals were built for the player's levels now; keep them fixed
        // for the rest of the day even if a level-up happens mid-day
        self.prog.lock_day(&o.date);
        // the same goal already under way: carry on with it
        if let Some(sv) = store::saved_goal(&self.prog, &o.id()) {
            self.resume_from(sv);
            return;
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

    /// Starts the same deal again from the beginning. A daily goal starts over whole:
    /// one that takes several boards goes back to its first.
    /// Never a loss: it is the same game, played again.
    pub fn restart(&mut self) {
        let Some(p) = &self.play else { return };
        if let (Some(o), 2..) = (&p.obj, p.round) {
            let o = o.clone();
            // the board given up was already counted as played: its new first board will be instead
            if p.started && !p.finished {
                self.prog.forget_start(o.game);
                self.play.as_mut().unwrap().started = false;
            }
            self.new_game(o.game, o.difficulty, Some(o));
            return;
        }
        if p.history.is_empty() && !p.gap && !p.finished {
            self.toast(Icon::Recycle, "Already at the start", "Make a move first, then Restart takes you back here.", false, true);
            return;
        }
        // still the same game: no loss, and it isn't counted as played a second time
        let under_way = p.started && !p.finished;
        let (g, obj, round, carry, used, boards) = (p.initial.clone(), p.obj.clone(), p.round, p.carry, p.solver_used, p.boards);
        self.set_game(g, obj, 0.0, false, true, vec![], None, round, carry);
        // starting over does not wipe out having seen the solution
        let p = self.play.as_mut().unwrap();
        (p.solver_used, p.boards, p.started) = (used, boards, under_way);
        let title = if p.obj.is_some() { "Challenge restarted" } else { "Deal restarted" };
        self.persist();
        self.toast(Icon::Recycle, title, "Same cards, fresh start.", false, true);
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

    /// Carries on with the saved free-play game of `k`.
    pub fn resume(&mut self, k: GameKind) {
        let Some(sv) = store::saved_game(&self.prog, k) else { return };
        self.resume_from(sv);
    }

    fn resume_from(&mut self, sv: Saved) {
        // the game on screen is kept somewhere else: save it before switching
        let switching = self.play.as_ref().is_some_and(|p| !p.finished) && !self.same_slot(sv.game.kind(), sv.daily.as_deref());
        if switching {
            if let Some(p) = &mut self.play {
                p.pause(self.now);
            }
            self.persist();
        }
        self.close_modal();
        let now = self.now;
        if let Some(p) = &mut self.play {
            if !p.finished && p.game.seed() == sv.game.seed() && p.kind() == sv.game.kind() && p.goal() == sv.daily {
                self.home = false;
                self.dirty = true;
                self.instant = true;
                if p.started {
                    p.start_timer(now);
                }
                // (it may have run out of moves just before the player left)
                self.later(0.5, Event::Stuck);
                return;
            }
        }
        let obj = sv.daily.as_ref().and_then(|k| self.prog.objective(k));
        if let Some(o) = obj.clone().filter(|_| sv.deal_v < store::DEAL_V) {
            // a daily deal saved before daily deals were made relaxed: deal the new one
            let first = sv.initial.as_ref().unwrap_or(&sv.game);
            let (fresh, _) = Game::new_for_goal(o.game, o.seed, o.difficulty, &o.target);
            if fresh.seed() != first.seed() || fresh.difficulty() != first.difficulty() {
                store::set_saved_goal(&mut self.prog, &o.id(), None);
                self.start_objective(o);
                self.toast(Icon::Recycle, "Fresh deal", "Every daily deal is now proven to reach its goal.", false, true);
                return;
            }
        }
        // play the saved moves again, so Undo and the Solver reach all the way back
        let past = sv.initial.as_ref().and_then(|first| tstrio_core::record::replay(first, &sv.moves, &sv.game));
        self.set_game(sv.game, obj, sv.elapsed, sv.started, false, vec![], sv.initial, sv.round.max(1), sv.carry);
        let p = self.play.as_mut().unwrap();
        match past {
            Some((history, moves)) => (p.history, p.moves) = (history, moves),
            None => p.gap = !tstrio_core::record::same(&p.initial, &p.game),
        }
        p.solver_used = sv.solver_used;
        p.hints = sv.hints;
        p.feats = sv.feats;
        p.boards = sv.boards.clamp(1, 3);
    }

    #[allow(clippy::too_many_arguments)]
    fn set_game(&mut self, game: Game, obj: Option<Objective>, elapsed: f64, started: bool, fresh: bool, history: Vec<Game>, initial: Option<Game>, round: u32, carry: i32) {
        let now = self.now;
        let initial = initial.unwrap_or_else(|| game.clone());
        let mut p = Play::new(game, initial);
        (p.history, p.started, p.elapsed_base, p.obj) = (history, started, elapsed, obj);
        (p.round, p.carry) = (round.max(1), carry);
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
            self.offer_help();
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
            p.auto = false; // Auto-complete waits at the table
        }
        self.persist();
        self.home = true;
        self.scroll = 0.0;
        if let Some(p) = &self.play {
            // the game just played lies in front
            self.lobby_sel = crate::screens::kind_index(p.kind());
            self.lobby_pos = self.lobby_sel as f32;
        }
        self.drag = None;
        self.close_modal();
    }

    // ---------- geometry and card views ----------

    fn geometry_for(&self, kind: GameKind, w: f32, h: f32) -> Geo {
        let s = &self.prog.settings;
        let foot = if kind == GameKind::Klondike { 0.0 } else { 12.0 };
        layout::geometry(kind, w, rail_w(w, h), h - hud_h(w, h) - tool_bar_h(w, h) - foot, s.k_compact, s.k_right, s.easy_read)
    }

    pub fn update_geometry(&mut self) {
        let Some(p) = &self.play else { return };
        let (w, h) = (self.ui.w, self.ui.h);
        let hh = hud_h(w, h);
        if (w, h) != self.last_size {
            if self.last_size.0 > 0.0 {
                self.instant = true;
            }
            self.last_size = (w, h);
            self.dirty = true;
        }
        self.table_y = hh;
        let g = self.geometry_for(p.kind(), w, h);
        if g.compact != self.geo.compact || g.easy != self.geo.easy || g.mirror != self.geo.mirror || (g.w - self.geo.w).abs() > 0.01 || (g.height - self.geo.height).abs() > 0.01 || (g.width - self.geo.width).abs() > 0.01 {
            self.dirty = true;
        }
        self.geo = g;
    }

    /// How wide the cards come out (in pixels), and which faces suit that, for a game
    /// on a screen this big.
    fn card_look(&self, kind: GameKind, w: f32, h: f32) -> (u32, art::Face) {
        let card_w = self.geometry_for(kind, w, h).w;
        // (the web fetches the big-number cards a moment after the rest: the usual ones stand
        // in until then, under their own name, so they are swapped as soon as it can be done)
        let face = if self.prog.settings.easy_read {
            art::Face::Easy
        } else if card_w < 66.0 {
            art::Face::Small
        } else {
            art::Face::Classic
        };
        let face = if art::face_ready(face) { face } else { art::Face::Classic };
        ((card_w * self.ui.u).round().clamp(16.0, 300.0) as u32, face)
    }

    /// Gets the card pictures ready when their size on screen changes. On the home
    /// screen that's the size the game in front will use, so it starts at once.
    pub fn ensure_cards(&mut self) {
        let kind = self.play.as_ref().filter(|_| !self.home).map_or(GameKind::ALL[self.lobby_sel], |p| p.kind());
        let (w, h) = (self.ui.w, self.ui.h);
        let (px, face) = self.card_look(kind, w, h);
        let back = self.prog.settings.back.clone();
        // a finished job: use it, or keep it for later
        if let Some((_, _, _, rx)) = &self.cards_job {
            match rx.try_recv() {
                Ok(p) => {
                    let set = CardSet::upload(p);
                    self.spare_cards.push(set);
                    self.trim_spares();
                    self.cards_job = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.cards_job = None,
                Err(_) => {}
            }
        }
        if self.cards.as_ref().is_some_and(|c| c.is(px, face, &back)) {
            self.want_px = px;
            // turning a tablet: have the cards for the other way round ready too
            if self.ui.touched && self.cards_job.is_none() {
                let (tp, tf) = self.card_look(kind, h, w);
                if (tp, tf) != (px, face) && !self.spare_cards.iter().any(|c| c.is(tp, tf, &back)) {
                    self.start_cards(tp, tf, back);
                }
            }
            return;
        }
        // made before (the other way round, or the other game)
        if let Some(i) = self.spare_cards.iter().position(|c| c.is(px, face, &back)) {
            let set = self.spare_cards.remove(i);
            self.spare_cards.extend(self.cards.replace(set));
            self.trim_spares();
            return;
        }
        // wait until a window resize settles before drawing them again
        if px != self.want_px {
            self.want_px = px;
            self.want_since = self.now;
        }
        let bench = matches!(self.script, Some(Script::Bench));
        if self.cards.is_none() || (self.script.is_some() && !bench) {
            self.cards = Some(CardSet::build(px, face, &back));
            return;
        }
        // the old cards stay on screen, scaled, until the new ones are ready
        let started = self.cards_job.as_ref().is_some_and(|(jp, jc, jb, _)| (*jp, *jc, jb.as_str()) == (px, face, back.as_str()));
        if !started && (self.now - self.want_since > 0.18 || bench) {
            self.start_cards(px, face, back);
        }
    }

    /// (each set takes a good few megabytes, so only the last two are kept)
    fn trim_spares(&mut self) {
        let extra = self.spare_cards.len().saturating_sub(2);
        self.spare_cards.drain(..extra);
    }

    fn start_cards(&mut self, px: u32, face: art::Face, back: String) {
        if let Some(rx) = crate::work::cards(px, face, &back) {
            self.cards_job = Some((px, face, back, rx));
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
                let base = self.motion();
                // a matched pair leaves the table (or Undo brings it back): much further
                // than other moves, so it takes longer, and both cards take the same time
                let edge = self.geo.width;
                let far = |v: &CardView, t: &Vis| !self.instant && v.target != *t && (t.x > edge || v.target.x > edge);
                let furthest = pos.iter().zip(&self.views).map(|(cp, v)| (self.target_of(cp), v)).filter(|(t, v)| far(v, t)).map(|(t, v)| (t.x - v.cur.x).hypot(t.y - v.cur.y)).fold(0.0, f32::max);
                let long = base * exit_stretch(furthest, self.geo.w);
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
                        let glide = t.x > edge || v.target.x > edge;
                        v.anim = Some(Anim { from: v.cur, to: t, t0: now, dur: if glide { long } else { base }, glide });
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
                    v.cur = Vis::lerp(a.from, a.to, if a.glide { t * t * (3.0 - 2.0 * t) } else { ease_out(t) });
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
            v.anim = Some(Anim { from: origin, to: v.target, t0: self.now + i as f64 * step, dur, glide: false });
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
        let at = p.history.len();
        p.history.push(p.game.clone());
        p.moves.push(mv);
        // the card a foundation move sends home
        let sent_home = match (&p.game, &mv) {
            (Game::Klondike(st), Move::K(klondike::Move::Move { from, to: klondike::To::Found })) => klondike::pickup(st, *from).and_then(|c| c.first().copied()),
            _ => None,
        };
        let res = p.game.apply(&mv);
        if let Some(before) = p.history.last() {
            p.feats.observe(before, &mv, &p.game);
        }
        // the Solver's golden path: following it keeps the plan, leaving it
        // means a new plan (and a tip, as the player strayed)
        let had_line = p.guide.line(at).is_some();
        let on_path = p.guide.moved(at, mv);
        let strayed = had_line && !on_path && !from_auto && self.prog.settings.k_solver && p.obj.is_none();
        let first = !p.started;
        p.started = true;
        p.start_timer(now);
        p.sel = None;
        p.clear_hint();
        let kind = p.kind();
        if first {
            self.prog.record_start(kind);
        }
        if strayed {
            self.toast(Icon::Key, "Off the Solver's path", "Working out a new plan from here.", false, true);
        }
        let is_draw = matches!(mv, Move::K(klondike::Move::Draw) | Move::P(pyramid::Move::Draw) | Move::T(tripeaks::Move::Draw));
        // the tune of a run starts again each time a card comes from the deck
        // (a Pyramid King clearing alone has no note and doesn't move the run)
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
        let mut landed = None;
        let p = self.play.as_ref().unwrap();
        if is_draw {
            self.sfx(if res.recycle { Sfx::Slide } else { Sfx::Flip(0) });
        } else {
            match (&p.game, mv) {
                (Game::Klondike(st), Move::K(klondike::Move::Move { to, .. })) => {
                    let _ = st;
                    if to == klondike::To::Found {
                        self.roll(Sfx::Foundation(run.saturating_add(1)));
                        landed = sent_home;
                    } else {
                        self.sfx(Sfx::Place(0));
                    }
                    if !res.flipped.is_empty() {
                        self.later(0.12, Event::Sound(Sfx::Flip(0)));
                    }
                }
                (Game::Pyramid(_), Move::P(pyramid::Move::King(_))) => self.sfx(Sfx::Sweep),
                (Game::Pyramid(_), _) => self.roll(Sfx::Pair(run.saturating_add(1))),
                (Game::Tripeaks(st), _) => {
                    let n = st.streak.min(255) as u8;
                    self.roll(Sfx::Streak(n));
                    if res.peak {
                        self.later(0.15, Event::Sound(Sfx::Peak));
                    }
                }
                _ => {}
            }
        }
        self.dirty = true;
        if let (Some(c), Game::Klondike(st)) = (landed, &self.play.as_ref().unwrap().game) {
            let f = self.geo.found_col(tstrio_core::cards::suit(c));
            let (x, y) = (self.geo.top_x(f) + self.geo.w / 2.0, self.geo.top_y + self.table_y + self.geo.h / 2.0);
            let done = st.foundations[tstrio_core::cards::suit(c)].len() == 13;
            self.sparks(x, y, if done { 46 } else { 12 });
        }
        self.after_move();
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
            scoring: if let Game::Klondike(s) = &p.game { s.scoring } else { Default::default() },
            recycles: if let Game::Klondike(s) = &p.game { s.recycles } else { 0 },
            boards: p.boards.max(1),
            helped: p.solver_used,
            hints: p.hints,
            cleared: p.game.cleared(),
        }
    }

    fn after_move(&mut self) {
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

    /// The rest of the game can play itself, and the player may ask for that.
    pub fn can_finish(&mut self) -> bool {
        let on = self.prog.settings.auto_complete && !self.home && self.pending.is_none();
        let Some(p) = self.play.as_mut().filter(|p| on && !p.finished && !p.auto) else { return false };
        let Game::Klondike(st) = &p.game else { return false };
        *p.can_finish.get_or_insert_with(|| klondike::auto_wins(st))
    }

    /// Plays the rest of the cards home, once the player has asked for it.
    pub fn finish_game(&mut self) {
        if !self.can_finish() {
            return;
        }
        let p = self.play.as_mut().unwrap();
        p.clear_hint();
        p.auto = true;
        self.drag = None;
        self.later(0.1, Event::AutoStep);
    }

    fn auto_step(&mut self) {
        let Some(p) = &self.play else { return };
        let Game::Klondike(st) = &p.game else { return };
        if !p.auto {
            return; // (stopped by leaving the table)
        }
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
    /// Adds XP to the game being played (each game has its own level). Returns the new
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
        let mut grand = None;
        if let Some(o) = self.play.as_ref().unwrap().obj.clone() {
            if won && !self.objective_done(&o) {
                let f = self.finish_ctx(true, secs, total, base);
                if o.target.met(&f) {
                    if let Some((d, e)) = self.complete_objective(true) {
                        xp += o.xp + if e.is_some() { season::EVENT_BONUS_XP } else { 0 };
                        obj_done = Some(d);
                        event_done = e;
                        grand = self.grand_for(&o, e);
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
        let game_level_after = self.prog.game_level(kind).level;
        let game_level_up = (game_level_after > game_level_before).then_some(game_level_after);
        let goal_id = self.play.as_ref().and_then(|p| p.goal());
        self.set_saved(kind, goal_id.as_deref(), None);
        if self.script.is_none() {
            store::save(self.slot, &self.prog);
        }
        if won {
            let can_next = kind != GameKind::Klondike && !set_done && !goal;
            let missed = self.play.as_ref().unwrap().obj.as_ref().filter(|o| !can_next && !self.objective_done(o)).map(|o| {
                let why = o.target.shortfall(&self.finish_ctx(true, secs, total, base)).unwrap_or_default();
                (o.text.to_string(), why)
            });
            // a cleared board that missed its goal is no win for the challenge: no fanfare
            let fanfare = missed.is_none();
            if fanfare {
                self.sfx(Sfx::Win);
                self.celebrate();
            } else {
                self.sfx(Sfx::Lose);
            }
            let info = WinInfo { kind, difficulty, secs, base, bonus, moves, unlocked, obj_done, event_done, grand, xp, missed, game_level_up, best: carry + total > prev_best, round, carry, boards, can_next, goal, next_stage, challenge_day };
            // the results open as the last cards leave the screen
            let show_at = CELEBRATE_FORM + CELEBRATE_HOLD + CELEBRATE_EXIT_SPREAD + CELEBRATE_EXIT_DUR * 0.6;
            self.later(if self.prog.settings.reduce_motion { 0.4 } else if fanfare { show_at } else { 0.8 }, Event::Win(info));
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
        let cy = self.table_y + (h - tool_bar_h(w, h) - self.table_y) / 2.0;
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
            v.anim = Some(Anim { from: v.cur, to, t0: now + sweep as f64 * CELEBRATE_EXIT_SPREAD, dur: CELEBRATE_EXIT_DUR, glide: false });
            v.target = to;
        }
    }

    /// A burst of gold sparks round a card that has just landed at (x, y).
    pub fn sparks(&mut self, x: f32, y: f32, n: usize) {
        if self.prog.settings.reduce_motion {
            return;
        }
        let t0 = self.now + self.motion() * 0.75;
        let (w, h) = (self.geo.w * 0.5, self.geo.h * 0.5);
        for i in 0..n {
            let r = |k: u32| ((random_seed() ^ (i as u32 * 7919 + k * 104_729)) % 1000) as f32 / 1000.0;
            let a = (i as f32 + r(1)) / n as f32 * std::f32::consts::TAU;
            let speed = 50.0 + r(2) * 130.0;
            let size = 2.0 + r(3) * 3.0;
            self.confetti.push(Particle {
                x: x + a.cos() * w,
                y: y + a.sin() * h,
                vx: a.cos() * speed,
                vy: a.sin() * speed - 40.0,
                rot: 0.0,
                vr: 0.0,
                w: size,
                h: size,
                color: rgba(["#ffe9a8", "#ffd45a", "#fff6da"][i % 3], 1.0),
                t0,
                until: Some(t0 + 0.45 + r(4) as f64 * 0.35),
            });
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
        let bottom = h - tool_bar_h(w, h);
        let spots = celebrate::spots(pattern, 0.0, self.table_y, w, bottom - self.table_y, self.geo.w, self.geo.h);
        for (id, sp) in spots.iter().enumerate() {
            let to = Vis { x: sp.x - self.geo.w / 2.0, y: sp.y - self.geo.h / 2.0, rot: sp.rot, face: 1.0 };
            let now = self.now;
            let v = &mut self.views[id];
            v.anim = Some(Anim { from: v.cur, to, t0: now + sp.order as f64 * 0.018, dur: 0.9, glide: false });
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
                until: None,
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
        let mv = p.moves.pop();
        p.guide.undone(p.history.len(), mv);
        // step the rising tone back with the move
        p.sound_run = p.sound_run.saturating_sub(1);
        self.back_in_time(Sfx::Undo);
        self.persist();
    }

    /// Highlights the cards (or the stock) a move uses.
    pub fn show_move(&mut self, mv: Move, hold: bool) {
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
        p.hint_slot = match (&p.game, mv) {
            (Game::Klondike(st), Move::K(klondike::Move::Move { to: klondike::To::Tab(t), .. })) if st.tableau[t].is_empty() => Some(layout::SlotKind::Tab(t)),
            (Game::Klondike(st), Move::K(klondike::Move::Move { to: klondike::To::Found, .. })) => {
                let f = p.hint_ids.first().map(|&c| tstrio_core::cards::suit(c)).filter(|&f| st.foundations[f].is_empty());
                f.map(|f| layout::SlotKind::Found(Some(f)))
            }
            _ => None,
        };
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

    pub fn reset_progress(&mut self) {
        let settings = self.prog.settings.clone();
        let name = std::mem::take(&mut self.prog.name);
        self.prog = Progress { settings, name, system: tstrio_core::progress::SYSTEM, ..Default::default() };
        // the game on the table goes with it
        self.play = None;
        self.home = true;
        self.persist();
    }

    /// Gets the three home cards ready at `px` wide.
    pub fn ensure_tiles(&mut self, px: u32) {
        let px = px.clamp(64, 1200);
        let load = |v: Vec<Vec<u8>>, px: u32| -> Vec<HomeCard> { v.iter().map(|b| HomeCard::new(b, px)).collect() };
        if let Some((p, rx)) = &self.tiles_job {
            let p = *p;
            match rx.try_recv() {
                Ok(v) => {
                    self.tiles_job = None;
                    self.spare_tiles = Some((p, load(v, p)));
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.tiles_job = None,
                Err(_) => {}
            }
        }
        if self.tile_tex.as_ref().is_some_and(|(p, _)| *p == px) {
            return;
        }
        if self.spare_tiles.as_ref().is_some_and(|(p, _)| *p == px) {
            std::mem::swap(&mut self.tile_tex, &mut self.spare_tiles);
            return;
        }
        if self.tile_tex.is_none() || self.script.is_some() {
            let v = load(crate::work::tile_pixels(px), px);
            self.tile_tex = Some((px, v));
            return;
        }
        // the old ones stay, scaled, while new ones are drawn (once a resize settles)
        if self.want_tiles.0 != px {
            self.want_tiles = (px, self.now);
        }
        if self.now - self.want_tiles.1 > 0.18 && self.tiles_job.as_ref().is_none_or(|(p, _)| *p != px) {
            self.tiles_job = crate::work::tiles(px).map(|rx| (px, rx));
        }
    }

    /// Writes the player's level in each game onto its home card, and lights the frame round
    /// it as far as they are towards the next one. Done once, when it changes, so that showing it
    /// costs nothing.
    pub fn engrave_levels(&mut self) {
        let Some((px, cards)) = &mut self.tile_tex else { return };
        for (card, k) in cards.iter_mut().zip(GameKind::ALL) {
            let lv = self.prog.game_level(k);
            let was = std::mem::replace(&mut card.shown, (lv.level, lv.into));
            if was == card.shown {
                continue;
            }
            let colour = [[70.0, 150.0, 255.0], [255.0, 122.0, 50.0], [50.0, 235.0, 150.0]][crate::screens::kind_index(k)];
            let done = lv.into as f32 / lv.need.max(1) as f32;
            let at = art::plate_at(*px);
            let [x, y, w, h] = at;
            let lit = art::light_frame(&card.plate, at, *px, done, colour, self.ui.u);
            // (small cards get bigger writing)
            let bytes = art::engrave(&lit, w, h, lv.level, (*px as f32 * 0.049).max(11.0 * self.ui.u));
            card.tex.update_part(&Image { bytes, width: w as u16, height: h as u16 }, x as i32, y as i32, w as i32, h as i32);
        }
    }

    /// Nothing is moving and nobody is touching anything: draw only now and then, which
    /// saves the battery. Any touch, key or mouse move brings back full speed at once.
    pub fn rest(&mut self) {
        if self.script.is_some() {
            return;
        }
        let now = self.now;
        let ui = &self.ui;
        let input = ui.delta != Vec2::ZERO || ui.pressed || ui.released || ui.down || ui.wheel != 0.0 || !get_keys_down().is_empty() || !get_keys_released().is_empty() || ui.resized;
        let p = self.play.as_ref().filter(|_| !self.home);
        let moving = self.intro.is_some()
            || self.pending.is_some()
            || self.drag.is_some()
            || self.cards_job.is_some()
            || self.tiles_job.is_some()
            || self.sound_rx.is_some()
            || crate::web::loading()
            || crate::work::busy()
            || !self.events.is_empty()
            || !self.toasts.is_empty()
            || !self.confetti.is_empty()
            || now < self.celebrating_until
            || self.lobby_drag
            || self.lobby_pos != self.lobby_sel as f32
            || self.views.iter().any(|v| v.anim.is_some())
            || matches!(self.modal, Some(Modal::Naming { .. } | Modal::Help { .. } | Modal::Grand(_)))
            || matches!(self.updater.phase(), crate::update::Phase::Checking | crate::update::Phase::Downloading { .. } | crate::update::Phase::Installing { .. } | crate::update::Phase::Restarting)
            || p.is_some_and(|p| p.auto || p.hint_hold || now - p.hint_t < 5.5 || p.guide.thinking())
            || (p.is_some() && !self.prog.settings.reduce_motion && self.can_finish());
        if input || moving {
            // (long enough for a box to open or a count to finish)
            self.awake = now + 1.5;
        } else if now > self.awake {
            crate::web::rest();
        }
    }

    pub fn ensure_thumbs(&mut self, px: u32) {
        if self.thumbs.as_ref().is_some_and(|(p, _)| *p == px) {
            return;
        }
        let ph = (px as f32 * 1.4).round() as u32;
        let v = art::BACKS.iter().map(|b| art::texture_of(&art::card_picture(&art::back_name(b.key), px, ph), px, ph)).collect();
        self.thumbs = Some((px, v));
    }


}
