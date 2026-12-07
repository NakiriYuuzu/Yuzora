//! Properties of what the SVG child and the app say to each other (9bab2ba1),
//! over generated answers and requests.

use super::*;
use proptest::prelude::*;

fn config(cases: u32) -> ProptestConfig {
    ProptestConfig {
        cases,
        failure_persistence: None,
        ..ProptestConfig::default()
    }
}

/// A drawn answer: its sides within `max_edge`, and its pixels.
fn drawn() -> impl Strategy<Value = (u32, u32, u32, Vec<u8>)> {
    (1u32..12).prop_flat_map(|max_edge| {
        (1..=max_edge, 1..=max_edge).prop_flat_map(move |(w, h)| {
            (
                Just(max_edge),
                Just(w),
                Just(h),
                prop::collection::vec(any::<u8>(), (w * h * 4) as usize),
            )
        })
    })
}

/// `bytes` handed over in the pieces `cuts` make.
fn read(max_edge: u32, bytes: &[u8], cuts: &[prop::sample::Index]) -> Result<Raster, &'static str> {
    let mut at: Vec<usize> = cuts.iter().map(|c| c.index(bytes.len() + 1)).collect();
    at.extend([0, bytes.len()]);
    at.sort_unstable();
    let mut answer = Answer::new(max_edge);
    for w in at.windows(2) {
        answer.take(&bytes[w[0]..w[1]])?;
    }
    answer.finish()
}

proptest! {
    #![proptest_config(config(256))]

    /// An answer is read the same in any pieces; one cut short or with a byte
    /// past what its header names is not an answer.
    #[test]
    fn an_answer_is_the_same_in_any_pieces_and_nothing_else_is_one(
        (max_edge, w, h, pixels) in drawn(),
        cuts in prop::collection::vec(any::<prop::sample::Index>(), 0..6),
        short in 1usize..8,
        extra in any::<u8>(),
    ) {
        let mut bytes = answer_head(DRAWN, w, h).to_vec();
        bytes.extend(&pixels);
        let raster = read(max_edge, &bytes, &cuts).unwrap();
        prop_assert_eq!((raster.width, raster.height, &raster.rgba), (w, h, &pixels));
        let cut = &bytes[..bytes.len() - short.min(bytes.len())];
        prop_assert_eq!(read(max_edge, cut, &cuts).unwrap_err(), BAD_OUTPUT);
        let mut more = bytes.clone();
        more.push(extra);
        prop_assert_eq!(read(max_edge, &more, &cuts).unwrap_err(), BAD_OUTPUT);
    }

    /// A header that names a side past what was asked for (or none) is refused
    /// as it is read, before anything is held for its pixels.
    #[test]
    fn a_header_naming_more_than_was_asked_is_refused_before_anything_is_held(
        max_edge in 1u32..64,
        w in prop_oneof![1u32..=8, 0u32..=MAX_EDGE + 1, any::<u32>()],
        h in prop_oneof![1u32..=8, 0u32..=MAX_EDGE + 1, any::<u32>()],
    ) {
        prop_assume!(!(1..=max_edge).contains(&w) || !(1..=max_edge).contains(&h));
        let mut answer = Answer::new(max_edge);
        prop_assert_eq!(answer.take(&answer_head(DRAWN, w, h)), Err(BAD_OUTPUT));
        prop_assert!(answer.pixels.is_none());
    }

    /// A request is read back exactly when it is within the limits.
    #[test]
    fn a_request_is_read_back_only_within_the_limits(
        max_edge in prop_oneof![0u32..=MAX_EDGE + 2, any::<u32>()],
        len in prop_oneof![0usize..=(MAX_SVG_BYTES as usize + 2), 0usize..=u32::MAX as usize],
    ) {
        let fits = (1..=MAX_EDGE).contains(&max_edge) && len as u64 <= MAX_SVG_BYTES;
        prop_assert_eq!(read_request_head(&request_head(max_edge, len)), fits.then_some((max_edge, len)));
    }
}
