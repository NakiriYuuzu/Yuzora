//! Which processes count and in which category, over rows from the process
//! table. Pure, so the tests need no real processes.
//!
//! - **app**: the app's own process.
//! - **core**: herdr-core's server and holders (`hc server status`) and
//!   everything under them: the terminals' programs and agents.
//! - **tools**: everything else under the app (git, ssh, database helpers,
//!   `hc connect`, a mod's `exec`). What can't be told apart lands here too.
//!
//! Each pid is counted once, in one category, so the categories always add up
//! to the total (memory, CPU and process count).

use serde::Serialize;
use std::collections::{HashMap, HashSet, VecDeque};

/// One process, as the table had it at the last refresh.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub pid: u32,
    pub parent: Option<u32>,
    /// Relative to one core: 100 is one core busy, and it can go past 100.
    pub cpu: f32,
    /// RSS, bytes.
    pub memory: u64,
}

/// What a set of processes uses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Usage {
    /// The arithmetic sum of each process's CPU (one core = 100): not divided
    /// by the number of cores, as in beta.1.
    pub cpu: f32,
    pub memory: u64,
    pub count: u32,
}

impl Usage {
    fn add(&mut self, row: &Row) {
        self.cpu += row.cpu;
        self.memory = self.memory.saturating_add(row.memory);
        self.count = self.count.saturating_add(1);
    }

    fn plus(self, other: Usage) -> Usage {
        Usage {
            cpu: self.cpu + other.cpu,
            memory: self.memory.saturating_add(other.memory),
            count: self.count.saturating_add(other.count),
        }
    }
}

/// One sample, by category. `total` is the three added up.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Usages {
    pub total: Usage,
    pub app: Usage,
    pub core: Usage,
    pub tools: Usage,
}

/// Aggregates the app's tree and herdr-core's. None when the app's own pid is
/// not in `rows` (nothing to report, which is not zero).
///
/// `core`: the server's and holders' pids; ones not in `rows` are skipped. The
/// core is walked first and never into the app: Yuzora started from a herdr
/// terminal is still the app, and what it starts is still its tools. A core
/// that runs under the app (started by its `hc connect`) is still the core.
pub fn aggregate(rows: &[Row], app: u32, core: &[u32]) -> Option<Usages> {
    let mut by_pid: HashMap<u32, &Row> = HashMap::new();
    let mut children: HashMap<u32, Vec<&Row>> = HashMap::new();
    for row in rows {
        if by_pid.contains_key(&row.pid) {
            continue;
        }
        by_pid.insert(row.pid, row);
        if let Some(parent) = row.parent {
            children.entry(parent).or_default().push(row);
        }
    }
    let app_row = by_pid.get(&app)?;

    let mut seen = HashSet::from([app]);
    let mut own = Usage::default();
    own.add(app_row);
    let core_roots: Vec<&Row> = core
        .iter()
        .filter_map(|pid| by_pid.get(pid).copied())
        .collect();
    let core = walk(core_roots, &children, &mut seen);
    let tools = walk(
        children.get(&app).cloned().unwrap_or_default(),
        &children,
        &mut seen,
    );
    Some(Usages {
        total: own.plus(core).plus(tools),
        app: own,
        core,
        tools,
    })
}

