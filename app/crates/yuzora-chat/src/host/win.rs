//! Windows: every process and its parent from one Toolhelp snapshot, when one started from
//! GetProcessTimes, and which processes hold a file from the Restart Manager (Windows lists no
//! process's open files, but answers which processes use a given one). Nothing is started: no
//! console window, no program on PATH.

use std::os::windows::ffi::OsStrExt as _;
use std::path::Path;
use std::time::SystemTime;
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_MORE_DATA, ERROR_SUCCESS, FILETIME, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::RestartManager::{
    CCH_RM_SESSION_KEY, RM_PROCESS_INFO, RmEndSession, RmGetList, RmRegisterResources, RmStartSession,
};
use windows_sys::Win32::System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

/// Every process as (pid, parent).
pub fn table() -> Vec<(i64, i64)> {
    let mut out = Vec::new();
    // SAFETY: a snapshot handle opened and closed here; the entry is sized as the API asks.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return out;
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snap, &mut e) != 0;
        while more {
            out.push((i64::from(e.th32ProcessID), i64::from(e.th32ParentProcessID)));
            more = Process32NextW(snap, &mut e) != 0;
        }
        CloseHandle(snap);
    }
    out
}

/// When a process started; None when it can't be opened (gone, or another user's).
pub fn started(pid: i64) -> Option<SystemTime> {
    let pid = u32::try_from(pid).ok()?;
    // SAFETY: a process handle opened and closed here; the times are written into locals.
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let mut t: [FILETIME; 4] = std::mem::zeroed();
        let [created, exited, kernel, user] = &mut t;
        let ok = GetProcessTimes(h, created, exited, kernel, user) != 0;
        CloseHandle(h);
        if !ok {
            return None;
        }
        super::filetime(u64::from(t[0].dwHighDateTime) << 32 | u64::from(t[0].dwLowDateTime))
    }
}

/// The processes that have file open, by the Restart Manager: one session for the one file,
/// so what it answers is about that file.
pub fn users(file: &Path) -> Vec<i64> {
    let name: Vec<u16> = file.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut out = Vec::new();
    // SAFETY: a session started and ended here; the name and the list outlive the calls that read
    // and fill them, and the list is as long as the count given.
    unsafe {
        let mut session = 0u32;
        let mut key = [0u16; CCH_RM_SESSION_KEY as usize + 1];
        if RmStartSession(&mut session, 0, key.as_mut_ptr()) != ERROR_SUCCESS {
            return out;
        }
        let files = [name.as_ptr()];
        if RmRegisterResources(session, 1, files.as_ptr(), 0, std::ptr::null(), 0, std::ptr::null()) == ERROR_SUCCESS {
            let mut list: Vec<RM_PROCESS_INFO> = Vec::new();
            // A process can take the file between the call that counts and the one that lists.
            for _ in 0..3 {
                let (mut needed, mut count, mut reasons) = (0u32, list.len() as u32, 0u32);
                let at = if list.is_empty() { std::ptr::null_mut() } else { list.as_mut_ptr() };
                match RmGetList(session, &mut needed, &mut count, at, &mut reasons) {
                    ERROR_SUCCESS => {
                        let n = (count as usize).min(list.len());
                        out = list[..n].iter().map(|p| i64::from(p.Process.dwProcessId)).collect();
                        break;
                    }
                    ERROR_MORE_DATA => list.resize(needed as usize + 2, std::mem::zeroed()),
                    _ => break,
                }
            }
        }
        RmEndSession(session);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the chat asks of Windows about processes, asked of this one.
    #[test]
    fn this_process_its_child_when_they_started_and_a_file_it_holds() {
        let me = i64::from(std::process::id());
        let mut child = std::process::Command::new("ping").args(["-n", "30", "127.0.0.1"]).spawn().unwrap();
        let kid = i64::from(child.id());
        assert!(table().contains(&(kid, me)), "the child, under this process");
        let (mine, its) = (started(me).expect("this process's start"), started(kid).expect("the child's"));
        assert!(SystemTime::now().duration_since(mine).unwrap() < std::time::Duration::from_secs(24 * 3600));
        assert!(its >= mine, "the child started after this process");
        assert_eq!(started(4_000_000_000), None);
        let _ = child.kill();
        let _ = child.wait();

        let dir = std::env::temp_dir().join(format!("yzc-win-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("held.lock");
        std::fs::write(&file, "").unwrap();
        assert!(!users(&file).contains(&me), "not open yet");
        let held = std::fs::File::open(&file).unwrap();
        assert!(users(&file).contains(&me), "{:?}", users(&file));
        drop(held);
        assert_eq!(users(&dir.join("nowhere.lock")), Vec::<i64>::new());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
