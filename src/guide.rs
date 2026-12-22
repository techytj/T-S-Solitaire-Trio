//! The Solver at the table: keeps a winning line for the game being played, says
//! when a position is lost, and goes back to the last one that isn't (always
//! asking first). The searching itself is in tstrio_core::solver.

use crate::app::*;
use crate::art::Icon;
use crate::sound::Sfx;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use tstrio_core::solver::natural::{natural, passed_over};
use tstrio_core::solver::plan::Effort;
use tstrio_core::solver::{quick, Aim, Found, Plan, Planner};
use tstrio_core::{klondike, pyramid, Game, Move};

// Daily challenges and Today's Event are played unaided: no Solver, no hints, no
// going back to a winnable spot. (Their deals are proven to reach the goal instead,
// see Game::new_for_goal.)

/// A position (an index into the game's history, its length = now) the board can
/// be won from, and how.
#[derive(Clone, Debug)]
pub struct Known {
    pub at: usize,
    pub line: Vec<Move>,
}

/// Where the Solver would go back to: the player is asked first.
#[derive(Clone, Debug)]
pub struct Rescue {
    /// the position to go back to
    pub at: usize,
    /// how many moves that takes back
    pub back: usize,
    pub line: Vec<Move>,
    /// proven, not just unsolved, that nothing later can be won
    pub exact: bool,
}

#[derive(Clone, Debug)]
pub enum Outlook {
    /// a line runs from here
    Good,
    /// lost here, but not further back
    Rescue(Rescue),
    /// no way to win from anywhere
    Lost { proven: bool, far: Vec<Move> },
}

enum Work {
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    Thread(Receiver<Plan>, Arc<AtomicBool>),
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    Slices(Box<Planner>),
}

/// The Solver's side of one deal.
#[derive(Default)]
pub struct Guide {
    pub known: Option<Known>,
    /// the answer for the position on the table, once there is one
    pub outlook: Option<Outlook>,
    /// "Keep playing" was chosen: say nothing more until asked
    pub quiet: bool,
    /// this position's next move has been checked for natural play
    checked: bool,
    work: Option<Work>,
}

impl Drop for Guide {
    fn drop(&mut self) {
        self.stop();
    }
}

impl Guide {
    pub fn thinking(&self) -> bool {
        self.work.is_some()
    }
    fn stop(&mut self) {
        if let Some(Work::Thread(_, off)) = self.work.take() {
            off.store(true, Ordering::Relaxed);
        }
    }

    fn start(&mut self, games: Vec<Game>, aim: Aim, known: Option<Known>) {
        self.stop();
        let known = known.map(|k| (k.at, k.line));
        #[cfg(target_arch = "wasm32")]
        {
            self.work = Some(Work::Slices(Box::new(Planner::new(games, aim, Effort::LIGHT, known))));
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let off = Arc::new(AtomicBool::new(false));
            let (tx, rx) = channel();
            let stop = off.clone();
            let made = std::thread::Builder::new().stack_size(64 << 20).spawn(move || {
                let mut p = Planner::new(games, aim, Effort::FULL, known);
                while !stop.load(Ordering::Relaxed) {
                    if let Some(plan) = p.step(100_000) {
                        let _ = tx.send(plan);
                        break;
                    }
                }
            });
            self.work = made.is_ok().then_some(Work::Thread(rx, off));
        }
    }

    /// The finished plan, if there is one now. (Web: does a frame's share of the work.)
    fn poll(&mut self) -> Option<Plan> {
        let plan = match self.work.as_mut()? {
            Work::Thread(rx, _) => match rx.try_recv() {
                Ok(p) => Some(p),
                Err(TryRecvError::Empty) => return None,
                Err(TryRecvError::Disconnected) => None,
            },
            Work::Slices(p) => {
                let t0 = macroquad::miniquad::date::now();
                loop {
                    if let Some(plan) = p.step(3_000) {
                        break Some(plan);
                    }
                    if macroquad::miniquad::date::now() - t0 > 0.009 {
                        return None;
                    }
                }
            }
        };
        self.work = None;
        plan
    }

    /// The line from the position on the table, when there is one.
    pub fn line(&self, now: usize) -> Option<&[Move]> {
        self.known.as_ref().filter(|k| k.at == now && !k.line.is_empty()).map(|k| k.line.as_slice())
    }

