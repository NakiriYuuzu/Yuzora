//! Properties of what a SQLite statement reports it returned.

use proptest::prelude::*;

use super::*;
use crate::config::ConnectionConfig;

fn config() -> ProptestConfig {
    ProptestConfig { cases: 24, failure_persistence: None, ..ProptestConfig::default() }
}

/// What one `execute` reported: the last statement's column names and rows.
#[derive(Default)]
struct Seen {
    names: Vec<String>,
    rows: Vec<Vec<Cell>>,
}

impl RowSink for Seen {
    fn columns(&mut self, columns: Vec<Column>) {
        self.names = columns.into_iter().map(|c| c.name).collect();
        self.rows.clear();
    }
    fn rows(&mut self, rows: Vec<Vec<Cell>>) -> bool {
        self.rows.extend(rows);
        true
    }
    fn done(&mut self, _: Option<u64>) {}
}

/// What another connection does to the table between two reads of this one.
#[derive(Clone, Debug)]
enum SchemaChange {
    Drop(usize),
    Rename(usize),
    Add,
}

fn change() -> impl Strategy<Value = SchemaChange> {
    prop_oneof![(0usize..6).prop_map(SchemaChange::Drop), (0usize..6).prop_map(SchemaChange::Rename), Just(SchemaChange::Add)]
}

fn select_all(conn: &mut LiteConn) -> Seen {
    let mut seen = Seen::default();
    crate::runtime::block_on(conn.execute("SELECT * FROM t", &mut seen)).unwrap();
    seen
}

proptest! {
    #![proptest_config(config())]

    /// 242c0549: after another connection changed the table, a statement names the columns whose
    /// values it returned, not the ones it was prepared with: each value is under its own column.
    #[test]
    fn a_statement_names_the_columns_whose_values_it_returned(
        width in 2usize..6,
        rows in 1usize..4,
        change in change(),
        case in any::<u32>(),
    ) {
        let dir = std::env::temp_dir().join(format!("yuzora-db-lite-prop-{}-{case}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t.sqlite");
        let other = Connection::open(&path).unwrap();
        let columns: Vec<String> = (0..width).map(|j| format!("c{j} TEXT")).collect();
        other.execute_batch(&format!("CREATE TABLE t ({});", columns.join(", "))).unwrap();
        for i in 0..rows {
            let values: Vec<String> = (0..width).map(|j| format!("'v{j}r{i}'")).collect();
            other.execute_batch(&format!("INSERT INTO t VALUES ({});", values.join(", "))).unwrap();
        }
        let config = ConnectionConfig { name: "p".into(), engine: Engine::Sqlite, path: path.display().to_string(), ..ConnectionConfig::default() };
        let mut conn = crate::runtime::block_on(LiteConn::connect(&ConnectSpec::new(config, None))).unwrap();
        prop_assert_eq!(select_all(&mut conn).names.len(), width);

        // Each column's name, and the value its rows hold: v<j>r<row>, or the default of an added one.
        let mut now: Vec<(String, Option<usize>)> = (0..width).map(|j| (format!("c{j}"), Some(j))).collect();
        match change {
            SchemaChange::Drop(k) => {
                let k = k % width;
                other.execute_batch(&format!("ALTER TABLE t DROP COLUMN c{k};")).unwrap();
                now.remove(k);
            }
            SchemaChange::Rename(k) => {
                let k = k % width;
                other.execute_batch(&format!("ALTER TABLE t RENAME COLUMN c{k} TO z{k};")).unwrap();
                now[k].0 = format!("z{k}");
            }
            SchemaChange::Add => {
                other.execute_batch("ALTER TABLE t ADD COLUMN added TEXT DEFAULT 'd';").unwrap();
                now.push(("added".into(), None));
            }
        }
        drop(other);
        let seen = select_all(&mut conn);
        drop(conn);
        let _ = std::fs::remove_dir_all(&dir);
        let names: Vec<String> = now.iter().map(|(n, _)| n.clone()).collect();
        prop_assert_eq!(&seen.names, &names);
        prop_assert_eq!(seen.rows.len(), rows);
        for (i, row) in seen.rows.iter().enumerate() {
            let expected: Vec<Cell> =
                now.iter().map(|(_, j)| Cell::text(j.map_or("d".to_owned(), |j| format!("v{j}r{i}")))).collect();
            prop_assert_eq!(row, &expected, "row {} under {:?}", i, names);
        }
    }
}
