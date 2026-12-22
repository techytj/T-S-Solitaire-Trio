#![allow(dead_code)]
//! The web build's stand-in for the updater: the browser always loads the
//! newest copy from the server, so there is nothing to check or install.
//! Same names as update.rs so the rest of the game needs no changes.

pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug, PartialEq)]
pub enum Phase {
    Idle,
    Checking,
    Latest,
    Found { version: String, notes: Vec<String>, size: Option<u64> },
    Downloading { version: String, got: u64, total: u64 },
    Installing { version: String, note: String },
    Restarting,
    Failed { msg: String },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Manual(&'static str),
}

impl Kind {
    pub fn how(&self) -> &'static str {
        let Kind::Manual(why) = self;
        why
    }
    pub fn can_install(&self) -> bool {
        false
    }
}

pub struct Updater {
    phase: Phase,
    pub kind: Kind,
    pub newer: Option<String>,
}

impl Updater {
    pub fn new() -> Self {
        Updater { phase: Phase::Idle, kind: Kind::Manual("This web version is always the newest: reload the page to get updates."), newer: None }
    }
    pub fn phase(&self) -> Phase {
        self.phase.clone()
    }
    pub fn poll(&mut self) -> Phase {
        self.phase.clone()
    }
    pub fn busy(&self) -> bool {
        false
    }
    pub fn check(&mut self) {
        self.phase = Phase::Latest;
    }
    pub fn install(&mut self) {}
    pub fn cancel(&mut self) {
        self.phase = Phase::Idle;
    }
    #[allow(dead_code)]
    pub fn dismiss(&mut self) {
        self.phase = Phase::Idle;
    }
    pub fn preview(&mut self, p: Phase) {
        self.phase = p;
    }
}

pub fn headless(_install: bool) -> i32 {
    1
}

pub fn release_page() -> String {
    String::new()
}

pub fn open_page(_url: &str) {}
