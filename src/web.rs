//! What differs between the desktop and web builds: background jobs, the clock
//! and (web only) the browser's storage. The browser side is web/tstrio.js.

use std::sync::mpsc::{channel, Receiver};

/// Runs `f` off the main thread with a roomy stack (the solvers recurse deeply),
/// handing back its result. The web has no threads: there it runs straight away.
pub fn job<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Option<Receiver<T>> {
    let (tx, rx) = channel();
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::thread::Builder::new()
            .stack_size(64 << 20)
            .spawn(move || {
                let _ = tx.send(f());
            })
            .ok()?;
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = tx.send(f());
    }
    Some(rx)
}

/// Seconds since 1970 (UTC), with a fraction.
pub fn unix_secs() -> f64 {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())
    }
    #[cfg(target_arch = "wasm32")]
    {
        macroquad::miniquad::date::now()
    }
}

/// A moment (seconds since 1970) as the player's local date and time.
pub fn local(secs: i64) -> Option<chrono::NaiveDateTime> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        chrono::DateTime::from_timestamp(secs, 0).map(|d| d.with_timezone(&chrono::Local).naive_local())
    }
    #[cfg(target_arch = "wasm32")]
    {
        let offset = unsafe { ffi::tstrio_tz_offset(secs as f64) } as i64;
        chrono::DateTime::from_timestamp(secs + offset * 60, 0).map(|d| d.naive_utc())
    }
}

/// Is a full-screen button any use? Not in iPhone Safari (it has no such thing)
/// nor when the game was opened from the Home Screen (it already fills it).
pub fn can_fullscreen() -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    {
        true
    }
    #[cfg(target_arch = "wasm32")]
    {
        unsafe { ffi::tstrio_can_fullscreen() != 0 }
    }
}

/// Can this browser put the game on the device? (Never on the desktop build.)
pub fn can_install() -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    {
        false
    }
    #[cfg(target_arch = "wasm32")]
    {
        unsafe { ffi::tstrio_can_install() != 0 }
    }
}

/// Web: the server keeps a copy of this device's progress (serve.py --saves).
pub fn can_restore() -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    {
        false
    }
    #[cfg(target_arch = "wasm32")]
    unsafe {
        ffi::tstrio_can_restore() != 0
    }
}
/// Shows the copies to pick from.
pub fn restore() {
    #[cfg(target_arch = "wasm32")]
    unsafe {
        ffi::tstrio_restore()
    }
}

/// Opens the browser's installer, or the steps where a page can't do that.
pub fn install() {
    #[cfg(target_arch = "wasm32")]
    unsafe {
        ffi::tstrio_install()
    }
}

/// Extra randomness for new deals (the browser's crypto source on the web).
pub fn entropy() -> u64 {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::process::id() as u64
    }
    #[cfg(target_arch = "wasm32")]
    {
        (unsafe { ffi::tstrio_random() } * 4_294_967_296.0) as u64
    }
}

/// Waits a little before the next frame, as nothing on screen is moving.
pub fn rest() {
    #[cfg(not(target_arch = "wasm32"))]
    std::thread::sleep(std::time::Duration::from_millis(45));
    // (the browser side also ends the wait at the first touch or key)
    #[cfg(target_arch = "wasm32")]
    unsafe {
        ffi::tstrio_rest(150)
    }
}

/// Web: files still being fetched in the background, which is done frame by frame.
#[cfg(target_arch = "wasm32")]
pub static LOADING: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
pub fn loading() -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    {
        false
    }
    #[cfg(target_arch = "wasm32")]
    {
        LOADING.load(std::sync::atomic::Ordering::Relaxed) > 0
    }
}

#[cfg(target_arch = "wasm32")]
mod ffi {
    extern "C" {
        /// minutes to add to UTC for local time at that moment
        pub fn tstrio_tz_offset(secs: f64) -> f64;
        pub fn tstrio_random() -> f64;
        pub fn tstrio_rest(ms: u32);
        pub fn tstrio_can_fullscreen() -> i32;
        pub fn tstrio_can_install() -> i32;
        pub fn tstrio_install();
        pub fn tstrio_can_restore() -> i32;
        pub fn tstrio_restore();
        /// byte length of the stored value, or -1 if there is none
        pub fn tstrio_store_len(key: *const u8, key_len: u32) -> i32;
        pub fn tstrio_store_read(key: *const u8, key_len: u32, dst: *mut u8);
        pub fn tstrio_store_write(key: *const u8, key_len: u32, val: *const u8, val_len: u32);
    }
}

#[cfg(target_arch = "wasm32")]
pub fn storage_get(key: &str) -> Option<String> {
    let n = unsafe { ffi::tstrio_store_len(key.as_ptr(), key.len() as u32) };
    if n < 0 {
        return None;
    }
    let mut buf = vec![0u8; n as usize];
    unsafe { ffi::tstrio_store_read(key.as_ptr(), key.len() as u32, buf.as_mut_ptr()) };
    String::from_utf8(buf).ok()
}

#[cfg(target_arch = "wasm32")]
pub fn storage_set(key: &str, val: &str) {
    unsafe { ffi::tstrio_store_write(key.as_ptr(), key.len() as u32, val.as_ptr(), val.len() as u32) };
}
