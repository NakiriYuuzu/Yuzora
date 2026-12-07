//! Properties of cells: how they sort and what an edit makes of them.

use proptest::prelude::*;

use super::*;

fn config() -> ProptestConfig {
    ProptestConfig { cases: 512, failure_persistence: None, ..ProptestConfig::default() }
}

/// A decimal written as text: its value as `mantissa * 10^-scale` and the text, with the sign, the
/// leading zeros and the trailing zeros a server or a person may write.
fn decimal() -> impl Strategy<Value = (i64, u32, String)> {
    (-100_000_000_000_000_000i64..100_000_000_000_000_000, 0u32..=18, 0usize..3, 0usize..3, any::<bool>()).prop_map(
        |(m, scale, lead, trail, plus)| {
            let mut digits = m.unsigned_abs().to_string();
            if scale > 0 {
                if digits.len() <= scale as usize {
                    digits.insert_str(0, &"0".repeat(scale as usize + 1 - digits.len()));
                }
                digits.insert(digits.len() - scale as usize, '.');
                digits.push_str(&"0".repeat(trail));
            }
            let sign = if m < 0 { "-" } else if plus { "+" } else { "" };
            (m, scale, format!("{sign}{}{digits}", "0".repeat(lead)))
        },
    )
}

/// `mantissa * 10^-scale` written plainly.
fn written(m: i64, scale: u32) -> (i64, u32, String) {
    let digits = format!("{:0>w$}", m.unsigned_abs(), w = scale as usize + 1);
    let (int, frac) = digits.split_at(digits.len() - scale as usize);
    let text = if scale == 0 { int.to_owned() } else { format!("{int}.{frac}") };
    (m, scale, format!("{}{text}", if m < 0 { "-" } else { "" }))
}

/// The exact value of `mantissa * 10^-scale`, in units of 10^-18.
fn exact(m: i64, scale: u32) -> i128 {
    i128::from(m) * 10i128.pow(18 - scale)
}

/// Money in cents, the way a server's locale prints it.
fn money() -> impl Strategy<Value = (i64, String)> {
    (-10_000_000_000_000i64..10_000_000_000_000, 0usize..2).prop_map(|(cents, style)| {
        let group = |n: u64, sep: char| {
            let s = n.to_string();
            let mut out = String::new();
            for (i, c) in s.chars().enumerate() {
                if i > 0 && (s.len() - i) % 3 == 0 {
                    out.push(sep);
                }
                out.push(c);
            }
            out
        };
        let (int, frac) = (cents.unsigned_abs() / 100, cents.unsigned_abs() % 100);
        let sign = if cents < 0 { "-" } else { "" };
        let text = match style {
            0 => format!("{sign}${}.{frac:02}", group(int, ',')),
            _ => format!("{sign}{},{frac:02} €", group(int, '.')),
        };
        (cents, text)
    })
}

/// A cell that is a number, as one of the three engines hands it over.
fn number_cell() -> impl Strategy<Value = Cell> {
    prop_oneof![
        any::<i64>().prop_map(Cell::Int),
        any::<f64>().prop_filter("finite", |f| f.is_finite()).prop_map(Cell::Float),
        decimal().prop_map(|(_, _, text)| Cell::text(text)),
    ]
}

/// Whether `read` is `listed` with some left out, in its order.
fn is_subsequence(read: &[String], listed: &[String]) -> bool {
    let mut listed = listed.iter();
    read.iter().all(|r| listed.any(|l| l == r))
}

