//! Properties for the fix to the machine LED (see the test's note).

use super::*;
use proptest::prelude::*;

proptest! {
    // 6c90de44: hc's states as Herdr's settings read them: `online` (older cores) is `connected`, and
    // `reconnecting` is `connecting`, whatever the layout says and wherever the machine is.
    #[test]
    fn online_is_connected_and_reconnecting_is_connecting(layout in proptest::option::of(proptest::sample::select(vec!["ready", "unavailable", "loading", "other"])), local in any::<bool>()) {
        let led_of = |state: &str| led(local, Some(&Host { name: "m".into(), state: Some(state.into()), ..Host::default() }), layout);
        prop_assert_eq!(led_of("online"), led_of("connected"));
        prop_assert_eq!(led_of("reconnecting"), led_of("connecting"));
    }
}
