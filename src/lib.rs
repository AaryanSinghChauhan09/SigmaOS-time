//! SigmaOS-time — time(1)-compatible command timing utility.
//!
//! Runs a command and reports wall-clock, user, and system CPU time
//! using `wait4(2)` rusage, like GNU time. Supports `-p` (POSIX
//! format), `-v` (verbose GNU format), and `-o FILE` output.

#![warn(missing_docs)]

use std::ffi::CString;
use std::io::{self, Write};
use std::process::Command;
use std::time::Instant;

/// Errors raised by this component.
#[derive(Debug, thiserror::Error)]
pub enum ComponentError {
    /// I/O failure.
    #[error("{0}")]
    Io(#[from] io::Error),
    /// Spawn failure.
    #[error("cannot execute: {0}")]
    Spawn(String),
    /// Bad usage.
    #[error("{0}")]
    Usage(String),
}

/// Result alias.
pub type ComponentResult<T> = Result<T, ComponentError>;

/// Timing result in seconds (f64).
#[derive(Debug, Clone, Copy)]
pub struct Timing {
    /// Wall-clock elapsed.
    pub real: f64,
    /// User CPU time.
    pub user: f64,
    /// System CPU time.
    pub sys: f64,
    /// Maximum resident set size (KB).
    pub max_rss_kb: u64,
    /// Voluntary context switches.
    pub vol_ctx: u64,
    /// Involuntary context switches.
    pub invol_ctx: u64,
    /// Child exit status.
    pub status: i32,
}

fn timeval_secs(tv: libc::timeval) -> f64 {
    tv.tv_sec as f64 + tv.tv_usec as f64 / 1_000_000.0
}

fn rusage_zeros() -> libc::rusage {
    unsafe { std::mem::zeroed() }
}

/// Run `argv` and measure it. Child inherits stdin/stdout/stderr.
pub fn run(argv: &[String]) -> ComponentResult<Timing> {
    if argv.is_empty() {
        return Err(ComponentError::Usage("no command given".into()));
    }
    let c_program =
        CString::new(argv[0].clone()).map_err(|_| ComponentError::Usage("bad argv0".into()))?;
    let c_args: Vec<CString> = argv
        .iter()
        .map(|a| CString::new(a.clone()).unwrap_or_default())
        .collect();
    let c_ptrs: Vec<*const libc::c_char> = c_args
        .iter()
        .map(|c| c.as_ptr())
        .chain(std::iter::once(std::ptr::null()))
        .collect();

    let start = Instant::now();
    let pid = unsafe { libc::fork() };
    if pid < 0 {
        return Err(ComponentError::Io(io::Error::last_os_error()));
    }
    if pid == 0 {
        // Child: exec the command, inheriting fds.
        unsafe {
            libc::execvp(c_program.as_ptr(), c_ptrs.as_ptr());
            libc::_exit(127);
        }
    }
    // Parent: wait4 collects rusage.
    let mut status: libc::c_int = 0;
    let mut ru = rusage_zeros();
    let wpid = unsafe { libc::wait4(pid, &mut status, 0, &mut ru) };
    if wpid < 0 {
        return Err(ComponentError::Io(io::Error::last_os_error()));
    }
    let real = start.elapsed().as_secs_f64();
    let exit_code = if libc::WIFEXITED(status) {
        libc::WEXITSTATUS(status)
    } else {
        128 + libc::WTERMSIG(status)
    };
    Ok(Timing {
        real,
        user: timeval_secs(ru.ru_utime),
        sys: timeval_secs(ru.ru_stime),
        max_rss_kb: ru.ru_maxrss.max(0) as u64,
        vol_ctx: ru.ru_nvcsw.max(0) as u64,
        invol_ctx: ru.ru_nivcsw.max(0) as u64,
        status: exit_code,
    })
}

/// POSIX `-p` format: `real X.XX\nuser X.XX\nsys X.XX`.
pub fn format_posix(t: &Timing) -> String {
    format!("real {:.2}\nuser {:.2}\nsys {:.2}\n", t.real, t.user, t.sys)
}

/// GNU `-v` verbose format.
pub fn format_verbose(t: &Timing) -> String {
    format!(
        "\tCommand being timed: \"{}\"\n\
         \tUser time (seconds): {:.2}\n\
         \tSystem time (seconds): {:.2}\n\
         \tPercent of CPU this job got: {:.0}%\n\
         \tElapsed (wall clock) time (h:mm:ss or m:ss): {}\n\
         \tAverage shared text size (kbytes): 0\n\
         \tAverage unshared data size (kbytes): 0\n\
         \tAverage stack size (kbytes): 0\n\
         \tAverage total size (kbytes): 0\n\
         \tMaximum resident set size (kbytes): {}\n\
         \tAverage resident set size (kbytes): 0\n\
         \tMajor (requiring I/O) page faults: {}\n\
         \tMinor (reclaiming a frame) page faults: {}\n\
         \tVoluntary context switches: {}\n\
         \tInvoluntary context switches: {}\n\
         \tSwaps: {}\n\
         \tFile system inputs: {}\n\
         \tFile system outputs: {}\n\
         \tSocket messages sent: {}\n\
         \tSocket messages received: {}\n\
         \tSignals delivered: {}\n\
         \tPage size (bytes): {}\n\
         \tExit status: {}\n",
        "command",
        t.user,
        t.sys,
        if t.real > 0.0 {
            100.0 * (t.user + t.sys) / t.real
        } else {
            0.0
        },
        fmt_hms(t.real),
        t.max_rss_kb,
        0,
        0,
        t.vol_ctx,
        t.invol_ctx,
        0,
        0,
        0,
        0,
        0,
        0,
        unsafe { libc::sysconf(libc::_SC_PAGESIZE) }.max(0) as u64,
        t.status
    )
}

fn fmt_hms(secs: f64) -> String {
    let s = secs as u64;
    let (h, m, sec) = (s / 3600, (s % 3600) / 60, s % 60);
    if h > 0 {
        format!("{}:{:02}:{:02}", h, m, sec)
    } else {
        format!("{}:{:02}.{:02}", m, sec, (secs.fract() * 100.0) as u64)
    }
}

/// Run `argv` with format options and write report to `out` (or stderr).
pub fn run_report(
    argv: &[String],
    posix: bool,
    verbose: bool,
    out_path: Option<&str>,
) -> ComponentResult<i32> {
    let t = run(argv)?;
    let report = if verbose {
        format_verbose(&t)
    } else if posix {
        format_posix(&t)
    } else {
        format!(
            "{}\treal\t{:.2}\n{}\tuser\t{:.2}\n{}\tsys\t{:.2}\n",
            argv.join(" "),
            t.real,
            argv.join(" "),
            t.user,
            argv.join(" "),
            t.sys
        )
    };
    match out_path {
        Some(p) => {
            fs_write_append(p, &report)?;
        }
        None => {
            let mut se = io::stderr();
            let _ = se.write_all(report.as_bytes());
        }
    }
    Ok(t.status)
}

fn fs_write_append(path: &str, data: &str) -> ComponentResult<()> {
    use std::fs::OpenOptions;
    let mut f = OpenOptions::new().create(true).append(true).open(path)?;
    f.write_all(data.as_bytes())?;
    Ok(())
}

/// Suppress unused-import warning for Command (kept for API symmetry).
#[allow(dead_code)]
fn _unused() {
    let _ = Command::new("true");
}
