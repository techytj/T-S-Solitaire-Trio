# T&S Solitaire Trio — mechanics sheet

Every value below comes from the game's own source (copied unchanged from
`~/opencode/Solitaire/app/native`). Line numbers are in this folder's copy. The core
scoring, XP, deal and timing numbers were checked against the exact source lines; a few
line ranges for larger blocks (achievement list, challenge templates) come from read-through notes.

## Code map

| Part | File | What it does |
|---|---|---|
| Rules engine (no I/O) | `crates/tstrio-core/src/` | `cards.rs` deck + seeded RNG, `klondike.rs` / `pyramid.rs` / `tripeaks.rs` rules + solvers, `progress.rs` stats/daily/achievements, `season.rs` XP, levels, challenges, events, badges, `lib.rs` the `Game`/`Move` wrapper |
| App | `src/` | `main.rs` window + command-line, `app.rs` game flow (deal, move, undo, hint, finish, XP), `table.rs` frame loop, input, card drawing, scripted runs, `screens.rs` HUD, home and dialogs, `layout.rs` card positions, `art.rs` SVG card art, `sound.rs` sounds, `work.rs` slow jobs off the main thread, `ui.rs` widgets, `store.rs` saving |
| Packaging | `packaging/`, `.github/workflows/release.yml` | deb / rpm / Arch / tar.gz / Windows NSIS installer (paths still assume the old `native/` folder; untested here) |

Deals are deterministic: mulberry32 RNG + Fisher–Yates (`cards.rs:32-69`), the same
as the earlier browser version. Retry seeds are `base + i × 7919` (`cards.rs:124`).

## Klondike (`klondike.rs`)

| Value | Easy | Medium | Hard | Source |
|---|---|---|---|---|
| Cards drawn | option | option | option | Settings → Klondike (daily challenges and events: always 1) |
| Deal proven winnable | yes | yes | yes | `klondike.rs` `new_game_with`, solver budget 30,000 nodes, under the player's draw count and Vegas pass limit |
| Obvious moves win | yes | yes | no | `forgiving`, see below |
| Stock passes | unlimited | unlimited | unlimited | `klondike.rs:160-170` |

Scoring (`klondike.rs:165-215`): waste→foundation +10, waste→tableau +5,
tableau→foundation +10, foundation→tableau −15, turning a tableau card up +5,
recycling the waste −100 (Draw 1) or −20 (Draw 3). Score never goes below 0.
Win bonus (`app.rs:955`): `round(70000 / max(seconds, 30)) × 10`.
Shows "No more moves" when play is dead (see options below). When every card is face up (the deck turned over too) and the
rest can play itself, the player is told once and an Auto-complete button appears (setting, on by
default; key A). Nothing moves until it is pressed; then one card goes every 0.095 s (0.04 s with
reduce motion).

### Klondike options (Settings → Klondike)

- **Cards per draw:** Draw 1 or Draw 3 (free play; daily challenges and events keep their own rules).
- **Scoring:** Standard (above); **Las Vegas** — each deal costs $52, each card sent to a foundation
  pays $5 (−$5 back down), no time bonus, Draw 1 allows 1 pass and Draw 3 allows 3 passes, money can
  go negative; **Cumulative Vegas** — same, with the money carried in a bank between games
  (shown in the score, reset from Settings).
