//! Properties of what a text typed into a `datetime` cell becomes.

use chrono::Datelike;
use proptest::prelude::*;

use super::*;

fn config() -> ProptestConfig {
    ProptestConfig { cases: 512, failure_persistence: None, ..ProptestConfig::default() }
}

/// A real day of the calendar in the years `datetime` holds.
fn day() -> impl Strategy<Value = NaiveDate> {
    (1753i32..=9999, 1u32..=12, 1u32..=31).prop_filter_map("a real day", |(y, m, d)| NaiveDate::from_ymd_opt(y, m, d))
}

/// The day written year first, in a shape the server reads by the session's language.
fn year_first(d: NaiveDate) -> impl Strategy<Value = String> {
    let (y, m, dd) = (d.year(), d.month(), d.day());
    prop_oneof![
        Just(format!("{y}-{m:02}-{dd:02}")),
        Just(format!("{y}-{m}-{dd}")),
        Just(format!("{y}/{m}/{dd}")),
        Just(format!("{y}.{m:02}.{dd:02}")),
        Just(format!("{y}{m:02}{dd:02}")),
        Just(format!("{y}- {m:02}- {dd:02}")),
        Just(format!("{y} /{m}/{dd}")),
    ]
}

/// A time, as a person may write one, or something that is not one.
fn clock_text() -> impl Strategy<Value = String> {
    prop_oneof![
        Just(String::new()),
        (0u32..24, 0u32..60).prop_map(|(h, m)| format!("{h}:{m:02}")),
        (0u32..24, 0u32..60, 0u32..60, proptest::option::of("[0-9]{1,9}"))
            .prop_map(|(h, m, s, f)| format!("{h:02}:{m:02}:{s:02}{}", f.map(|f| format!(".{f}")).unwrap_or_default())),
        (1u32..=12, 0u32..60, prop_oneof![Just("AM"), Just("pm"), Just(" PM")]).prop_map(|(h, m, ap)| format!("{h}:{m:02}{ap}")),
        (0u32..24, 0u32..60).prop_map(|(h, m)| format!("{h}:{m:02}Z")),
        "[0-9: .apmZ+x-]{1,8}",
    ]
}

/// Where the time goes: after the date with `T` or blanks, or before it.
fn joined() -> impl Strategy<Value = (u8, String)> {
    (0u8..3, prop_oneof![Just(" ".to_owned()), Just("  ".to_owned()), Just("\t".to_owned())])
}

/// A text with no run of four or eight digits: no year-first date can be in it.
fn no_year_first() -> impl Strategy<Value = String> {
    proptest::collection::vec(
        (prop_oneof![Just(1usize), Just(2), Just(3), Just(5), Just(6), Just(7)], prop_oneof![Just("/"), Just(":"), Just(" "), Just("-"), Just("."), Just(" Jan "), Just("T")]),
        0..5,
    )
    .prop_map(|parts| parts.iter().map(|(n, sep)| format!("{}{sep}", "1".repeat(*n))).collect())
}

proptest! {
    #![proptest_config(config())]

    /// edeab4b8, e8e22c74: a year-first date anywhere in the text, with whatever time before or after it,
    /// is never left for the server to read by the login's language: it is sent as the date it says,
    /// or refused.
    #[test]
    fn a_year_first_date_is_never_the_sessions_to_read(
        (d, date) in day().prop_flat_map(|d| (Just(d), year_first(d))),
        clock in clock_text(),
        (place, gap) in joined(),
    ) {
        let typed = match place {
            0 => format!("{date}{gap}{clock}"),
            1 => format!("{date}T{clock}"),
            _ => format!("{clock}{gap}{date}"),
        };
        match classify(&typed) {
            DateText::Session => prop_assert!(false, "{:?} went to the session as typed", typed),
            DateText::Client(iso) => {
                let day = format!("{:04}-{:02}-{:02}T", d.year(), d.month(), d.day());
                prop_assert!(iso.starts_with(&day), "{:?} was sent as {}", typed, iso);
            }
            DateText::Refused => {}
        }
    }

    /// ebcaab12, e8e22c74: a year-first date and a 24-hour time are sent the one way every DATEFORMAT reads.
    #[test]
    fn a_date_and_a_time_are_sent_as_iso(
        d in day(),
        (h, m, s) in (0u32..24, 0u32..60, 0u32..60),
        t in any::<bool>(),
    ) {
        let typed = format!("{}{}{h}:{m:02}:{s:02}", d.format("%Y-%m-%d"), if t { "T" } else { " " });
        let expected = format!("{}T{h:02}:{m:02}:{s:02}", d.format("%Y-%m-%d"));
        prop_assert!(matches!(classify(&typed), DateText::Client(ref iso) if *iso == expected), "{:?}", typed);
        // What is sent reads the same way again.
        prop_assert!(matches!(classify(&expected), DateText::Client(ref iso) if *iso == expected));
    }

    /// edeab4b8: a text with no year-first date in it is the person's own writing, read by their session.
    #[test]
    fn a_text_without_a_year_first_date_is_the_sessions(typed in no_year_first()) {
        prop_assert!(matches!(classify(&typed), DateText::Session), "{:?}", typed);
    }
}
