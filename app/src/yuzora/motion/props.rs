//! Properties for the fix to a dialog that takes the place of one just closed (see the test's note).

use super::*;
use crate::window::OverlayKind;
use proptest::prelude::*;
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
enum Step {
    /// An overlay of kind \`k\` that arrived \`t\` ms after the start closes.
    Closed(u8, u64),
    /// A new overlay of kind \`k\` opens.
    Opens(u8),
    /// A frame is drawn.
    Frame,
}

fn kind(k: u8) -> OverlayKind {
    [OverlayKind::Dialog, OverlayKind::Popup, OverlayKind::Toast, OverlayKind::Window][k as usize % 4]
}

proptest! {
    // f31d7c70: a dialog or popup that opens in the same update one of its kind closed goes on from when that one
    // arrived, and takes its place only once; a toast or window never does; after a frame, nothing just closed.
    #[test]
    fn a_new_overlay_goes_on_from_the_one_it_replaces_once(steps in proptest::collection::vec(prop_oneof![(0u8..4, 0u64..1000).prop_map(|(k, t)| Step::Closed(k, t)), (0u8..4).prop_map(Step::Opens), Just(Step::Frame)], 1..20)) {
        let start = Instant::now();
        let now = start + Duration::from_secs(10);
        let mut handover = Handover::default();
        // The model: what closed since the last frame, (kind, arrived), for dialogs and popups.
        let mut closed: Vec<(u8, u64)> = Vec::new();
        for step in steps {
            match step {
                Step::Closed(k, t) => {
                    handover.closed(kind(k), Some(start + Duration::from_millis(t)));
                    if k % 4 < 2 {
                        closed.push((k % 4, t));
                    }
                }
                Step::Opens(k) => {
                    let want = match closed.iter().rposition(|(c, _)| *c == k % 4) {
                        Some(i) => start + Duration::from_millis(closed.remove(i).1),
                        None => now,
                    };
                    prop_assert_eq!(handover.arrives(kind(k), now), Some(want), "{:?}", step);
                }
                Step::Frame => {
                    handover.frame_drawn();
                    closed.clear();
                }
            }
        }
    }
}