    /// A move was made from position `now`. True when it followed the line.
    pub fn moved(&mut self, now: usize, mv: Move) -> bool {
        self.stop();
        self.checked = false;
        self.outlook = match self.outlook.take() {
            // lost stays lost, whatever is played next
            Some(Outlook::Rescue(r)) => Some(Outlook::Rescue(Rescue { back: r.back + 1, ..r })),
            Some(Outlook::Lost { proven, .. }) => Some(Outlook::Lost { proven, far: vec![] }),
            _ => None,
        };
        let on = self.line(now).is_some_and(|l| same_move(l[0], mv));
        if on {
            let k = self.known.as_mut().unwrap();
            k.at += 1;
            k.line.remove(0);
            self.outlook = Some(Outlook::Good);
        }
        on
    }

    /// The last move (`mv`) was taken back, to position `now`.
    pub fn undone(&mut self, now: usize, mv: Option<Move>) {
        self.stop();
        self.checked = false;
        if let Some(k) = &mut self.known {
            if k.at > now {
                match mv {
                    // the move just taken back leads on to the good position
                    Some(m) if k.at == now + 1 => {
                        k.at = now;
                        k.line.insert(0, m);
                    }
                    _ => self.known = None,
                }
            }
        }
        let good = self.line(now).is_some();
        self.outlook = match self.outlook.take() {
            Some(Outlook::Rescue(r)) if r.at < now => Some(Outlook::Rescue(Rescue { back: r.back - 1, ..r })),
            Some(Outlook::Lost { proven, .. }) => Some(Outlook::Lost { proven, far: vec![] }),
            _ if good => Some(Outlook::Good),
            _ => None,
        };
        if good {
            self.quiet = false;
        }
    }
}

/// The same play, whichever order a Pyramid pair's two cards were picked in.
pub fn same_move(a: Move, b: Move) -> bool {
    match (a, b) {
        (Move::P(pyramid::Move::Pair(x, y)), Move::P(pyramid::Move::Pair(u, v))) => (x, y) == (u, v) || (x, y) == (v, u),
        _ => a == b,
    }
}

impl Play {
    /// Before a draw is shown: plays a useful card instead where that still wins.
    /// True when it stays a draw although something could be played.
    fn play_naturally(&mut self) -> bool {
        let now = self.history.len();
        if self.guide.checked {
            return false;
        }
        let Some(line) = self.guide.line(now) else { return false };
        let nodes = if cfg!(target_arch = "wasm32") { 8_000 } else { 20_000 };
        if let Some(line) = natural(&self.initial, &self.game, line, nodes) {
            self.guide.known = Some(Known { at: now, line });
        }
        self.guide.checked = true;
        let draws = matches!(self.guide.line(now), Some([Move::K(klondike::Move::Draw), ..]));
        draws && !passed_over(&self.game).is_empty()
    }

    fn planned(&mut self, plan: Plan) {
        let p = self;
        p.guide.checked = false;
        let now = p.history.len();
        let last = now + p.gap as usize;
        p.guide.outlook = Some(match plan {
            Plan::Go { at, line, .. } if at == last => {
                p.guide.known = Some(Known { at: now, line });
                p.guide.quiet = false;
                Outlook::Good
            }
            Plan::Go { at, line, exact, .. } => {
                if !p.gap {
                    p.guide.known = Some(Known { at, line: line.clone() });
                }
                Outlook::Rescue(Rescue { at, back: p.game.moves().saturating_sub(moves_at(p, at)) as usize, line, exact })
            }
            Plan::Lost { proven, far } => Outlook::Lost { proven, far },
        });
    }

    /// Goes back to where the board can still be won; how many moves that took back.
    fn go_back(&mut self) -> Option<usize> {
        let p = self;
        p.guide.checked = false;
        let Some(Outlook::Rescue(r)) = p.guide.outlook.take() else { return None };
        if p.gap && r.at == 0 {
            p.game = p.initial.clone();
            p.history.clear();
            p.moves.clear();
            p.gap = false;
        } else {
            // (with its start missing, the first position isn't in the history)
            let at = r.at - p.gap as usize;
            p.game = p.history.get(at)?.clone();
            p.history.truncate(at);
            p.moves.truncate(at);
        }
        p.game.set_used_undo();
        p.guide.known = Some(Known { at: p.history.len(), line: r.line });
        p.guide.outlook = Some(Outlook::Good);
        p.guide.quiet = false;
        Some(r.back)
    }

    pub fn can_undo_all(&self) -> bool {
        !self.finished && !self.auto && (!self.history.is_empty() || self.gap)
    }

