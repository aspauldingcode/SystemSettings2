//! One System Settings 2 proto process. Two windows fight over enroll
//! status, helpers, and focus — refuse the second launch.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::os::unix::io::AsRawFd;
use std::path::Path;

const LOCK_PATH: &str = "/tmp/ss2-proto.lock";
const LOCK_EX: i32 = 2;
const LOCK_NB: i32 = 4;

extern "C" {
    fn flock(fd: i32, op: i32) -> i32;
    fn proc_listpids(kind: u32, typeinfo: u32, buffer: *mut u8, buffersize: i32) -> i32;
    fn proc_pidpath(pid: i32, buffer: *mut u8, buffersize: u32) -> i32;
}

const PROC_ALL_PIDS: u32 = 1;

pub struct ProtoLock {
    _file: File,
}

pub fn acquire() -> Option<ProtoLock> {
    let mut file = OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .open(LOCK_PATH)
        .ok()?;
    if unsafe { flock(file.as_raw_fd(), LOCK_EX | LOCK_NB) } != 0 {
        return None;
    }
    if other_proto_pid().is_some() {
        return None;
    }
    let _ = file.set_len(0);
    let _ = writeln!(file, "{}", std::process::id());
    Some(ProtoLock { _file: file })
}

fn other_proto_pid() -> Option<u32> {
    let self_pid = std::process::id();
    let needed = unsafe { proc_listpids(PROC_ALL_PIDS, 0, std::ptr::null_mut(), 0) };
    if needed <= 0 {
        return None;
    }
    let mut pids = vec![0u32; (needed as usize) / std::mem::size_of::<u32>() + 8];
    let got = unsafe {
        proc_listpids(
            PROC_ALL_PIDS,
            0,
            pids.as_mut_ptr() as *mut u8,
            (pids.len() * std::mem::size_of::<u32>()) as i32,
        )
    };
    if got <= 0 {
        return None;
    }
    let count = (got as usize) / std::mem::size_of::<u32>();
    let mut path = [0u8; 4096];
    for pid in pids.into_iter().take(count) {
        if pid == 0 || pid == self_pid {
            continue;
        }
        let n = unsafe { proc_pidpath(pid as i32, path.as_mut_ptr(), path.len() as u32) };
        if n <= 0 {
            continue;
        }
        let text = String::from_utf8_lossy(&path[..n as usize]);
        if path_is_proto(&text) {
            return Some(pid);
        }
    }
    None
}

fn path_is_proto(path: &str) -> bool {
    let name = Path::new(path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    matches!(
        name,
        "system-settings" | "system-settings-wrapped" | ".system-settings-wrapped" | "SystemSettings2"
    )
}

#[cfg(test)]
mod tests {
    use super::path_is_proto;

    #[test]
    fn matches_proto_binaries_only() {
        assert!(path_is_proto("/tmp/target/debug/system-settings"));
        assert!(path_is_proto("/nix/store/x/.system-settings-wrapped"));
        assert!(path_is_proto(
            "/tmp/SystemSettings2.app/Contents/MacOS/SystemSettings2"
        ));
        assert!(!path_is_proto("/tmp/ss2"));
        assert!(!path_is_proto(
            "/tmp/target/debug/ss2-tidmgmt.app/Contents/MacOS/ss2-tidmgmt"
        ));
        assert!(!path_is_proto("/tmp/system-settings-core"));
    }
}
