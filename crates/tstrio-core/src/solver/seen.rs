//! A set of 64-bit position keys: open addressing, no per-entry allocation.
//! (The searches look up millions of positions; this is several times faster and
//! smaller than a `HashSet` of byte strings.)

pub struct Seen {
    slots: Vec<u64>,
    len: usize,
    mask: usize,
}

/// Mixes the bits of a key (splitmix64's finaliser).
#[inline]
pub fn mix(mut x: u64) -> u64 {
    x ^= x >> 30;
    x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

impl Default for Seen {
    fn default() -> Self {
        Seen::new()
    }
}

impl Seen {
    pub fn new() -> Seen {
        Seen { slots: vec![0; 1 << 12], len: 0, mask: (1 << 12) - 1 }
    }
    pub fn len(&self) -> usize {
        self.len
    }
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
    pub fn clear(&mut self) {
        // a big table is given back rather than wiped
        if self.slots.len() > 1 << 16 {
            *self = Seen::new();
        } else {
            self.slots.fill(0);
            self.len = 0;
        }
    }
    /// Adds a key; true when it was not there yet.
    #[inline]
    pub fn insert(&mut self, key: u64) -> bool {
        let key = if key == 0 { 1 } else { key };
        let mut i = mix(key) as usize & self.mask;
        loop {
            let s = self.slots[i];
            if s == key {
                return false;
            }
            if s == 0 {
                break;
            }
            i = (i + 1) & self.mask;
        }
        self.slots[i] = key;
        self.len += 1;
        if self.len * 3 > self.slots.len() * 2 {
            self.grow();
        }
        true
    }
    fn grow(&mut self) {
        let old = std::mem::take(&mut self.slots);
        self.slots = vec![0; old.len() * 2];
        self.mask = self.slots.len() - 1;
        for k in old {
            if k != 0 {
                let mut i = mix(k) as usize & self.mask;
                while self.slots[i] != 0 {
                    i = (i + 1) & self.mask;
                }
                self.slots[i] = k;
            }
        }
    }
}
