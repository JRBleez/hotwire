//! Hotwire: a small crash dump beside `crashes.log`.
//!
//! When the process is about to end on an unhandled exception, writes a minidump (every thread's
//! stack and registers, the loaded modules; a few MB, no heap) to `dumps\hotwire-<time>-<pid>.dmp`
//! next to the crash log, and keeps the newest five. The launcher puts the newest one in its crash
//! report. `HOTWIRE_NO_DUMP=1` turns it off. A stack overflow gets none: there is no stack left to
//! write it from.

use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::null;
use std::sync::atomic::{AtomicBool, Ordering};

use windows_sys::Win32::Foundation::{
    CloseHandle, EXCEPTION_STACK_OVERFLOW, GENERIC_WRITE, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Storage::FileSystem::{CREATE_ALWAYS, CreateFileW, FILE_ATTRIBUTE_NORMAL};
use windows_sys::Win32::System::Diagnostics::Debug::{
    EXCEPTION_POINTERS, MINIDUMP_EXCEPTION_INFORMATION, MiniDumpNormal, MiniDumpWithThreadInfo,
    MiniDumpWithUnloadedModules, MiniDumpWriteDump,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, GetCurrentThreadId,
};

/// Dumps kept, the new one included.
const KEEP: usize = 5;
static WRITTEN: AtomicBool = AtomicBool::new(false);

/// Writes the dump for the exception in `info`; returns its path.
///
/// # Safety
/// `info` comes from the system, for an exception being dispatched.
pub unsafe fn write(crash_log: Option<&Path>, info: *const EXCEPTION_POINTERS) -> Option<PathBuf> {
    if std::env::var_os("HOTWIRE_NO_DUMP").is_some_and(|v| v != "0") || info.is_null() {
        return None;
    }
    // SAFETY: the caller's.
    let record = unsafe { (*info).ExceptionRecord };
    // SAFETY: as above; a null record is checked first.
    if record.is_null() || unsafe { (*record).ExceptionCode } == EXCEPTION_STACK_OVERFLOW {
        return None;
    }
    if WRITTEN.swap(true, Ordering::SeqCst) {
        return None;
    }
    let dir = crash_log?.parent()?.join("dumps");
    std::fs::create_dir_all(&dir).ok()?;
    prune(&dir, KEEP - 1);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    // SAFETY: plain calls without arguments.
    let (process, pid, thread) = unsafe { (GetCurrentProcess(), GetCurrentProcessId(), GetCurrentThreadId()) };
    let path = dir.join(format!("hotwire-{now}-{pid}.dmp"));
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: a valid, nul-terminated path; no security attributes or template.
    let file = unsafe {
        CreateFileW(wide.as_ptr(), GENERIC_WRITE, 0, null(), CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, std::ptr::null_mut())
    };
    if file == INVALID_HANDLE_VALUE {
        return None;
    }
    let exception = MINIDUMP_EXCEPTION_INFORMATION {
        ThreadId: thread,
        ExceptionPointers: info as *mut EXCEPTION_POINTERS,
        ClientPointers: 0,
    };
    // SAFETY: handles of this process and an open file; the exception is this thread's.
    let ok = unsafe {
        MiniDumpWriteDump(
            process,
            pid,
            file,
            MiniDumpNormal | MiniDumpWithThreadInfo | MiniDumpWithUnloadedModules,
            &exception,
            null(),
            null(),
        )
    };
    // SAFETY: opened above.
    unsafe { CloseHandle(file) };
    if ok == 0 {
        let _ = std::fs::remove_file(&path);
        return None;
    }
    Some(path)
}

/// Deletes the oldest `hotwire-*.dmp` files so that at most `keep` stay.
fn prune(dir: &Path, keep: usize) {
    let mut dumps: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            let name = e.file_name().to_string_lossy().to_ascii_lowercase();
            name.starts_with("hotwire-") && name.ends_with(".dmp")
        })
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    dumps.sort();
    let extra = dumps.len().saturating_sub(keep);
    for (_, old) in dumps.into_iter().take(extra) {
        let _ = std::fs::remove_file(old);
    }
}
