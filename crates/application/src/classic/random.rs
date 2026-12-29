//! Historical integer-seeded MT19937 stream: little-endian seed words and 53-bit draws.
pub(super) struct Random {
    mt: [u32; 624],
    cursor: usize,
}
impl Random {
    pub fn new(seed: u64) -> Self {
        let mut mt = [0u32; 624];
        mt[0] = 19650218;
        for i in 1..624 {
            let prev = mt[i - 1];
            mt[i] = (prev ^ (prev >> 30))
                .wrapping_mul(1812433253)
                .wrapping_add(i as u32);
        }
        let key = [seed as u32, (seed >> 32) as u32];
        let words = if key[1] == 0 { 1 } else { 2 };
        let mut i = 1;
        for j in 0..(624 + 623) {
            let prev = mt[i - 1];
            let x = prev ^ (prev >> 30);
            mt[i] = if j < 624 {
                (mt[i] ^ x.wrapping_mul(1664525))
                    .wrapping_add(key[j % words])
                    .wrapping_add((j % words) as u32)
            } else {
                (mt[i] ^ x.wrapping_mul(1566083941)).wrapping_sub(i as u32)
            };
            i += 1;
            if i == 624 {
                mt[0] = mt[623];
                i = 1;
            }
        }
        mt[0] = 0x80000000;
        Self { mt, cursor: 624 }
    }
    fn word(&mut self) -> u32 {
        if self.cursor == 624 {
            for i in 0..624 {
                let bits = (self.mt[i] & 0x80000000) | (self.mt[(i + 1) % 624] & 0x7fffffff);
                self.mt[i] = self.mt[(i + 397) % 624]
                    ^ (bits >> 1)
                    ^ if bits & 1 == 1 { 0x9908b0df } else { 0 };
            }
            self.cursor = 0;
        }
        let mut x = self.mt[self.cursor];
        self.cursor += 1;
        x ^= x >> 11;
        x ^= (x << 7) & 0x9d2c5680;
        x ^= (x << 15) & 0xefc60000;
        x ^ (x >> 18)
    }
    pub fn draw(&mut self) -> f64 {
        (f64::from(self.word() >> 5) * 67108864. + f64::from(self.word() >> 6)) / 9007199254740992.
    }
}
#[test]
fn seed_words() {
    for (seed, first) in [
        (0, 0.8444218515250481),
        (7, 0.32383276483316237),
        ((1 << 61) + 5, 0.08206481923791453),
    ] {
        assert_eq!(Random::new(seed).draw(), first);
    }
}
