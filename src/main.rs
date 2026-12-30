// No console window on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! T&S Solitaire Trio: Klondike, Pyramid and TriPeaks with daily challenges
//! and achievements. Native desktop app written in Rust.

mod app;
mod art;
mod celebrate;
mod guide;
mod help;
mod intro;
mod layout;
mod lobby;
mod perf;
mod people;
#[cfg_attr(target_arch = "wasm32", path = "update_web.rs")]
mod update;
mod screens;
mod sound;
mod store;
mod grand;
mod table;
mod tex;
mod ui;
mod web;
mod work;

use app::{App, Script};
use macroquad::miniquad::conf::{Icon, LinuxBackend, Platform};
use macroquad::prelude::*;

fn arg_value(name: &str) -> Option<String> {
    let args: Vec<String> = std::env::args().collect();
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}
fn has_arg(name: &str) -> bool {
    std::env::args().any(|a| a == name)
}

fn icon() -> Icon {
    let px = |png: &[u8]| art::png(png).0;
    Icon {
        small: px(include_bytes!("../assets/icons/16x16.png")).try_into().unwrap_or([0; 1024]),
        medium: px(include_bytes!("../assets/icons/32x32.png")).try_into().unwrap_or([0; 4096]),
        big: px(include_bytes!("../assets/icons/64x64.png")).try_into().unwrap_or([0; 16384]),
    }
}

/// Linux keeps freed memory for itself unless told otherwise: have the big buffers that
/// loading pictures needs handed straight back.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
fn tidy_memory() {
    unsafe extern "C" {
        fn mallopt(param: i32, value: i32) -> i32;
    }
    const M_MMAP_THRESHOLD: i32 = -3;
    const M_ARENA_MAX: i32 = -8;
    // SAFETY: plain settings of the C library, made before any other thread starts
    unsafe {
        mallopt(M_MMAP_THRESHOLD, 256 * 1024);
        mallopt(M_ARENA_MAX, 2);
    }
}

fn window_conf() -> Conf {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    tidy_memory();
    let (mut w, mut h) = (1280, 820);
    if let Some(s) = arg_value("--size") {
        if let Some((a, b)) = s.split_once('x') {
            w = a.parse().unwrap_or(w);
            h = b.parse().unwrap_or(h);
        }
    }
    Conf {
        window_title: "T&S Solitaire Trio".to_string(),
        window_width: w,
        window_height: h,
        high_dpi: true,
        sample_count: 4,
        window_resizable: true,
        icon: Some(icon()),
        platform: Platform {
            linux_wm_class: "tstrio",
            linux_backend: LinuxBackend::X11WithWaylandFallback,
            // (--bench: no vsync, so frame times show the real headroom)
            swap_interval: Some(if perf::bench_secs().is_some() { 0 } else { 1 }),
            ..Default::default()
        },
        ..Default::default()
    }
}

fn print_help() {
    println!(
        "T&S Solitaire Trio {}\n\nUsage: tstrio [options]\n\n  --selftest [file.png]   deal a game, play a move, optionally save a screenshot, then exit\n  --shot <scene> <file>   save a screenshot of a scene (home, klondike, pyramid, tripeaks,\n                          win, settings, stats, achievements, calendar, newgame, stuck)\n  --screenshot <file.png> start normally, draw 120 frames, save a picture, exit
  --self-test <file.json> play a Klondike deal by script and save move/act/hud results
  --size <W>x<H>          start with this window size\n  --version               print the version\n\nProgress is saved in {}",
        env!("CARGO_PKG_VERSION"),
        store::data_dir().display()
    );
}