- **Layout style:** Classic, or Compact (tighter columns and fans, bigger cards).
- **Layout direction:** Left (stock on the left) or Right (stock and waste on the right, foundations on the left).
- **Solver hints:** On keeps the next move of a solution highlighted (solver on a background thread,
  60,000 positions; falls back to the best-looking move). Modelled on the APK's Solver: it plans the whole
  winning line once and the player follows the golden card move by move (`App::solver_line`); a move that
  leaves the line shows "Off the Solver's path" and it plans again. If the position is a dead end it rewinds
  (like the APK's `play_solver_rewind`): it tries the last 80 positions newest first (15,000 nodes each),
  then the oldest kept position (200,000), takes back that many moves (counts as Undo) and shows the line from
  there (`solver_search`, test `solver_rewinds_to_a_winnable_position`). Undo history is not saved when the app
  closes, so a resumed dead end restarts the deal (`Play::initial`, 400,000 nodes) and shows the line from the
  start (`solver_restart`, test `solver_recovers_a_resumed_dead_end`, from a real stuck Easy TriPeaks daily). The "No moves" dialog offers a gold
  "Use Solver" button, as the APK's "No Moves Remaining" popup does.
  Every new deal and Restart switches it back off (`set_game` when `fresh`); resuming a saved game keeps it.
- **Solver = no rewards:** once the solver is on during a deal (`Play::solver_used`, set in `run_solver`,
  saved with the game, kept through Restart and Next board), that deal gives no XP, achievements, challenge
  crowns or event stages, and is left out of Statistics (so later achievement checks can't count it).
- Solver: using it costs nothing, as in the APK (no XP penalty appears in its rules or text): a solver-assisted game counts in stats and earns XP, victories and daily goals like any other.
- Levels: Easy winnable deals, Medium winnable deals with no Ace face up at the start, Hard winnable deals
  the solver can't crack within its first 1,500 positions (`HARD_MIN_NODES`).
- Every hand in every game is proven winnable before it is dealt: seeds are tried (`base + i·7919`, up to
  1,000; `cards.rs` `MAX_DEAL_TRIES`) until the solver wins one; a free-play deal that still came back
  unproven is re-dealt with a fresh seed (`app.rs` `deal`). Checked by `tests/every_deal_winnable.rs` and
  `examples/winnable_bench.rs` (1,260 deals, all proven; slowest 0.44 s, Klondike Hard Draw 1).
- **No more moves:** after each move a search (3,000 positions) checks whether any sequence of plays,
  stock passes included, can still turn a card face up or reach a foundation. If not, the
  "No more moves" box offers Undo, Restart, Home and New game (in daily challenges and events: Undo, Restart and Home) (once per position; Undo re-arms it).

## Pyramid (`pyramid.rs`)

7 rows / 28 cards; 24-card stock lying face up. Below the pyramid: the stock's top card on the
left, the draw button in the middle (turns that card onto the waste on the right; when the stock is
empty it turns the waste back over, if passes remain), and the waste. There is no pairs pile: cleared cards fly off the right-hand edge. Both the stock's top card and the
waste's top card are playable, with pyramid cards or with each other. Pairs that add up to 13
clear (A=1, J=11, Q=12); a King clears alone. A card is free when both cards below are gone.

| Value | Easy | Medium | Hard | Source |
|---|---|---|---|---|
| Passes through the deck | unlimited | 3 | 2 | `pyramid.rs:9-15` |
| Deal proven winnable | yes | yes | yes | solver budget 25,000, 40 seeds |

Scoring: pyramid card +10, stock or waste card +5, clearing the pyramid +500 (`pyramid.rs`, `take`/`apply`).
Win bonus (`app.rs:956`): `max(300 − seconds, 0) × 2`.
Kings never clear by themselves: tapping a free King clears it at once (`table.rs`, `tap_card`).
"Next board" carries the score into the next deal (`app.rs:469`).

## TriPeaks (`tripeaks.rs`)

28 cards in three peaks (rows of 3/6/9/10), 23-card stock + 1 starting waste card.
Play an uncovered card one rank above or below the waste card.

| Value | Easy | Medium | Hard | Source |
|---|---|---|---|---|
| King↔Ace wrap | switch, on | switch, on | switch, on | free play: `Settings::t_wrap`, on by default and at every level but Grandmaster (`tripeaks::can_wrap`); dailies and events always wrap |
| Deal proven winnable | yes | yes | yes | solver budget 40,000; Hard also not solvable within 300 positions |

Scoring (`tripeaks.rs:139-152`): each card +50 × current streak; a peak +500, the third
peak +1500; win +100 per card left in the stock. Drawing resets the streak.
Win bonus (`app.rs:957`): `max(180 − seconds, 0) × 5`. "Next board" carries the score.

## Controls (`table.rs:77-106`, `table.rs:190-265`)

Tap/click a card = best move (Klondike foundation first; Pyramid select then pair).
Drag (starts after 6 px) for Klondike. Click stock or Space/Enter = draw.
Ctrl/Cmd+Z undo, with Shift restart, H hint, N new-game dialog, F11 full screen, Esc close / home.
Undo: up to 400 steps (`app.rs:705`), restores score too, but marks the game "used undo"
(breaks No-Undo goals). Hint: Klondike shows the top-ranked candidate move, or the stock (`klondike.rs:342-350`);
Pyramid and TriPeaks ask the solver (6,000 / 8,000 nodes) and fall back to any legal move.
The highlight pulses for 1.7 s.

## HUD (`screens.rs:113-250`, `app.rs:18-37`)

Top bar 64 px (56 px under 640 px wide): Back square (to home), XP pill with the game's level ball and
that game's total XP, "Score: N" on the right. Second line (44 / 34 px): level and rules on the left,
moves and time on the right. Bottom toolbar 74 px (64 px on phones), up to 720 px wide: New (picks a
level; in daily challenges and events it is Restart instead, which starts the challenge over from its first board, `restart`), Solver (switches Solver hints on/off), Hint, Restart (the same deal again, clock from zero, `restart`; free play only), Undo, More (menu: Restart,
Home, Daily challenges, Victories, Statistics, Settings, Sound, Full screen). Disabled buttons are dimmed.
Pyramid and TriPeaks draw a darker band behind the stock row. Pyramid shows a pairs chart (K, Q A, J 2, 10 3, 9 4, 8 5, 7 6) in the
table's top-right corner, shrunk to stay clear of the pyramid; the selected card's row lights up (`table.rs` `pairs_chart`).

## Progress (`season.rs`, `progress.rs`)

- Levels follow the APK: each game levels on its own; XP to the next level comes from a 40-step table
  (150, 800, 1200, 1600, 1800, 2000 … 5100, 5250), then 5,250 a level (`season.rs LEVEL_XP`, `level_need`).
  There is no overall player level; the two "level in any game" victories use the best one (`best_level`).
- Titles change every 5 levels: Beginner, Recruit, Enthusiast, Apprentice, Aficionado, Specialist, Graduate,
  Talented, Skilled, Seasoned, Expert, Veteran, Pro, Card Shark, Genius, Master, Superstar, Ace, Champion,
  Legend; from level 100 "<Game> Grandmaster 1-9", then Bronze/Silver/Gold/Diamond Grandmaster at 200/300/400/500
  (`level_title`, `game_level_title`).
- Home screen difficulty button (`Modal::Options`): the same choices as the New game box with OK and Cancel. OK only
  stores them for the next Play; if a started game has other choices it asks first (`Modal::ConfirmOptions`,
  `App::choose_options`, checked by `--shot choices`).
- New game chooser (APK style, `screens.rs Modal::NewGame`): Klondike Draw 1 / Draw 3 toggle, Pyramid and
  TriPeaks 1 / 2 / 3 boards toggle, then 7 choices with their XP: Easy, Medium, Hard, Expert, Master,
  Grandmaster, Random. Draw 3 has no Easy (starts at Medium, `klondike::fit_level`). Expert / Master /
  Grandmaster deals are proven winnable but must survive 4,000 / 10,000 / 25,000 solver positions
  (`Difficulty::tough`, measured with `examples/tier_nodes.rs`); Pyramid gives them 2 passes, TriPeaks Grandmaster
  never wraps.
  Random is any shuffle, unchecked, and earns no XP (the APK makes Random XP a premium perk).
- Win XP (APK rewards table, `win_xp`): Klondike 300 / 500 / 700 / 1,000 / 2,000 / 3,000; Pyramid and TriPeaks
  for a set of 1 board 150 / 250 / 350 / 500 / 800 / 1,600, 2 boards 400 / 600 / 800 / 1,200 / 2,000 / 4,000,
  3 boards 700 / 1,000 / 1,500 / 2,000 / 3,000 / 6,000, paid when the set's last board is cleared. Losses earn no XP.
- Daily challenge XP by tier 300/500/1000/2000/3000; event stages 300/500/1000; event finished +300.
  Achievements give points, not XP.
- Daily challenges: 3 a day, one per game (Klondike, Pyramid, TriPeaks), each at a tier picked at random from the date (Easy … Expert, never Grandmaster), with at most one Expert a day, and on that day the other two are Easy; otherwise at most two Medium (`DAILY_TIERS`, `MAX_MEDIUM_PER_DAY`, `daily_tiers`); a perfect day is all 3 (`season.rs` `challenges_for`).
- Level-based difficulty (`season.rs skill_band`, `challenge_tier`, `event_tier`, `deal_rules`): each game's
  level puts the player in a band, New 1-4, Learning 5-14, Seasoned 15-29, Expert 30+. Daily challenges:
  New tops out at Medium, Learning at Hard, Seasoned gets the day's roll, Expert never gets Easy. Event stages
  (Easy/Medium/Hard) are one step easier for New and one step harder for Expert, by the level in that stage's
  game, and pay the tier's XP. Deals: New/Learning always Easy rules; Seasoned Medium rules on Hard/Expert;
  Expert Medium rules, Hard on Expert. Every daily deal is still checked winnable. The day's levels are fixed
  (`Progress::day_levels`, `lock_day`) when its first challenge or event game starts. The calendar shows
  "Tier · Game · Lv N" and the deal when harder than Easy.
- Challenge types (APK's, `season.rs templates`): Solve (Klondike) / Board (Pyramid, TriPeaks), Score, Card and
  Combo (TriPeaks streak), each with Timed ("in 8:00 or less") and Moves ("in no more than 130 moves") versions,
  plus multi-board Board challenges ("Clear 2 boards", Pyramid/TriPeaks Hard+). Score and Card goals complete the
  moment they are met (`Target::reach_score`, `cards`, counted from `Game::cleared`); Board goals need every board
  (`Target::boards`, each board a fixed deal from the challenge seed). The type shows in the calendar and game header.
- Daily event: 3 stages (Easy/Medium/Hard), 12 event names, trophy on completion.
- Each challenge and event stage has its own game in progress (`saved_goals`, by objective id, newest 60 kept), beside
  one free-play game per game (`saved_games`); nothing started ends another (`--shot switch`).
- The third challenge of a day, or an event's last stage, opens the celebration (`src/grand.rs`) before the results.
- Month badges: Bronze 10, Silver 20, Gold every day of perfect days.
- 40 achievements (`progress.rs ACHIEVEMENTS`, 1,070 points), modelled on the APK's:
  Klondike 10/100 wins, J-Q-K of a suit to a foundation back to back, win never having more than 7 cards in a
  column, 5 waste cards played in a row before drawing, win on Draw 3, win on Hard;
  Pyramid 10/100 wins, 3 cards in a row removed from stock/waste only, top three waste cards used, Hard,
  reach board 3, clear a board in 2 minutes; TriPeaks 10/100 wins, a 14-card streak, peak tips cleared last,
  Hard, reach board 3, clear a board in 90 s; Challenges first, perfect day, 50 Easy/Medium/Expert, 100 in all,
  10 per game, an Expert challenge per game under 5 minutes, gold month badge; Events first trophy, play 10,
  10 trophies, National Solitaire Day (May 22, all stages); Global level 10 and 25.
  Skill feats are tracked move by move (`feats.rs`). Each has points, a progress count for counting
  achievements and a past-tense text once earned.
- Achievements screen (`screens.rs achievements_body`): count and points earned with a bar; tabs All, Klondike,
  Pyramid, TriPeaks, Challenges, Events, Global; medallion cards with a gold rim when earned (grey with a lock
  until then), points pill, "Earned <date>" or a progress bar. Shown to the player as "Victories"; earning one shows "Victory unlocked!".
- One-time reset (`Progress::system` < 3, `store.rs load`): achievements, XP and levels start fresh under the
  new rules; stats, challenge and event history and settings are kept; the old file is copied once to
  `progress-before-reset.json`. Scripted runs never load or save progress.
- Daily deals are meant to be fun: every challenge and event stage deals on Easy rules
  (`Tier::rules`), and `Game::new_winnable` only accepts a deal a casual player wins by taking the
  obvious move each turn (`casual_win` in each game; Klondike follows the Hint, Pyramid takes any King
  or pair, TriPeaks plays any fitting card from the lowest row) and that is `forgiving` (see "How deals are
  picked"); TriPeaks' casual line also reaches a streak of 6 (`RELAXED_STREAK`). The playout is
  also the proof the deal is winnable, and `Game::solve` falls back to it, so the Solver always has a line. Test:
  `tests/daily_deals_relaxed.rs` (61 days × 6 deals). The tier changes only the goal and the XP.
  Goals are gentle: win, a roomy time limit (6–15 min), no Undo, 400+ points, streak 5–6, or 2 peaks
  (`season.rs` `templates`).
- Legacy: `progress.rs` still has an older one-per-game daily system (`daily_for`, `goals`);
  nothing in the app calls it any more. The live system is `season.rs`.
- How to play (`help.rs`): four panels per game, words from `Rules` (the game on the table, or the next deal's). Offered
  once before a player's first game of each kind (`Settings::help_seen`); the clock stops while it is open (`help_clock`).
- Settings are in four groups (`screens.rs` `SETTINGS`): Cards & table, Sound, Klondike, App (updates and reset);
  a side list on wide screens, tabs on phones.
- Settings defaults (`progress.rs:67-94`): sound on, volume 0.8, back "midnight", felt
  "emerald", auto-complete on, reduce motion off, every game on Easy.

## Screens

Home: header (Menu, Victories count beside it from 760 px wide, the T&S logo, the player's name and coloured disc), then tiles: one per game (original
illustration, that game's level on the plate above the design, CONTINUE ribbon when a saved game exists; tapping opens New game or resumes),
and small tiles for Daily challenges, Today's event and Victories. 3 columns at 720 px and wider, else 2.
The playing cards (`assets/cards.pack`: three styles of 52, five backs) are rendered by `packaging/art/cards.py`
and packed by `pack_cards.py`; buttons, panels, switches and card slots (`assets/ui.png`) by `ui_kit.py` and
`pack_ui.py`, and drawn in one go each (`ui.rs piece`: only the middle stretches). The logo, loading-screen cards and app icon (`assets/logo`, `assets/icons`) come from the same 3D models
(`packaging/art/logo.py`, `pack_logo.py`). The three home cards are pictures (`assets/home`), modelled in 3D and path-traced ahead of time by
`packaging/art/home_cards.py` (Blender) and packed by `pack_home_cards.py`. Nothing is lit or shaded while
playing: the game draws one picture per card. The level is written into that picture when it changes
(`app.rs engrave_levels`), not drawn on top of it, and so is the light in the rim: it runs clockwise from
the top centre and shows how far the player is towards that game's next level (`art.rs light_rim`).
Dialogs: Menu, Settings, Stats, Achievements, Calendar, Win, No more moves, New game (`app.rs:139-150`).
Menu: a full-height side panel that slides in from the left (0.22 s ease-out), modelled on the layout of the APK's
home "burger" menu: level medallion and title on top, then grouped rows (GAMES: Klondike/Pyramid/TriPeaks with
gold-rimmed round medallions in each game's colour; DAILY: Daily challenges, Victories, Statistics; OPTIONS:
Settings, Sound, Full screen; Home first when opened in a game), version at the foot. Width min(86% of screen,
360); rows 44/48/52 tall by screen height; scrolls when short; tap outside or X closes (`screens.rs side_menu`).

## Feel (`app.rs`, `table.rs`)

Card move 0.27 s (0.12 s with reduce motion), deal adds 0.08 s, cards 1.4× as tall as wide,
invalid move shakes 0.4 s, toasts 2.0 / 3.4 s,
confetti gravity 260 px/s². Sounds are made at start-up (`sound.rs`) from recorded cards, harp and vibraphone, with a few synthesized ones.
Win celebration (`celebrate.rs`, `app.rs` `celebrate`/`celebrate_exit`): the 52 cards fly into one of 8 patterns
(Ring, Spiral, Heart, Star, Suit rows, Fan, Flower, Waterfall), picked at random and never the same twice
in a row; 0.018 s between cards, 0.9 s each; the pattern holds 0.6 s, then every card flies outwards off
the screen, sweeping round from the top over 0.55 s (0.75 s each). The results open as the last cards
leave (about 3.5 s; 0.4 s with reduce motion, which skips the cards). The table stays empty until the next deal.
On a roll: each Pyramid pair (not a King, which has no note and leaves the run alone), each Klondike card sent to a foundation and each card of a TriPeaks streak plays the next step of a 20-step harp and vibraphone tune (`ROLL` in `sound.rs`), with a rolled chord every fifth card.
Longer runs go round again from step 11. Cards less than 0.4 s apart (Auto-complete, or fast fingers) play a light tap and one short harp note each instead (`FLURRY`, `App::roll`). Drawing from the deck starts the tune again, and Undo steps it back one (`app.rs` `do_move`, `Play::sound_run`).

## Checks added in this workspace

- `--screenshot <png>`: opens normally, draws 120 frames, saves the window, exits.
- `--self-test <json>`: deals Klondike Easy, taps the stock (act), taps a movable card (move),
  reads the HUD values drawn that frame (hud).
- Both (and the old `--selftest` / `--shot`) start with empty progress and never save,
  so your real progress file is never touched.
- A normal start uses the same progress file as the installed game
  (`~/.local/share/tstrio/progress.json`). If it can't be read, it is set
  aside as `progress-damaged.json` and `progress-last-good.json` (copied each time progress loads properly) takes
  its place, or empty progress if there is none (`store.rs` `load`). Still keep `Progress` changes backward compatible
  (`#[serde(default)]`) or set `TSTRIO_DATA_DIR` while developing.
- macroquad has no "open without focus" option, so the `--screenshot` window takes focus briefly.

## How deals are picked for each level

Modelled on how a commercial solitaire app (studied from its Android package, no code or data copied)
grades its "solvable" deals: every deal there is pre-solved, stored with its winning line, and filed
under a level by how many moves that line takes (longer = harder), plus a few "super easy" deals for each
player's first 5 games of a kind. Here the same ideas run live:

- **Move bands:** the solver's winning line must be long enough (`klondike::hard_band`, `HARD_MIN_MOVES`).
  Hard only. Klondike Draw 1 ≥128, Draw 3 ≥117; Pyramid ≥44; TriPeaks ≥50. Roughly the longest third measured
  on this solver (`examples/solution_lengths.rs`); they sit on top of the existing level rules and checks.
- **Easy and Medium: obvious moves win.** `forgiving` in each game deals the hand to 100 casual players
  (`cards.rs` `CASUAL_PLAYERS`) who take any obvious move at random and draw only when there is none. Easy
  lets none of them lose (TriPeaks: 5; Klondike Vegas: 8), Medium at most 8. Dailies and events use the same
  check. Up to 8,000 seeds are tried. Medium stays harder through its rules: no Ace showing, 3 passes; TriPeaks
  Medium differs only in how many casual players may lose (`examples/wrap_levels.rs` measures every level with and without wrap). Test: `tests/obvious_moves_win.rs`; measured with `examples/easy_bench.rs`.
- Still every deal proven winnable (`examples/winnable_bench.rs`: 1260/1260, worst ≈0.34 s).

## Logo

Three fanned emblem cards (Klondike left, TriPeaks right, Pyramid in front), "T&S" in cast gold and "SOLITAIRE
TRIO" in pearl; the app icon has them on a rounded green lacquer square with a gold rim, and leaves the lettering
out at 48 px and below. All rendered by `packaging/art/logo.py` and packed by `pack_logo.py` into `assets/logo`
(loading screen, home header) and `assets/icons`.

