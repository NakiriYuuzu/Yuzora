//! Properties of the commit mark and of the names table SQL is written with.

use proptest::prelude::*;

use super::*;

fn config() -> ProptestConfig {
    ProptestConfig { cases: 256, failure_persistence: None, ..ProptestConfig::default() }
}

#[derive(Clone, Debug)]
enum Step {
    /// A write-back starts, with a stop of its own.
    Starts,
    /// Stop is pressed for the write-back running now.
    Stop,
    /// The write-back gets to its COMMIT.
    Commit,
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![Just(Step::Starts), Just(Step::Stop), Just(Step::Commit)]
}

/// The names in a `[a].[b].[c]` SQL Server name, `]]` read back as `]`.
fn bracketed(mut s: &str) -> Option<Vec<String>> {
    let mut names = Vec::new();
    loop {
        s = s.strip_prefix('[')?;
        let mut name = String::new();
        loop {
            let at = s.find(']')?;
            name.push_str(&s[..at]);
            s = &s[at + 1..];
            match s.strip_prefix(']') {
                Some(rest) => {
                    name.push(']');
                    s = rest;
                }
                None => break,
            }
        }
        names.push(name);
        match s.strip_prefix('.') {
            Some(rest) => s = rest,
            None => return s.is_empty().then_some(names),
        }
    }
}

proptest! {
    #![proptest_config(config())]

    /// 648689c6, becdf5eb: a Stop pressed before the commit step keeps COMMIT from being sent, and the
    /// mark that says the database may have saved the edits is up only once COMMIT goes.
    #[test]
    fn commit_is_marked_only_when_no_stop_came_before_it(steps in proptest::collection::vec(step(), 1..16)) {
        let commit = CommitSent::default();
        let mut stop: Option<WriteStop> = None;
        let (mut sent, mut pressed) = (false, false);
        for s in steps {
            match s {
                Step::Starts => {
                    let fresh = WriteStop::new();
                    commit.arm(&fresh);
                    stop = Some(fresh);
                    (sent, pressed) = (false, false);
                }
                Step::Stop => {
                    if let Some(stop) = &stop {
                        stop.stop();
                        pressed = true;
                    }
                }
                Step::Commit => {
                    let goes = commit.mark();
                    prop_assert_eq!(goes, !pressed, "COMMIT sent after a Stop");
                    sent = !pressed;
                }
            }
            prop_assert_eq!(commit.is_sent(), sent);
        }
    }

    /// 01fc40a3: a SQL Server table's SELECT and count name the database the pane's connection was
    /// opened in, whatever a USE did since, and every name reads back as it is.
    #[test]
    fn sql_server_table_sql_names_the_panes_database(
        database in "[a-z\\]\\[. ]{1,6}",
        schema in "[a-z\\]\\[. ]{1,6}",
        name in "[a-z\\]\\[. ]{1,6}",
        limit in 1u64..100_000,
    ) {
        let table = ObjectRef { schema: schema.clone(), name: name.clone() };
        let select = select_sql(Engine::Mssql, Some(&database), &table, None, limit);
        let count = count_sql(Engine::Mssql, Some(&database), &table);
        let from = |sql: &str, head: &str| sql.strip_prefix(head).and_then(|s| s.strip_suffix(';')).map(str::to_owned);
        for qualified in [from(&select, &format!("SELECT TOP ({limit}) * FROM ")), from(&count, "SELECT COUNT_BIG(*) FROM ")] {
            let qualified = qualified.unwrap_or_default();
            prop_assert_eq!(bracketed(&qualified), Some(vec![database.clone(), schema.clone(), name.clone()]), "{}", qualified);
        }
    }
}
