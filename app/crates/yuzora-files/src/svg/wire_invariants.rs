//! An answer read in any pieces, never past what its request allows
//! (docs/beta2/research/invariants-security.md).

use super::*;

#[test]
fn an_answer_reads_the_same_in_any_pieces_and_within_its_request() {
    // Bound: 5,000 seeded random answers (good, a wrong magic, each status,
    // sides 0 to 5 against a longest side of 1 to 4, pixels short, exact,
    // long, cut anywhere), each read whole and in random pieces.
    let mut seed: u64 = 0x5eed_0f5e_ed5e_ed01;
    let mut below = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n as u64) as usize
    };
    for case in 0..5_000 {
        let max_edge = 1 + below(4) as u32;
        let status = [DRAWN, UNREADABLE, 2][below(3)];
        let (width, height) = (below(6) as u32, below(6) as u32);
        let mut bytes = answer_head(status, width, height).to_vec();
        let wrong_magic = below(10) == 0;
        if wrong_magic {
            bytes[below(8)] ^= 1;
        }
        let named = width as usize * height as usize * 4;
        let len = match below(5) {
            0 => named.saturating_sub(1),
            1 => named + 1,
            2 => 0,
            _ => named,
        };
        bytes.extend((0..len).map(|_| below(256) as u8));
        if below(8) == 0 {
            bytes.truncate(below(bytes.len() + 1));
        }
        let read = |cuts: &[usize]| -> Result<(u32, u32, Vec<u8>), &'static str> {
            let mut a = Answer::new(max_edge);
            let mut from = 0;
            for &cut in cuts.iter().chain([bytes.len()].iter()) {
                a.take(&bytes[from..cut])?;
                from = cut;
            }
            a.finish().map(|r| (r.width, r.height, r.rgba))
        };
        let whole = read(&[]);
        let mut cuts: Vec<usize> = (0..below(5)).map(|_| below(bytes.len() + 1)).collect();
        cuts.sort_unstable();
        assert_eq!(read(&cuts), whole, "case {case}: pieces at {cuts:?}");
        if let Ok((w, h, rgba)) = &whole {
            assert!(!wrong_magic && status == DRAWN, "case {case}");
            assert!((1..=max_edge).contains(w) && (1..=max_edge).contains(h), "case {case}: {w}x{h} past {max_edge}");
            assert_eq!(rgba.len(), *w as usize * *h as usize * 4, "case {case}");
            assert_eq!(bytes.len(), ANSWER_HEAD + rgba.len(), "case {case}: bytes past the answer");
        }
    }
}
