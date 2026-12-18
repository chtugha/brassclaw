//! Native executable identity; PID existence alone never establishes ownership.
use std::io;
use std::path::PathBuf;

#[cfg(unix)]
pub(super) fn alive(pid: u32) -> io::Result<bool> {
    let pid: libc::pid_t = pid.try_into().map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "PostgreSQL PID exceeds native range",
        )
    })?;
    if pid <= 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Nonpositive PID",
        ));
    }
    // SAFETY: a checked positive PID and signal zero never signal a process group.
    if unsafe { libc::kill(pid, 0) } == 0 {
        Ok(true)
    } else {
        let error = io::Error::last_os_error();
        if error.raw_os_error() == Some(libc::ESRCH) {
            Ok(false)
        } else {
            Err(error) // EPERM is not proof of death or permission to replace.
        }
    }
}

#[cfg(target_os = "linux")]
pub(super) fn executable(pid: u32) -> io::Result<PathBuf> {
    std::fs::read_link(format!("/proc/{pid}/exe"))
}

#[cfg(target_os = "macos")]
pub(super) fn executable(pid: u32) -> io::Result<PathBuf> {
    use std::os::unix::ffi::OsStringExt;
    let pid = i32::try_from(pid)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "PID exceeds native range"))?;
    let mut buffer = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    // SAFETY: writable buffer has the documented native maximum size and lives
    // through the synchronous query. The PID has been checked and is positive.
    let length =
        unsafe { libc::proc_pidpath(pid, buffer.as_mut_ptr().cast(), buffer.len() as u32) };
    if length <= 0 {
        return Err(io::Error::last_os_error());
    }
    // proc_pidpath returns a NUL-terminated native path. Use bytes, not lossy UTF-8.
    let end = buffer
        .iter()
        .position(|byte| *byte == 0)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "Unterminated process path"))?;
    buffer.truncate(end);
    Ok(std::ffi::OsString::from_vec(buffer).into())
}

#[cfg(windows)]
mod windows {
    use super::*;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

    pub(super) struct Process(HANDLE);

    impl Process {
        pub(super) fn open(pid: u32) -> io::Result<Self> {
            // SAFETY: process query only; no inherited handle, mutation or signal.
            let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
            if handle.is_null() {
                Err(io::Error::last_os_error())
            } else {
                Ok(Self(handle))
            }
        }
    }
    impl Drop for Process {
        fn drop(&mut self) {
            // SAFETY: this struct exclusively owns the successful OpenProcess handle.
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
    pub(crate) fn alive(pid: u32) -> io::Result<bool> {
        use windows_sys::Win32::Foundation::{ERROR_INVALID_PARAMETER, STILL_ACTIVE};
        use windows_sys::Win32::System::Threading::GetExitCodeProcess;
        let process = match Process::open(pid) {
            Ok(process) => process,
            Err(error) if error.raw_os_error() == Some(ERROR_INVALID_PARAMETER as i32) => {
                return Ok(false);
            }
            Err(error) => return Err(error),
        };
        let mut code = 0;
        // SAFETY: live owned query handle and writable exit-code storage.
        if unsafe { GetExitCodeProcess(process.0, &mut code) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(code == STILL_ACTIVE as u32)
    }
    pub(crate) fn executable(pid: u32) -> io::Result<PathBuf> {
        use std::os::windows::ffi::OsStringExt;
        use windows_sys::Win32::Foundation::ERROR_INSUFFICIENT_BUFFER;
        use windows_sys::Win32::System::Threading::QueryFullProcessImageNameW;
        let process = Process::open(pid)?;
        let mut buffer = vec![0u16; 256];
        loop {
            let mut size = u32::try_from(buffer.len()).map_err(io::Error::other)?;
            // SAFETY: owned process handle; size describes the writable UTF-16 buffer.
            if unsafe { QueryFullProcessImageNameW(process.0, 0, buffer.as_mut_ptr(), &mut size) }
                != 0
            {
                buffer.truncate(size as usize);
                return Ok(std::ffi::OsString::from_wide(&buffer).into());
            }
            let error = io::Error::last_os_error();
            if error.raw_os_error() != Some(ERROR_INSUFFICIENT_BUFFER as i32) {
                return Err(error);
            }
            let next = buffer
                .len()
                .checked_mul(2)
                .ok_or_else(|| io::Error::other("Process path length overflow"))?;
            buffer.resize(next, 0);
        }
    }
}

#[cfg(windows)]
pub(super) use windows::{alive, executable};

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
pub(super) fn executable(_pid: u32) -> io::Result<PathBuf> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "No native process identity for this target",
    ))
}

#[cfg(not(any(unix, windows)))]
pub(super) fn alive(_pid: u32) -> io::Result<bool> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "No native process liveness for this target",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actual_current_process_identity_is_native_and_exact() {
        let pid = std::process::id();
        assert!(alive(pid).unwrap());
        assert_eq!(
            std::fs::canonicalize(executable(pid).unwrap()).unwrap(),
            std::fs::canonicalize(std::env::current_exe().unwrap()).unwrap()
        );
    }
    #[cfg(unix)]
    #[test]
    fn group_or_truncated_pids_are_never_probed() {
        assert!(alive(0).is_err());
        assert!(alive(u32::MAX).is_err());
    }
}