    /// Takes back every move, to the deal itself. The clock keeps going, and it
    /// is still the same game (Restart starts a new one).
    pub fn undo_all(&mut self) {
        while let Some(g) = self.history.pop() {
            self.game = g;
            let mv = self.moves.pop();
            self.guide.undone(self.history.len(), mv);
        }
        if self.gap {
            // an old save without its first moves: the deal was kept
            self.game = self.initial.clone();
            self.gap = false;
            self.guide.known = None;
            self.guide.outlook = None;
            self.guide.checked = false;
        }
        self.game.set_used_undo();
        self.sound_run = 0;
    }

    /// Every position from the deal to now.
    fn positions(&self) -> Vec<Game> {
        let mut v = Vec::with_capacity(self.history.len() + 2);
        if self.gap {
            v.push(self.initial.clone());
        }
        v.extend(self.history.iter().cloned());
        v.push(self.game.clone());
        v
    }
}

impl App {
    /// The Solver and hints may be used in the game on the table (free play only).
    pub fn guided(&self) -> bool {
        self.play.as_ref().is_some_and(|p| p.obj.is_none())
    }
    pub fn solver_on(&self) -> bool {
        self.prog.settings.k_solver && self.guided()
    }

    /// Once a frame: works out the way to win from the position on the table when
    /// the Solver is on (or the "No more moves" box wants to know how far to go back).
    pub fn run_solver(&mut self) {
        let on = self.solver_on();
        let asked = self.guided() && matches!(self.modal, Some(Modal::Stuck));
        let Some(p) = &self.play else { return };
        if !(on || asked) || self.home || p.finished || p.auto || p.game.is_won() || self.pending.is_some() {
            return;
        }
        if on && !p.solver_used {
            // the solution is on screen from here on (shown on the win box; rewards are unchanged, as in the APK)
            self.play.as_mut().unwrap().solver_used = true;
            self.persist();
        }
        let p = self.play.as_mut().unwrap();
        if p.guide.outlook.is_none() && !p.guide.thinking() {
            // (indexes differ when the start of the history is missing)
            let known = if p.gap { None } else { p.guide.known.clone() };
            let games = p.positions();
            p.guide.start(games, Aim::WIN, known);
        }
        if let Some(plan) = p.guide.poll() {
            p.planned(plan);
        }
        self.show_plan(on);
    }

    /// Lights the next move of the line, or asks about going back.
    fn show_plan(&mut self, on: bool) {
        if !on || self.modal.is_some() {
            return;
        }
        if let Some(p) = self.play.as_mut().filter(|p| matches!(p.guide.outlook, Some(Outlook::Good))) {
            if p.play_naturally() {
                self.toast(Icon::Key, "Draw for now", "Playing that card yet could block the win.", false, false);
            }
        }
        let Some(p) = &self.play else { return };
        let now = p.history.len();
        match &p.guide.outlook {
            Some(Outlook::Good) => {
                let next = p.guide.line(now).map(|l| l[0]);
                if let Some(m) = next.filter(|_| !p.hint_hold) {
                    self.show_move(m, true);
                }
            }
            Some(Outlook::Rescue(_) | Outlook::Lost { .. }) if !p.guide.quiet => self.ask_rescue(),
            // the furthest line of a deal that can't be won
            Some(Outlook::Lost { .. }) if !p.hint_hold => {
                let next = p.guide.line(now).map(|l| l[0]).or_else(|| p.game.hint());
                if let Some(m) = next {
                    self.show_move(m, true);
                }
            }
            _ => {}
        }
    }

    /// Opens the box that says this position is lost and offers the way back.
    pub fn ask_rescue(&mut self) {
        self.sfx(Sfx::Invalid);
        self.open_modal(Modal::Rescue);
    }

    /// Takes the game back to where it can still be won (the player agreed).
    pub fn rescue(&mut self, guide_on: bool) {
        let Some(back) = self.play.as_mut().and_then(|p| p.go_back()) else { return };
        self.back_in_time(Sfx::Rewind);
        self.guide_me(guide_on);
        let s = if back == 1 { "" } else { "s" };
        let how = if guide_on { "Follow the golden cards from here." } else { "It can be won from here." };
        self.toast(Icon::Undo, &format!("Went back {back} move{s}"), how, false, true);
        self.persist();
    }

    /// "Keep playing": no more questions until the Solver is asked again.
    pub fn rescue_later(&mut self) {
        if let Some(p) = self.play.as_mut() {
            p.guide.quiet = true;
        }
    }

