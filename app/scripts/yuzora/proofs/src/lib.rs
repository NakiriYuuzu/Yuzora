//! Kani proofs for the pure parts of Yuzora's crates (see Cargo.toml).
//!
//! Each proven file comes in at the crate root with #[path], so its own paths
//! resolve from here (an inline module would look in a folder that isn't there):
//!
//!   #[path = "../../../../crates/yuzora-perf/src/tree.rs"]
//!   mod perf_tree;
//!
//! and its harnesses sit in a module of their own under #[cfg(kani)], one
//! #[kani::proof] per invariant. An ordinary build compiles only the sources.

#![allow(dead_code)]

#[path = "../../../../crates/yuzora-chat/src/chat.rs"]
mod chat;
// chat.rs reads paths through crate::host; of host, only how a path is written comes in.
#[path = "../../../../crates/yuzora-chat/src/host/paths.rs"]
mod host;
#[path = "../../../../crates/yuzora-chat/src/screen.rs"]
mod chat_screen;
#[path = "../../../../crates/yuzora-chat/src/token.rs"]
mod chat_token;

#[cfg(kani)]
mod chat_proofs {
    use crate::chat::{clip, days_from_civil, ms_since_1970};

    fn days_in(y: i64, m: i64) -> i64 {
        match m {
            2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        }
    }

    /// The day after a date is the next day number, and 1970-01-01 is day 0: so for
    /// every date utc_ms reads (four-digit years) days_from_civil is the days since
    /// 1970, never goes back, and never overflows.
    #[kani::proof]
    fn days_from_civil_counts_days() {
        let (y, m, d): (i64, i64, i64) = (kani::any(), kani::any(), kani::any());
        kani::assume((0..=9999).contains(&y) && (1..=12).contains(&m) && 1 <= d && d <= days_in(y, m));
        let (ny, nm, nd) = if d < days_in(y, m) {
            (y, m, d + 1)
        } else if m < 12 {
            (y, m + 1, 1)
        } else {
            (y + 1, 1, 1)
        };
        assert_eq!(days_from_civil(ny, nm, nd), days_from_civil(y, m, d) + 1);
        assert_eq!(days_from_civil(1970, 1, 1), 0);
    }

    /// No time utc_ms reads overflows its sum: the fields it passes are digits (so >= 0),
    /// the year four of them and the fraction three.
    #[kani::proof]
    #[kani::unwind(7)]
    fn ms_since_1970_never_overflows() {
        let n: [i64; 6] = kani::any();
        kani::assume(n[0] <= 9999 && n.iter().all(|&v| v >= 0));
        let frac: i64 = kani::any();
        kani::assume((0..=999).contains(&frac));
        let _ = ms_since_1970(&n, frac);
    }

    /// clip cuts between characters: what it keeps is a prefix.
    #[kani::proof]
    #[kani::unwind(6)]
    fn clip_cuts_between_characters() {
        let b: [u8; 4] = kani::any();
        let len: usize = kani::any();
        kani::assume(len <= b.len());
        let Ok(s) = std::str::from_utf8(&b[..len]) else { return };
        let n: usize = kani::any();
        kani::assume(n <= 4);
        let c = clip(s, n);
        assert!(s.starts_with(c.strip_suffix('…').unwrap_or(&c)));
    }
}

#[cfg(kani)]
mod chat_screen_proofs {
    /// Cutting a choice's number off a line cuts between characters.
    #[kani::proof]
    #[kani::unwind(8)]
    fn strip_number_cuts_between_characters() {
        let b: [u8; 6] = kani::any();
        let len: usize = kani::any();
        kani::assume(len <= b.len());
        let Ok(s) = std::str::from_utf8(&b[..len]) else { return };
        assert!(s.ends_with(crate::chat_screen::strip_number(s)));
    }
}

#[cfg(kani)]
mod chat_token_proofs {
    /// same is equality, for every pair of tokens up to 8 bytes.
    #[kani::proof]
    #[kani::unwind(10)]
    fn same_is_equality() {
        let (a, b): ([u8; 8], [u8; 8]) = (kani::any(), kani::any());
        let (la, lb): (usize, usize) = (kani::any(), kani::any());
        kani::assume(la <= 8 && lb <= 8);
        let (Ok(a), Ok(b)) = (std::str::from_utf8(&a[..la]), std::str::from_utf8(&b[..lb])) else { return };
        assert_eq!(crate::chat_token::same(a, b), a == b);
    }
}
