//! Properties of a result's pending edits, its sorted view and its write-back state.

use proptest::prelude::*;

use super::*;

fn config() -> ProptestConfig {
    ProptestConfig { cases: 256, failure_persistence: None, ..ProptestConfig::default() }
}

fn cell() -> impl Strategy<Value = Cell> {
    prop_oneof![
        Just(Cell::Null),
        any::<bool>().prop_map(Cell::Bool),
        any::<i64>().prop_map(Cell::Int),
        (-1e6f64..1e6).prop_map(Cell::Float),
        "[a-c ]{0,4}".prop_map(Cell::text),
    ]
}

fn target(owner: &str, read_only: Vec<usize>) -> EditTarget {
    EditTarget {
        connection: "c".into(),
        config: serde_json::from_value(serde_json::json!({"name": "c", "engine": "sqlite", "path": "t.sqlite"})).unwrap(),
        database: None,
        owner: owner.into(),
        table: ObjectRef { schema: String::new(), name: "t".into() },
        key: vec![0],
        read_only,
    }
}

/// A result of `rows` rows by 3 columns, numbered cells, owned by `owner`.
fn filled(owner: &str, rows: usize) -> Arc<Mutex<ResultSet>> {
    let set = create(owner, "select");
    {
        let mut r = lock(&set);
        r.columns = vec![Column::new("a", "int4"), Column::new("b", "text"), Column::new("c", "text")];
        r.rows = (0..rows).map(|i| vec![Cell::Int(i as i64), Cell::text(format!("b{i}")), Cell::text(format!("c{i}"))]).collect();
        r.complete = true;
    }
    set
}