    /// For a deal that can't be won: shows the line that gets furthest.
    pub fn follow_far(&mut self) {
        let Some(p) = self.play.as_mut() else { return };
        if let Some(Outlook::Lost { far, .. }) = &p.guide.outlook {
            p.guide.known = Some(Known { at: p.history.len(), line: far.clone() });
        }
        p.guide.quiet = true;
        p.hint_hold = false;
    }

    fn guide_me(&mut self, on: bool) {
        if on && !self.prog.settings.k_solver {
            self.prog.settings.k_solver = true;
        }
    }

    /// What every step back has in common.
    pub fn back_in_time(&mut self, fx: Sfx) {
        let Some(p) = self.play.as_mut() else { return };
        p.stuck_told = false;
        p.sel = None;
        p.clear_hint();
        self.sfx(fx);
        self.dirty = true;
    }

    /// Hint: the next move of a line that wins, or the best-looking one.
    pub fn hint(&mut self) {
        if !self.guided() {
            return;
        }
        let Some(p) = self.play.as_mut() else { return };
        if p.finished || p.auto {
            return;
        }
        let now = p.history.len();
        let lost = matches!(p.guide.outlook, Some(Outlook::Rescue(_) | Outlook::Lost { .. }));
        let mut never = lost;
        if p.guide.line(now).is_none() && !lost {
            let nodes = if cfg!(target_arch = "wasm32") { 40_000 } else { 200_000 };
            match quick(&p.initial, &p.game, Aim::WIN, nodes) {
                Found::Win(line) if !line.is_empty() => {
                    p.guide.checked = false;
                    p.guide.known = Some(Known { at: now, line });
                }
                Found::Never => never = true,
                _ => {}
            }
        }
        p.play_naturally();
        let next = p.guide.line(now).map(|l| l[0]).or_else(|| p.game.hint());
        let Some(mv) = next else {
            // nothing to suggest: offer the way out (go back, Undo, Restart, New game)
            self.sfx(Sfx::Invalid);
            if self.modal.is_none() {
                self.open_modal(Modal::Stuck);
            }
            return;
        };
        let hold = self.prog.settings.k_solver;
        if let Some(p) = self.play.as_mut() {
            p.hints += 1;
        }
        self.show_move(mv, hold);
        self.sfx(Sfx::Hint);
        if never && !hold {
            let what = "This can't be won from here";
            self.toast(Icon::Key, what, "Tap Solver to go back to where it still can.", false, false);
        }
    }

    pub fn toggle_solver(&mut self) {
        if self.play.is_some() && !self.guided() {
            return;
        }
        let on = !self.prog.settings.k_solver;
        self.prog.settings.k_solver = on;
        if let Some(p) = self.play.as_mut() {
            p.clear_hint();
            p.guide.quiet = false;
        }
        self.persist();
        if on {
            self.toast(Icon::Key, "Solver on", "Follow the golden cards. Feats and level wins pause for this deal.", false, true);
        } else {
            self.toast(Icon::Key, "Solver off", "Hints only when you ask.", false, true);
        }
    }