proptest! {
    #![proptest_config(config())]

    /// 338afcfc: integers compare as integers, past what a float holds.
    #[test]
    fn integers_sort_exactly(a in any::<i64>(), near in -3i64..=3, far in any::<i64>(), numeric in any::<bool>()) {
        // Close neighbours are where a float would tie.
        for b in [a.saturating_add(near), far] {
            prop_assert_eq!(Cell::Int(a).compare(&Cell::Int(b), numeric), a.cmp(&b), "{} vs {}", a, b);
        }
    }

    /// 338afcfc: decimal text compares digit by digit, against decimal text and against an integer,
    /// also where the two are closer than a float tells apart.
    #[test]
    fn decimal_text_sorts_by_its_exact_value(
        ((am, ascale, a), (bm, bscale, b), i) in decimal().prop_flat_map(|a| {
            let (m, s) = (a.0, a.1);
            (
                Just(a),
                prop_oneof![decimal(), (-2i64..=2).prop_map(move |d| written(m.saturating_add(d), s))],
                prop_oneof![any::<i64>(), (-2i64..=2).prop_map(move |d| (m / 10i64.pow(s)).saturating_add(d))],
            )
        }),
    ) {
        let (ta, tb) = (Cell::text(a.clone()), Cell::text(b.clone()));
        prop_assert_eq!(ta.compare(&tb, true), exact(am, ascale).cmp(&exact(bm, bscale)), "{} vs {}", a, b);
        prop_assert_eq!(tb.compare(&ta, true), exact(bm, bscale).cmp(&exact(am, ascale)), "{} vs {}", b, a);
        let int = i128::from(i) * 10i128.pow(18);
        prop_assert_eq!(Cell::Int(i).compare(&ta, true), int.cmp(&exact(am, ascale)), "{} vs {}", i, a);
        prop_assert_eq!(ta.compare(&Cell::Int(i), true), exact(am, ascale).cmp(&int), "{} vs {}", a, i);
    }

    /// 4fca6bdd: NaN sorts after every number, and NaNs tie.
    #[test]
    fn nan_sorts_after_every_number(x in number_cell(), text_nan in any::<bool>()) {
        let nan = if text_nan { Cell::text("NaN") } else { Cell::Float(f64::NAN) };
        prop_assert_eq!(nan.compare(&x, true), Ordering::Greater, "{:?}", x);
        prop_assert_eq!(x.compare(&nan, true), Ordering::Less, "{:?}", x);
        prop_assert_eq!(nan.compare(&Cell::text("NaN"), true), Ordering::Equal);
    }

    /// 4fca6bdd: money sorts by its value whatever the locale prints, also against a plain integer.
    #[test]
    fn money_sorts_by_value_whatever_the_locale_prints((a, ta) in money(), (b, tb) in money(), units in -1_000_000i64..1_000_000) {
        prop_assert_eq!(Cell::text(ta.clone()).compare(&Cell::text(tb.clone()), true), a.cmp(&b), "{} vs {}", ta, tb);
        let units_cents = i128::from(units) * 100;
        prop_assert_eq!(Cell::text(ta.clone()).compare(&Cell::Int(units), true), i128::from(a).cmp(&units_cents), "{} vs {}", ta, units);
    }

    /// a58b716a: a number typed over a number of its own kind stays that kind; anything else is text.
    #[test]
    fn an_edited_number_stays_its_kind(i in any::<i64>(), f in any::<f64>().prop_filter("finite", |f| f.is_finite()), s in ".{0,8}") {
        prop_assert_eq!(Cell::Int(0).edited(i.to_string()), Cell::Int(i));
        prop_assert_eq!(Cell::Float(0.5).edited(f.to_string()), Cell::Float(f));
        prop_assert_eq!(Cell::Int(0).edited(format!("{i}.5")), Cell::text(format!("{i}.5")));
        for kind_less in [Cell::Null, Cell::text("x"), Cell::Bool(true)] {
            prop_assert_eq!(kind_less.edited(s.clone()), Cell::text(s.clone()));
        }
        if s.parse::<i64>().is_err() {
            prop_assert_eq!(Cell::Int(0).edited(s.clone()), Cell::text(s.clone()));
        }
    }

    /// 0144ad11: rows are of the table a description names exactly when their columns are its
    /// columns in its order, some perhaps left out.
    #[test]
    fn rows_are_of_a_description_exactly_when_their_columns_are_its_columns_in_order(
        listed in proptest::collection::hash_set("[a-e]{1,2}", 0..7).prop_map(|s| s.into_iter().collect::<Vec<_>>()),
        picks in proptest::collection::vec((0usize..10, any::<bool>()), 0..8),
    ) {
        let info = TableInfo {
            columns: listed
                .iter()
                .map(|n| ColumnInfo { name: n.clone(), type_name: String::new(), nullable: true, default: None, primary_key: None, generated: false })
                .collect(),
            ..TableInfo::default()
        };
        // Names from the description and some it does not have, in any order.
        let read: Vec<String> = picks
            .iter()
            .map(|(i, known)| match listed.get(*i % listed.len().max(1)) {
                Some(n) if *known => n.clone(),
                _ => format!("x{i}"),
            })
            .collect();
        let columns: Vec<Column> = read.iter().map(|n| Column::new(n.clone(), "")).collect();
        prop_assert_eq!(info.describes(&columns), is_subsequence(&read, &listed), "{:?} read, {:?} described", read, listed);
    }
}
