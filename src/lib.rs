// SPDX-License-Identifier: GPL-3.0-or-later
//! SigmaOS-pivot_root engine — faithful port of util-linux 2.41.3
//! `sys-utils/pivot_root.c` (74 lines).
//!
//! `unsafe` is used for the libc calls — no safe-std equivalent exists.

#![warn(missing_docs)]

use std::ffi::{CStr, CString};
use std::sync::OnceLock;

static PROG: OnceLock<String> = OnceLock::new();

/// Set the program name used in diagnostics.
pub fn set_prog(name: &str) {
    let _ = PROG.set(name.to_string());
}

fn prog() -> &'static str {
    PROG.get().map(String::as_str).unwrap_or("pivot_root")
}

/// Write bytes to the real glibc `stdout` FILE.
pub fn stdout_write_bytes(b: &[u8]) {
    if b.is_empty() {
        return;
    }
    // SAFETY: stdout is a valid FILE*; fwrite on a plain buffer.
    unsafe {
        libc::fwrite(b.as_ptr() as *const libc::c_void, 1, b.len(), stdout);
    }
}

/// Write a string to stdout.
pub fn stdout_write(s: &str) {
    stdout_write_bytes(s.as_bytes());
}

extern "C" {
    /// The real glibc `stdout` global.
    static stdout: *mut libc::FILE;
}

/// Write bytes to stderr without panicking.
pub fn stderr_write_bytes(s: &[u8]) {
    use std::io::Write;
    let mut e = std::io::stderr().lock();
    let _ = e.write_all(s);
    let _ = e.flush();
}

/// Write a line to stderr without panicking.
pub fn stderr_write(s: &str) {
    stderr_write_bytes(s.as_bytes());
}

/// `warnx`: `<prog>: <msg>`.
pub fn warnx(msg: &str) {
    stderr_write(&format!("{}: {}\n", prog(), msg));
}

/// `err`: `<prog>: <msg>: <strerror(errno)>` then exit `code`.
pub fn err_errno(code: i32, msg: &str, errno: i32) -> ! {
    stderr_write(&format!("{}: {}: {}\n", prog(), msg, errno_str(errno)));
    std::process::exit(code);
}

/// Bare `Try 'prog --help' ...` line then exit `code` (gnulib
/// `errtryhelp` with no message — used after a separate warnx).
pub fn tryhelp_exit(code: i32) -> ! {
    stderr_write(&format!("Try '{} --help' for more information.\n", prog()));
    std::process::exit(code);
}

/// `errtryhelp`: diagnostic + Try-line then exit `code`.
pub fn errtryhelp(code: i32, msg: &str) -> ! {
    stderr_write(&format!("{}: {}\n", prog(), msg));
    stderr_write(&format!("Try '{} --help' for more information.\n", prog()));
    std::process::exit(code);
}

/// `strerror(3)` text.
pub fn errno_str(e: i32) -> String {
    // SAFETY: strerror returns a pointer to a static/thread-local
    // buffer; contents are copied out immediately.
    unsafe {
        let p = libc::strerror(e);
        if p.is_null() {
            String::new()
        } else {
            CStr::from_ptr(p).to_string_lossy().into_owned()
        }
    }
}

fn errno_now() -> i32 {
    // SAFETY: thread-local errno.
    unsafe { *libc::__errno_location() }
}

/// Flush stdout; `Err(errno)` on pending write error (`close_stdout`).
pub fn flush_stdout() -> Result<(), i32> {
    // SAFETY: stdout is a valid FILE* for the process lifetime.
    unsafe {
        if libc::ferror(stdout) != 0 {
            return Err(errno_now());
        }
        libc::fflush(stdout);
        if libc::ferror(stdout) != 0 {
            return Err(errno_now());
        }
    }
    Ok(())
}

/// `close_stdout_atexit` behaviour.
pub fn close_stdout_or_exit(code: i32) -> ! {
    if let Err(e) = flush_stdout() {
        if e == 0 {
            stderr_write(&format!("{}: write error\n", prog()));
        } else {
            err_errno(1, "write error", e);
        }
    }
    std::process::exit(code);
}

/// Apply the locale from the environment.
pub fn init() {
    // SAFETY: setlocale is a plain libc call.
    unsafe {
        libc::setlocale(libc::LC_ALL, c"".as_ptr());
    }
}

/// `pivot_root(new_root, put_old)` via the libc wrapper.
/// Returns Ok(()) or Err(errno).
pub fn pivot_root(new_root: &str, put_old: &str) -> Result<(), i32> {
    let n = CString::new(new_root).unwrap_or_default();
    let p = CString::new(put_old).unwrap_or_default();
    // pivot_root(2) via syscall — the libc crate doesn't wrap it.
    // SAFETY: valid C strings, two-pointer syscall.
    let rc = unsafe { libc::syscall(libc::SYS_pivot_root, n.as_ptr(), p.as_ptr()) };
    if rc == 0 {
        Ok(())
    } else {
        Err(errno_now())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn errno_str_known() {
        assert_eq!(super::errno_str(0), "Success");
        assert!(super::errno_str(libc::ENOENT).contains("No such file"));
    }
}
