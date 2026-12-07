//! Properties of splitting a script into the statements a server runs.

use proptest::prelude::*;

use super::*;

fn config() -> ProptestConfig {
    ProptestConfig { cases: 256, failure_persistence: None, ..ProptestConfig::default() }
}

/// The inside of an ordinary string literal, written for a session that reads `\` as an escape
/// (`backslash`) or as a character. Either way it holds `;` and quotes.
fn literal(backslash: bool) -> BoxedStrategy<String> {
    let token = if backslash {
        prop_oneof![Just("a"), Just(";"), Just(" "), Just("''"), Just("\\'"), Just("\\\\"), Just("-- "), Just("/*")].boxed()
    } else {
        prop_oneof![Just("a"), Just(";"), Just(" "), Just("''"), Just("\\"), Just("-- "), Just("/*")].boxed()
    };
    proptest::collection::vec(token, 0..8).prop_map(|t| t.concat()).boxed()
}

/// Statements that each hold a string literal, as read with `backslash`.
fn script(backslash: bool) -> impl Strategy<Value = Vec<String>> {
    proptest::collection::vec(literal(backslash).prop_map(|l| format!("SELECT '{l}'")), 1..5)
}

/// A literal that may hold `\'`: where it ends is the session's to say.
fn either_literal() -> impl Strategy<Value = String> {
    proptest::collection::vec(prop_oneof![Just("a"), Just(";"), Just(" "), Just("\\'"), Just("\\"), Just("'")], 0..6)
        .prop_map(|t| t.concat())
}

/// The rest of a `GO` line: blanks, block comments (perhaps over several lines) and a `--` comment.
fn go_tail() -> impl Strategy<Value = String> {
    (
        proptest::collection::vec(
            prop_oneof![Just(" ".to_owned()), Just("\t".to_owned()), "[a-z \\n]{0,6}".prop_map(|c| format!("/*{c}*/"))],
            0..4,
        ),
        proptest::option::of("[a-z ]{0,6}"),
    )
        .prop_map(|(parts, line)| format!("{}{}", parts.concat(), line.map(|l| format!("-- {l}")).unwrap_or_default()))
}

proptest! {
    #![proptest_config(config())]

    /// a58b716a: a PostgreSQL session that reads `\` as an escape (standard_conforming_strings off)
    /// keeps `\'` and the `;` after it inside the string; one that doesn't ends the string there.
    /// Either way the script splits into the statements written for that session.
    #[test]
    fn a_literal_never_ends_a_statement_in_the_mode_it_was_written_for(
        (backslash, statements) in any::<bool>().prop_flat_map(|b| (Just(b), script(b))),
        newline in any::<bool>(),
    ) {
        let sql = statements.join(if newline { ";\n" } else { "; " });
        let got: Vec<String> = split_with(&sql, Engine::Postgres, backslash).into_iter().map(|s| s.text).collect();
        prop_assert_eq!(got, statements, "{}", sql);
    }

    /// a58b716a: a `GO` line may carry blanks, block comments and a line comment after it.
    #[test]
    fn a_go_line_with_comments_still_ends_a_batch(
        batches in proptest::collection::vec((0u32..1000).prop_map(|n| format!("SELECT {n}")), 1..5),
        tails in proptest::collection::vec((prop_oneof![Just("GO"), Just("go"), Just("Go")], go_tail()), 4),
    ) {
        let mut sql = batches[0].clone();
        for (batch, (go, tail)) in batches[1..].iter().zip(&tails) {
            sql.push_str(&format!("\n{go}{tail}\n{batch}"));
        }
        let got: Vec<String> = split(&sql, Engine::Mssql).into_iter().map(|s| s.text).collect();
        prop_assert_eq!(got, batches, "{:?}", sql);
    }

    /// 59009385: the cursor runs a statement alone only when PostgreSQL ends it in the same place
    /// whatever the session's standard_conforming_strings.
    #[test]
    fn the_cursor_runs_only_what_both_string_modes_agree_on(
        literals in proptest::collection::vec(either_literal(), 1..4),
        at in 0usize..200,
    ) {
        let sql = literals.iter().map(|l| format!("SELECT '{l}'")).collect::<Vec<_>>().join("; ");
        let offset = at.min(sql.len());
        if let Some(run) = runnable_statement_at(&sql, offset, Engine::Postgres) {
            for backslash in [false, true] {
                let read = statement_at_with(&sql, offset, Engine::Postgres, backslash).map(|s| s.text).unwrap_or_default();
                prop_assert_eq!(&read, &run, "{:?} at {} (backslash {})", sql, offset, backslash);
            }
        }
    }
}