    /// What the toolbar's Solver button says: (label, state).
    pub fn solver_label(&self) -> (String, SolverState) {
        let off = ("Solver".to_string(), SolverState::Off);
        let Some(p) = &self.play else { return off };
        if !self.solver_on() || p.finished {
            return off;
        }
        match &p.guide.outlook {
            None => ("Thinking".into(), SolverState::Thinking),
            Some(Outlook::Good) => match p.guide.line(p.history.len()) {
                Some(l) => (format!("{} to go", l.len()), SolverState::On),
                None => ("Solver".into(), SolverState::On),
            },
            Some(Outlook::Rescue(_)) => ("Go back".into(), SolverState::Lost),
            Some(Outlook::Lost { .. }) => ("No win".into(), SolverState::Lost),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SolverState {
    Off,
    Thinking,
    On,
    Lost,
}

/// The move counter at position `at` of the game being played.
fn moves_at(p: &Play, at: usize) -> u32 {
    if p.gap && at == 0 {
        return p.initial.moves();
    }
    p.history.get(at - p.gap as usize).map_or(0, |g| g.moves())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tstrio_core::{Difficulty, GameKind};

    fn play(p: &mut Play, m: Move) {
        assert!(p.game.is_legal(&m));
        let at = p.history.len();
        p.history.push(p.game.clone());
        p.moves.push(m);
        p.game.apply(&m);
        p.guide.moved(at, m);
    }
    fn plan(p: &mut Play) {
        let plan = Planner::new(p.positions(), Aim::WIN, Effort::LIGHT, p.guide.known.clone().map(|k| (k.at, k.line))).finish();
        p.planned(plan);
    }
    fn finish_along(p: &mut Play) {
        while !p.game.is_won() {
            let m = p.guide.line(p.history.len()).expect("a next move")[0];
            play(p, m);
        }
    }

    /// The Solver plays cards rather than drawing past them, and still wins.
    #[test]
    fn useful_cards_are_played_before_drawing() {
        let (mut past, mut games) = (0, 0);
        for seed in 0..12u32 {
            let opts = klondike::Options { draw: 1, scoring: klondike::Scoring::Standard };
            let (g, _) = Game::new_with(GameKind::Klondike, 900 + seed * 37, Difficulty::Medium, opts);
            let mut p = Play::new(g.clone(), g);
            plan(&mut p);
            while !p.game.is_won() {
                past += p.play_naturally() as u32;
                let m = p.guide.line(p.history.len()).expect("a next move")[0];
                play(&mut p, m);
            }
            games += 1;
        }
        assert!(past <= games * 4, "{past} draws past a playable card in {games} games");
    }

    /// Blunder on, ask the Solver, go back, stray, undo, go back again, win.
    #[test]
    fn lost_games_are_rescued_and_won() {
        for kind in GameKind::ALL {
            let mut rescued = 0;
            for seed in 1..60u32 {
                let (first, ok) = Game::new(kind, seed, Difficulty::Hard);
                if !ok {
                    continue;
                }
                let mut p = Play::new(first.clone(), first);
                while !p.game.is_stuck() && !p.game.is_won() && p.moves.len() < 150 {
                    let Some(m) = p.game.hint() else { break };
                    play(&mut p, m);
                }
                if p.game.is_won() {
                    continue;
                }
                plan(&mut p);
                let Some(Outlook::Rescue(r)) = p.guide.outlook.clone() else { continue };
                // one undo leaves one move fewer to go back
                if r.back > 1 {
                    p.game = p.history.pop().unwrap();
                    let m = p.moves.pop();
                    p.guide.undone(p.history.len(), m);
                    let Some(Outlook::Rescue(x)) = &p.guide.outlook else { panic!("still lost") };
                    assert_eq!(x.back, r.back - 1);
                }
                assert!(p.go_back().is_some());
                assert_eq!(p.history.len(), r.at);
                // leave the line and come back: the plan carries on
                if let Some(m) = p.game.hint() {
                    play(&mut p, m);
                    p.game = p.history.pop().unwrap();
                    let m = p.moves.pop();
                    p.guide.undone(p.history.len(), m);
                    assert!(p.guide.line(p.history.len()).is_some());
                }
                finish_along(&mut p);
                rescued += 1;
                if rescued == 4 {
                    break;
                }
            }
            assert!(rescued >= 3, "{kind:?}: only {rescued}");
        }
    }

    /// Undo all goes back to the deal in every game, and the Solver can go on from there.
    #[test]
    fn undo_all_goes_back_to_the_deal() {
        for kind in GameKind::ALL {
            for gap in [false, true] {
                let (first, _) = Game::new(kind, 7, Difficulty::Easy);
                let mut p = Play::new(first.clone(), first.clone());
                assert!(!p.can_undo_all());
                for _ in 0..12 {
                    let Some(m) = p.game.hint() else { break };
                    play(&mut p, m);
                }
                if gap {
                    p.history.drain(..3);
                    p.moves.drain(..3);
                    p.gap = true;
                }
                assert!(p.can_undo_all());
                p.undo_all();
                assert!(tstrio_core::record::same(&p.game, &first), "{kind:?}");
                assert!(p.history.is_empty() && p.moves.is_empty() && !p.gap && !p.can_undo_all());
                assert!(p.game.used_undo());
                plan(&mut p);
                finish_along(&mut p);
            }
        }
    }

    /// A game saved without its moves goes back to the deal's first position.
    #[test]
    fn a_game_without_its_history_restarts() {
        let (first, _) = Game::new(GameKind::Tripeaks, 7, Difficulty::Easy);
        let mut g = first.clone();
        while g.is_legal(&Move::T(tstrio_core::tripeaks::Move::Draw)) {
            g.apply(&Move::T(tstrio_core::tripeaks::Move::Draw));
        }
        let mut p = Play::new(g, first);
        p.gap = true;
        plan(&mut p);
        assert!(p.go_back().is_some_and(|n| n > 0));
        assert!(!p.gap && p.history.is_empty());
        finish_along(&mut p);
    }
}