/// Breadth first from `starts`, skipping (and not entering) what's seen.
fn walk<'a>(
    starts: Vec<&'a Row>,
    children: &HashMap<u32, Vec<&'a Row>>,
    seen: &mut HashSet<u32>,
) -> Usage {
    let mut usage = Usage::default();
    let mut queue: VecDeque<&Row> = VecDeque::new();
    for row in starts {
        if seen.insert(row.pid) {
            usage.add(row);
            queue.push_back(row);
        }
    }
    while let Some(row) = queue.pop_front() {
        for kid in children
            .get(&row.pid)
            .map(Vec::as_slice)
            .unwrap_or_default()
        {
            if seen.insert(kid.pid) {
                usage.add(kid);
                queue.push_back(kid);
            }
        }
    }
    usage
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(pid: u32, parent: Option<u32>, cpu: f32, memory: u64) -> Row {
        Row {
            pid,
            parent,
            cpu,
            memory,
        }
    }

    /// The categories add up to the total, whatever got classified where.
    fn assert_conserved(u: &Usages) {
        assert_eq!(
            u.app.memory + u.core.memory + u.tools.memory,
            u.total.memory,
            "memory adds up"
        );
        assert_eq!(
            u.app.count + u.core.count + u.tools.count,
            u.total.count,
            "counts add up"
        );
        assert!(
            (u.app.cpu + u.core.cpu + u.tools.cpu - u.total.cpu).abs() < 1e-4,
            "cpu adds up"
        );
        assert_eq!(u.app.count, 1, "the app is one process");
    }

    #[test]
    fn nothing_when_the_app_is_not_in_the_table() {
        assert!(aggregate(&[row(1, None, 1.0, 100)], 999, &[]).is_none());
    }

    #[test]
    fn a_lone_app_is_the_whole_total() {
        // A sibling (20) is not the app's.
        let rows = [row(10, Some(1), 12.5, 4_096), row(20, Some(1), 99.0, 8_192)];
        let u = aggregate(&rows, 10, &[]).unwrap();
        let app = Usage {
            cpu: 12.5,
            memory: 4_096,
            count: 1,
        };
        assert_eq!(
            u,
            Usages {
                total: app,
                app,
                core: Usage::default(),
                tools: Usage::default()
            }
        );
    }

    #[test]
    fn grandchildren_are_tools_and_unrelated_trees_are_not_counted() {
        // 10 → 20 → 30; 40 → 41 belongs to nobody we measure.
        let rows = [
            row(10, Some(1), 1.0, 100),
            row(20, Some(10), 2.0, 200),
            row(30, Some(20), 4.0, 400),
            row(40, Some(1), 8.0, 800),
            row(41, Some(40), 16.0, 1_600),
        ];
        let u = aggregate(&rows, 10, &[]).unwrap();
        assert_eq!(
            u.tools,
            Usage {
                cpu: 6.0,
                memory: 600,
                count: 2
            }
        );
        assert_eq!(
            u.total,
            Usage {
                cpu: 7.0,
                memory: 700,
                count: 3
            }
        );
        assert_conserved(&u);
    }

    #[test]
    fn each_pid_counts_once() {
        let rows = [
            row(10, Some(1), 1.0, 100),
            row(20, Some(10), 2.0, 200),
            row(20, Some(10), 2.0, 200),
        ];
        let u = aggregate(&rows, 10, &[]).unwrap();
        assert_eq!(u.total.count, 2);
        assert_eq!(u.total.memory, 300);
    }

    #[test]
    fn a_parent_cycle_ends() {
        // 10 → 20 → 30 → 10.
        let rows = [
            row(10, Some(30), 1.0, 100),
            row(20, Some(10), 2.0, 200),
            row(30, Some(20), 4.0, 400),
        ];
        let u = aggregate(&rows, 10, &[]).unwrap();
        assert_eq!(u.tools.count, 2);
        assert_eq!(u.total.memory, 700);
        assert_conserved(&u);
    }

    #[test]
    fn an_exited_process_leaves_the_total() {
        let alive = [row(10, Some(1), 1.0, 100), row(20, Some(10), 2.0, 200)];
        let exited = [row(10, Some(1), 1.0, 100)];
        assert_eq!(aggregate(&alive, 10, &[]).unwrap().tools.count, 1);
        let after = aggregate(&exited, 10, &[]).unwrap();
        assert_eq!(after.tools.count, 0);
        assert_eq!(after.total.memory, after.app.memory);
    }

    #[test]
    fn the_core_daemon_and_its_terminals_are_core() {
        // The app (10) runs `hc connect` (11) and git (12 → 13). hc serve (50) is
        // launchd's, its holder (51) runs two shells (52, 53) and an agent (54).
        // Another session's core (60 → 61) is not this app's.
        let rows = [
            row(1, None, 0.0, 1),
            row(10, Some(1), 5.0, 1_000),
            row(11, Some(10), 0.5, 10),
            row(12, Some(10), 1.0, 20),
            row(13, Some(12), 1.0, 30),
            row(50, Some(1), 2.0, 500),
            row(51, Some(50), 0.5, 50),
            row(52, Some(51), 0.0, 5),
            row(53, Some(51), 0.0, 5),
            row(54, Some(53), 30.0, 300),
            row(60, Some(1), 9.0, 900),
            row(61, Some(60), 9.0, 900),
        ];
        let u = aggregate(&rows, 10, &[50, 51]).unwrap();
        assert_eq!(
            u.app,
            Usage {
                cpu: 5.0,
                memory: 1_000,
                count: 1
            }
        );
        assert_eq!(
            u.core,
            Usage {
                cpu: 32.5,
                memory: 860,
                count: 5
            }
        );
        assert_eq!(
            u.tools,
            Usage {
                cpu: 2.5,
                memory: 60,
                count: 3
            }
        );
        assert_eq!(
            u.total,
            Usage {
                cpu: 40.0,
                memory: 1_920,
                count: 9
            }
        );
        assert_conserved(&u);
    }

    #[test]
    fn a_holder_left_by_a_restart_still_counts_as_core() {
        // After `hc server restart` an old holder (51) drains under launchd, no
        // longer under the new server (55); status still lists it.
        let rows = [
            row(10, Some(1), 1.0, 100),
            row(51, Some(1), 1.0, 50),
            row(52, Some(51), 1.0, 5),
            row(55, Some(1), 1.0, 500),
            row(56, Some(55), 1.0, 50),
        ];
        let u = aggregate(&rows, 10, &[55, 51]).unwrap();
        assert_eq!(u.core.count, 4);
        assert_eq!(u.core.memory, 605);
        assert_conserved(&u);
    }

    #[test]
    fn yuzora_started_in_a_herdr_terminal_stays_the_app() {
        // hc serve (50) → holder (51) → zsh (52) → the app (10) → git (12).
        let rows = [
            row(50, Some(1), 1.0, 500),
            row(51, Some(50), 1.0, 50),
            row(52, Some(51), 1.0, 5),
            row(10, Some(52), 4.0, 1_000),
            row(12, Some(10), 2.0, 20),
        ];
        let u = aggregate(&rows, 10, &[50, 51]).unwrap();
        assert_eq!(
            u.core,
            Usage {
                cpu: 3.0,
                memory: 555,
                count: 3
            }
        );
        assert_eq!(
            u.tools,
            Usage {
                cpu: 2.0,
                memory: 20,
                count: 1
            }
        );
        assert_eq!(u.app.memory, 1_000);
        assert_conserved(&u);
    }

    #[test]
    fn a_core_under_the_app_is_still_core() {
        // Started by the app's `hc connect` (11), the server runs under the app.
        let rows = [
            row(10, Some(1), 1.0, 100),
            row(11, Some(10), 1.0, 10),
            row(50, Some(11), 2.0, 500),
            row(52, Some(50), 3.0, 5),
        ];
        let u = aggregate(&rows, 10, &[50]).unwrap();
        assert_eq!(
            u.core,
            Usage {
                cpu: 5.0,
                memory: 505,
                count: 2
            }
        );
        assert_eq!(
            u.tools,
            Usage {
                cpu: 1.0,
                memory: 10,
                count: 1
            }
        );
        assert_conserved(&u);
    }

    #[test]
    fn a_core_root_that_is_gone_or_the_app_counts_nothing() {
        let rows = [row(10, Some(1), 1.0, 100), row(20, Some(10), 2.0, 200)];
        let u = aggregate(&rows, 10, &[999, 10]).unwrap();
        assert_eq!(u.core, Usage::default());
        assert_eq!(u.tools.count, 1);
        assert_conserved(&u);
    }
    // ---- invariants (docs/beta2/research/invariants-models.md, "perf") ----

    use proptest::prelude::*;
    use std::collections::{BTreeMap, BTreeSet};

    /// Who lands where, by sets instead of a walk: the core is everything
    /// reachable from the core roots without entering the app; the tools are
    /// everything reachable from the app's children without entering the app
    /// or the core. The first row of a pid is the one that counts.
    fn classes(rows: &[Row], app: u32, core: &[u32]) -> Option<(BTreeSet<u32>, BTreeSet<u32>)> {
        let mut parent: BTreeMap<u32, Option<u32>> = BTreeMap::new();
        for r in rows {
            parent.entry(r.pid).or_insert(r.parent);
        }
        parent.get(&app)?;
        let kids = |p: u32| parent.iter().filter(move |(_, q)| **q == Some(p)).map(|(c, _)| *c).collect::<Vec<_>>();
        let close = |mut set: BTreeSet<u32>, avoid: &BTreeSet<u32>| loop {
            let more: BTreeSet<u32> = set.iter().flat_map(|p| kids(*p)).filter(|c| !avoid.contains(c) && !set.contains(c)).collect();
            if more.is_empty() {
                break set;
            }
            set.extend(more);
        };
        let only_app = BTreeSet::from([app]);
        let roots: BTreeSet<u32> = core.iter().copied().filter(|p| parent.contains_key(p) && *p != app).collect();
        let core_set = close(roots, &only_app);
        let mut avoid = core_set.clone();
        avoid.insert(app);
        let starts: BTreeSet<u32> = kids(app).into_iter().filter(|c| !avoid.contains(c)).collect();
        let tools = close(starts, &avoid);
        Some((core_set, tools))
    }

    fn usage_of(rows: &[Row], pids: &BTreeSet<u32>) -> (u64, u32) {
        let mut seen = BTreeSet::new();
        let mut memory = 0u64;
        for r in rows {
            if pids.contains(&r.pid) && seen.insert(r.pid) {
                memory = memory.saturating_add(r.memory);
            }
        }
        (memory, seen.len() as u32)
    }

    /// Everything the module promises about one aggregate.
    fn check_against_reference(rows: &[Row], app: u32, core: &[u32]) {
        let got = aggregate(rows, app, core);
        let Some((core_set, tools_set)) = classes(rows, app, core) else {
            assert!(got.is_none(), "no app row, no answer: {rows:?}");
            return;
        };
        let u = got.expect("the app is in the table");
        assert_eq!(u.app.count, 1, "the app is one process");
        assert!(core_set.is_disjoint(&tools_set) && !core_set.contains(&app) && !tools_set.contains(&app));
        assert_eq!((u.core.memory, u.core.count), usage_of(rows, &core_set), "core of {rows:?} app {app} core {core:?}");
        assert_eq!((u.tools.memory, u.tools.count), usage_of(rows, &tools_set), "tools of {rows:?} app {app} core {core:?}");
        // Conservation: the total is the three added up (memory and count exactly, as saturating sums).
        assert_eq!(u.total.memory, u.app.memory.saturating_add(u.core.memory).saturating_add(u.tools.memory));
        assert_eq!(u.total.count, u.app.count + u.core.count + u.tools.count);
        assert_eq!(u.total.cpu.to_bits(), (u.app.cpu + u.core.cpu + u.tools.cpu).to_bits());
        let distinct: BTreeSet<u32> = rows.iter().map(|r| r.pid).collect();
        assert!(u.total.count as usize <= distinct.len(), "each pid once");
    }

    /// Bounded proof: every table over pids 1..=4 (each pid absent, a root,
    /// or the child of any of the four, cycles included), every app pid and
    /// every set of core roots: 6^4 tables x 4 apps x 16 core sets = 82,944
    /// cases. Memory 1 << pid makes each class's memory name its exact set.
    #[test]
    fn exhaustive_over_four_pids() {
        let mut cases = 0;
        for code in 0..6u32.pow(4) {
            let rows: Vec<Row> = (1..=4u32)
                .filter_map(|pid| {
                    let digit = code / 6u32.pow(pid - 1) % 6;
                    let parent = match digit {
                        0 => return None,
                        1 => None,
                        p => Some(p - 1),
                    };
                    Some(row(pid, parent, pid as f32, 1 << pid))
                })
                .collect();
            for app in 1..=4 {
                for mask in 0..16u32 {
                    let core: Vec<u32> = (1..=4).filter(|p| mask & (1 << (p - 1)) != 0).collect();
                    check_against_reference(&rows, app, &core);
                    cases += 1;
                }
            }
        }
        assert_eq!(cases, 82_944);
    }

    fn table() -> impl Strategy<Value = Vec<Row>> {
        prop::collection::vec(
            (1..=10u32, prop::option::of(1..=10u32), 0.0f32..400.0, prop_oneof![0..1_000_000u64, Just(u64::MAX)]).prop_map(|(pid, parent, cpu, memory)| Row { pid, parent, cpu, memory }),
            0..14,
        )
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(4096))]

        /// Random tables (duplicates, cycles, saturating memory) against the reference.
        #[test]
        fn random_tables_match_the_reference(rows in table(), app in 1..=10u32, core in prop::collection::vec(1..=10u32, 0..4)) {
            check_against_reference(&rows, app, &core);
        }

        /// The order of the table doesn't matter (distinct pids): the same
        /// classes, memory and counts; CPU up to rounding.
        #[test]
        fn row_order_does_not_matter(rows in table(), app in 1..=10u32, core in prop::collection::vec(1..=10u32, 0..4), seed in any::<u64>()) {
            let mut seen = BTreeSet::new();
            let rows: Vec<Row> = rows.into_iter().filter(|r| seen.insert(r.pid)).map(|r| Row { memory: r.memory.min(1 << 40), ..r }).collect();
            let mut shuffled = rows.clone();
            let mut s = seed | 1;
            for i in (1..shuffled.len()).rev() {
                s ^= s << 13; s ^= s >> 7; s ^= s << 17;
                shuffled.swap(i, (s % (i as u64 + 1)) as usize);
            }
            let (a, b) = (aggregate(&rows, app, &core), aggregate(&shuffled, app, &core));
            prop_assert_eq!(a.is_some(), b.is_some());
            if let (Some(a), Some(b)) = (a, b) {
                for (x, y) in [(a.app, b.app), (a.core, b.core), (a.tools, b.tools), (a.total, b.total)] {
                    prop_assert_eq!((x.memory, x.count), (y.memory, y.count));
                    prop_assert!((x.cpu - y.cpu).abs() <= 1e-3 * x.cpu.abs().max(1.0));
                }
            }
        }
    }
}