/// Set once the game loop is running (the OpenGL window was created).
static STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn main() {
    // --update [check|install]: the updater without a window (testing)
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--update") {
        let install = args.get(i + 1).is_some_and(|a| a == "install");
        std::process::exit(update::headless(install));
    }
    if has_arg("--version") {
        println!("tstrio {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    let result = std::panic::catch_unwind(|| macroquad::Window::from_config(window_conf(), run()));
    if result.is_err() {
        if !STARTED.load(std::sync::atomic::Ordering::SeqCst) {
            // the window could not be opened: usually no OpenGL driver
            #[cfg(windows)]
            software_gl_fallback();
            eprintln!("Could not open the game window. Please update your graphics driver.");
        }
        std::process::exit(1);
    }
}

/// Windows PCs without a 3D graphics driver (virtual machines, remote desktop,
/// basic display adapters) have no modern OpenGL. The installer ships a copy of
/// the game next to Mesa's software OpenGL in "softgl"; run that instead.
#[cfg(windows)]
fn software_gl_fallback() {
    let Ok(me) = std::env::current_exe() else { return };
    let Some(dir) = me.parent() else { return };
    if dir.file_name().is_some_and(|n| n.eq_ignore_ascii_case("softgl")) {
        return; // already the software copy
    }
    let soft = dir.join("softgl").join("tstrio.exe");
    if !soft.exists() {
        return;
    }
    let status = std::process::Command::new(soft)
        .args(std::env::args_os().skip(1))
        .env("GALLIUM_DRIVER", "llvmpipe")
        .status();
    std::process::exit(status.ok().and_then(|s| s.code()).unwrap_or(1));
}

async fn run() {
    STARTED.store(true, std::sync::atomic::Ordering::SeqCst);
    if has_arg("--version") {
        println!("tstrio {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    if has_arg("--help") || has_arg("-h") {
        print_help();
        return;
    }
    let bench_secs = perf::bench_secs();
    let script = if bench_secs.is_some() {
        Some(Script::Bench)
    } else if let Some(out) = arg_value("--screenshot") {
        Some(Script::Screenshot { out, frames: 0 })
    } else if let Some(out) = arg_value("--self-test") {
        Some(Script::Check { out, step: 0, t: 0.0, tries: 0, results: vec![] })
    } else if has_arg("--selftest") {
        let out = arg_value("--selftest").filter(|s| !s.starts_with("--"));
        Some(Script::SelfTest { out, step: 0, t: 0.0 })
    } else if let Some(scene) = arg_value("--shot") {
        let args: Vec<String> = std::env::args().collect();
        let i = args.iter().position(|a| a == "--shot").unwrap();
        let out = args.get(i + 2).cloned().unwrap_or_else(|| format!("{scene}.png"));
        Some(Script::Shot { scene, out, step: 0, t: 0.0 })
    } else {
        None
    };
    // web: the card and table art, drawn at build time (see art::prebuilt_list)
    #[cfg(target_arch = "wasm32")]
    {
        if let Ok(bin) = macroquad::file::load_file("art.bin").await {
            art::prebuilt::load(&bin);
        }
        web::LOADING.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        macroquad::experimental::coroutines::start_coroutine(async {
            // (a phone just waking up can fail the first time)
            for _ in 0..5 {
                if let Ok(bin) = macroquad::file::load_file("art-extra.bin").await {
                    art::prebuilt::load(&bin);
                    break;
                }
                for _ in 0..120 {
                    next_frame().await;
                }
            }
            web::LOADING.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
        });
    }
    let mut app = App::new(script);
    // save the game in progress before the window closes
    prevent_quit();
    let mut bench = bench_secs.map(perf::Bench::new);
    let mut bench_part = usize::MAX;
    loop {
        if let Some(b) = bench.as_mut() {
            b.begin();
            // a quarter each: the home screen, Klondike, Pyramid, TriPeaks
            let part = (((b.elapsed() / b.secs) * 4.0) as usize).min(3);
            if part != bench_part {
                bench_part = part;
                b.scene(["home", "klondike", "pyramid", "tripeaks"][part]);
                app.intro = None;
                if part > 0 {
                    let k = [tstrio_core::GameKind::Klondike, tstrio_core::GameKind::Pyramid, tstrio_core::GameKind::Tripeaks][part - 1];
                    app.new_game(k, tstrio_core::Difficulty::Easy, None);
                }
            }
        }
        // installed: close so the new version can start
        if app.updater.poll() == update::Phase::Restarting {
            app.quit = true;
        }
        app.frame().await;
        if let Some(b) = bench.as_mut() {
            if b.end() {
                break;
            }
        }
        if app.quit || is_quit_requested() {
            break;
        }
        next_frame().await;
    }
    app.persist();
    std::process::exit(app.exit_code);
}
