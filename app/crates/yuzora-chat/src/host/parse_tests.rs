//! The parsers and path rules, on every platform: what one computer reads, another may have
//! written (a Linux /proc, a Windows path seen from macOS).

use super::*;

#[test]
fn proc_stat_reads_past_a_name_with_parentheses_and_spaces() {
    let tail = "S 77 1234 1234 0 -1 4194560 300 0 0 0 5 2 0 0 20 0 1 0 987654 1000 200";
    assert_eq!(proc_stat(&format!("1234 (foo (bar) 1) {tail}")), Some(ProcStat { ppid: 77, start: 987_654 }));
    assert_eq!(proc_stat(&format!("1234 (node) {tail}")), Some(ProcStat { ppid: 77, start: 987_654 }));
    assert_eq!(proc_stat(&format!("1234 (a) b) c) {tail}")), Some(ProcStat { ppid: 77, start: 987_654 }));
    assert_eq!(proc_stat("1234 (short) S 77"), None, "cut short");
    assert_eq!(proc_stat("no name at all"), None);
}

#[test]
fn the_boot_time_is_the_btime_line() {
    let stat = "cpu  1 2 3 4\ncpu0 1 2 3 4\nintr 5\nctxt 6\nbtime 1765260000\nprocesses 7\n";
    assert_eq!(boot_time(stat), Some(1_765_260_000));
    assert_eq!(boot_time("cpu 1 2 3\n"), None);
}

#[test]
fn a_filetime_counts_from_1601() {
    const TO_1970: u64 = 116_444_736_000_000_000;
    assert_eq!(filetime(TO_1970), Some(UNIX_EPOCH));
    assert_eq!(filetime(TO_1970 + 10_000_000 * 90 + 5), Some(UNIX_EPOCH + Duration::from_nanos(90_000_000_500)));
    assert_eq!(filetime(TO_1970 - 1), None, "before 1970");
}

#[test]
fn the_processes_below_one_are_found_nearest_first_and_bounded() {
    let table = parse_table(" 10  1\n 20 10\n 30 20\n 31 20\n 40 30\n 50 40\n 60 50\n 99  1\nnot a line\n");
    assert_eq!(table.len(), 8);
    assert_eq!(below(&table, 10), [20, 30, 31, 40, 50], "four generations");
    assert_eq!(below(&table, 99), Vec::<i64>::new());
    // A table caught mid-change can hold a loop, or a process as its own parent.
    let looped = [(1, 2), (2, 1), (3, 3), (4, 1)];
    assert_eq!(below(&looped, 1), [2, 4]);
    let wide: Vec<(i64, i64)> = (2..500).map(|p| (p, 1)).collect();
    assert_eq!(below(&wide, 1).len(), MAX_BELOW);
}

#[test]
fn windows_paths_compare_in_any_case_with_either_slash_and_without_their_prefix() {
    let p = |s: &str| PathBuf::from(s);
    assert!(same_path(&p(r"\\?\C:\Users\me\proj\t.jsonl"), &p(r"C:\users\me\proj\t.jsonl")));
    assert!(same_path(&p("C:/Users/me/proj/"), &p(r"c:\users\me\proj")));
    assert!(same_path(&p(r"\\?\UNC\server\share\a"), &p(r"\\server\share\A")));
    assert!(!same_path(&p("/home/me/Proj"), &p("/home/me/proj")), "elsewhere case counts");
    assert_eq!(path_key(&p(r"C:\")), r"c:\", "a drive's root keeps its separator");
    assert!(under(&p(r"\\?\C:\Users\Me\proj\t.jsonl"), &p(r"C:\users\me\proj")));
    assert!(under(&p(r"C:\proj\t.jsonl"), &p(r"C:\")));
    assert!(!under(&p(r"C:\Users\me\project\t.jsonl"), &p(r"C:\Users\me\proj")), "a sibling, not inside");
    assert!(under(&p("/home/me/proj/t.jsonl"), &p("/home/me/proj")));
    assert!(under(&p("/home/me/proj"), &p("/home/me/proj/")));
    assert!(!under(&p("/home/me/project/t.jsonl"), &p("/home/me/proj")));
    assert!(under(&p("/x"), &p("/")));
}