proptest! {
    #![proptest_config(config())]

    /// ac8da51e: a cleared cell of a type with no empty value is the NULL it shows, never an empty
    /// string for the server to turn into 0 or 1900-01-01; a NULL left blank stays the NULL it was.
    /// 4fca6bdd: in a column that holds empty strings, a NULL typed into or entered on and left blank
    /// is an empty string, and opened and left it stays NULL.
    #[test]
    fn a_blank_cell_is_null_where_the_type_has_no_empty_value(
        original in cell(),
        initial in "[a-c0-9]{0,4}",
        blank in "[ \\t]{0,3}",
        meant in any::<bool>(),
    ) {
        let initial = if original.is_null() { String::new() } else { initial };
        let got = typed_value(&original, &initial, blank.clone(), meant, true);
        if original.is_null() {
            prop_assert_eq!(got, None);
        } else if blank != initial {
            prop_assert_eq!(got, Some(Cell::Null), "{:?} cleared", original);
        }
        // Where the type holds an empty string, the NULL becomes one only when it was meant.
        let null = typed_value(&Cell::Null, "", String::new(), meant, false);
        prop_assert_eq!(null, meant.then(|| Cell::text("")));
    }

    /// 4fca6bdd: rows that arrive after a sort are taken in where they sort, ties after the rows
    /// already there: the view is the stable sort of every row, however the rows came in.
    #[test]
    fn a_sorted_view_takes_in_rows_where_they_sort_however_they_arrive(
        values in proptest::collection::vec(prop_oneof![Just(None), (0i64..6).prop_map(Some)], 0..40),
        batches in proptest::collection::vec(0usize..8, 0..8),
        descending in any::<bool>(),
        sorted_after in 0usize..40,
    ) {
        let owner = "prop-sort-stream";
        let set = create(owner, "select");
        let rows: Vec<Vec<Cell>> =
            values.iter().enumerate().map(|(i, v)| vec![v.map_or(Cell::Null, |n| Cell::text(n.to_string())), Cell::Int(i as i64)]).collect();
        let mut r = lock(&set);
        r.columns = vec![Column::new("v", "int4"), Column::new("i", "int4")];
        let first = sorted_after.min(rows.len());
        r.push_rows(rows[..first].to_vec());
        r.sort_by(Some((0, descending)));
        let mut rest = rows[first..].iter().cloned();
        for size in batches {
            r.push_rows(rest.by_ref().take(size).collect::<Vec<_>>());
        }
        r.push_rows(rest);
        let mut expected: Vec<usize> = (0..rows.len()).collect();
        expected.sort_by(|a, b| {
            let o = rows[*a][0].compare(&rows[*b][0], true);
            if descending { o.reverse() } else { o }
        });
        let shown: Vec<usize> = (0..r.len()).map(|i| r.row_index(i)).collect();
        drop(r);
        release_owner(owner);
        prop_assert_eq!(shown, expected);
    }

    /// 4fca6bdd: a column the database computes never takes an edit.
    #[test]
    fn a_computed_column_never_holds_an_edit(
        read_only in proptest::collection::vec(0usize..3, 0..3),
        edits in proptest::collection::vec((0usize..4, 0usize..3, cell()), 0..12),
    ) {
        let owner = "prop-read-only";
        let set = filled(owner, 4);
        let mut r = lock(&set);
        r.editing = Editing::Editable(Box::new(target(owner, read_only.clone())));
        for (row, column, value) in edits {
            r.set_edit(row, column, value);
        }
        let held: Vec<u32> = r.edits.keys().map(|(_, c)| *c).collect();
        drop(r);
        release_owner(owner);
        prop_assert!(held.iter().all(|c| !read_only.contains(&(*c as usize))), "{:?} edited, {:?} computed", held, read_only);
    }

    /// 8c774be2, 7a2b4080: edits that are being written are not the result's to drop: a discard while
    /// the write runs keeps every one of them and says a write is running; once it is over they go.
    #[test]
    fn edits_being_written_survive_a_discard(
        edits in proptest::collection::vec((0usize..4, 0usize..3, cell()), 0..12),
        after in prop_oneof![Just(0u8), Just(1u8)],
    ) {
        let owner = "prop-discard";
        let set = filled(owner, 4);
        let mut r = lock(&set);
        for (row, column, value) in edits {
            r.set_edit(row, column, value);
        }
        let pending = r.edits.clone();
        r.write = WriteState::Writing(WriteStop::new());
        r.discard_edits();
        let (kept, summary) = (r.edits.clone(), r.summary());
        r.write = if after == 0 { WriteState::Idle } else { WriteState::failed("stopped") };
        r.discard_edits();
        let left = r.edits.len();
        drop(r);
        release_owner(owner);
        prop_assert_eq!(&kept, &pending);
        prop_assert!(summary.writing);
        prop_assert_eq!(summary.edits, pending.len());
        prop_assert_eq!(left, 0);
    }

    /// 5d6a1545: a failed write-back always has words to show.
    #[test]
    fn a_write_failure_is_never_blank(message in "[ \\t\\n]{0,3}|[a-z ]{1,12}") {
        match WriteState::failed(message.clone()) {
            WriteState::Failed(shown) => {
                prop_assert!(!shown.trim().is_empty());
                if !message.trim().is_empty() {
                    prop_assert_eq!(shown, message);
                }
            }
            other => prop_assert!(false, "{:?}", other),
        }
    }

    /// 8ca2de5c: a write-back makes what it wrote the rows' values, and an edit made while it was
    /// being written stays pending.
    #[test]
    fn what_was_written_is_committed_and_later_edits_stay_pending(
        before in proptest::collection::vec((0usize..4, 1usize..3, "[a-c]{1,2}"), 0..8),
        during in proptest::collection::vec((0usize..4, 1usize..3, "[a-c]{1,2}"), 0..8),
    ) {
        let owner = "prop-commit";
        let set = filled(owner, 4);
        let mut r = lock(&set);
        for (row, column, v) in &before {
            r.set_edit(*row, *column, Cell::text(v.clone()));
        }
        let written = r.edits.clone();
        for (row, column, v) in &during {
            r.set_edit(*row, *column, Cell::text(v.clone()));
        }
        let pending = r.edits.clone();
        r.commit_edits(&written);
        for ((row, column), value) in &written {
            prop_assert_eq!(&r.rows[*row as usize][*column as usize], value);
        }
        let expected: BTreeMap<(u32, u32), Cell> =
            pending.into_iter().filter(|(k, v)| written.get(k) != Some(v)).collect();
        prop_assert_eq!(&r.edits, &expected);
        drop(r);
        release_owner(owner);
    }
}
