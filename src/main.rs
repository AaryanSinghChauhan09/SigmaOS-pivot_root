// SPDX-License-Identifier: GPL-3.0-or-later
//! `pivot_root` — change the root filesystem.
//!
//! Faithful port of util-linux 2.41.3 `sys-utils/pivot_root.c`.

#![forbid(unsafe_code)]

use sigmaos_pivot_root as pr;
use std::env;
use std::os::unix::ffi::OsStrExt;
use std::process::exit;
use std::sync::OnceLock;

static ARGV0: OnceLock<String> = OnceLock::new();
static PROG: OnceLock<String> = OnceLock::new();

fn argv0_raw() -> &'static str {
    ARGV0.get().map(String::as_str).unwrap_or("pivot_root")
}
fn prog() -> &'static str {
    PROG.get().map(String::as_str).unwrap_or("pivot_root")
}

const USAGE: &str = "\nUsage:\n pivot_root [options] new_root put_old\n\nChange the root filesystem.\n\nOptions:\n -h, --help     display this help\n -V, --version  display version\n\nFor more details see pivot_root(8).\n";

const VERSION: &str = "pivot_root from util-linux 2.41.3\n";

fn usage() -> ! {
    pr::stdout_write(USAGE);
    pr::close_stdout_or_exit(0);
}

fn version() -> ! {
    pr::stdout_write(VERSION);
    pr::close_stdout_or_exit(0);
}

/// `errtryhelp`: diagnostic + Try-line then exit 1.
fn gopt_err(msg: &str) -> ! {
    pr::stderr_write(&format!("{}: {}\n", argv0_raw(), msg));
    pr::stderr_write(&format!("Try '{} --help' for more information.\n", prog()));
    exit(1);
}

/// Long option table in declaration order: (name, char).
const LONGOPTS: &[(&str, u8)] = &[("version", b'V'), ("help", b'h')];

struct Parsed {
    /// Elements in glibc's post-permutation option region (`--` only
    /// — every real option exits inside getopt).
    option_region: Vec<Vec<u8>>,
    /// Non-option operands in encounter order.
    operands: Vec<Vec<u8>>,
}

/// getopt_long("Vh") emulation — permuting; `--` ends options and is
/// remembered in the option region; `POSIXLY_CORRECT` stops at the
/// first non-option.
fn getopt(args: &[Vec<u8>]) -> Parsed {
    let mut p = Parsed {
        option_region: Vec::new(),
        operands: Vec::new(),
    };
    let posix = env::var_os("POSIXLY_CORRECT").is_some();
    let mut i = 0usize;
    let mut boundary = false;
    while i < args.len() {
        let a = &args[i];
        if boundary {
            p.operands.push(a.clone());
            i += 1;
            continue;
        }
        let b = a.as_slice();
        if b == b"--" {
            boundary = true;
            p.option_region.push(b.to_vec());
            i += 1;
            continue;
        }
        if b.len() <= 1 || b[0] != b'-' {
            if posix {
                p.operands.extend_from_slice(&args[i..]);
                break;
            }
            p.operands.push(a.clone());
            i += 1;
            continue;
        }
        if b[1] == b'-' {
            // long option
            let body = &b[2..];
            let eq = body.iter().position(|&c| c == b'=');
            let (name, attached) = match eq {
                Some(pp) => (&body[..pp], Some(&body[pp + 1..])),
                None => (body, None),
            };
            let mut cands: Vec<&'static str> = Vec::new();
            for (lname, _) in LONGOPTS {
                if lname.as_bytes().starts_with(name) {
                    cands.push(*lname);
                }
            }
            let elem_str = String::from_utf8_lossy(b);
            let chosen = if cands.len() == 1 {
                cands[0]
            } else if cands.iter().any(|l| l.as_bytes() == name) {
                *cands.iter().find(|l| l.as_bytes() == name).unwrap()
            } else if cands.is_empty() {
                gopt_err(&format!("unrecognized option '{elem_str}'"));
            } else {
                let list: String = cands.iter().map(|c| format!(" '--{c}'")).collect();
                gopt_err(&format!(
                    "option '{elem_str}' is ambiguous; possibilities:{list}"
                ));
            };
            let (_, ch) = *LONGOPTS.iter().find(|(l, _)| *l == chosen).unwrap();
            if attached.is_some() {
                gopt_err(&format!("option '--{chosen}' doesn't allow an argument"));
            }
            match ch {
                b'V' => version(),
                _ => usage(),
            }
        }
        // short cluster — each char resolved in order; every outcome
        // exits, so only the first char matters.
        let c = b[1];
        match c {
            b'h' => usage(),
            b'V' => version(),
            _ => {
                let mut bytes = format!("{}: invalid option -- '", argv0_raw()).into_bytes();
                bytes.push(c);
                bytes.extend_from_slice(b"'\n");
                use std::io::Write;
                let _ = std::io::stderr().write_all(&bytes);
                eprintln!("Try '{} --help' for more information.", prog());
                exit(1);
            }
        }
    }
    p
}

fn main() {
    let raw0 = env::args_os()
        .next()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "pivot_root".to_string());
    let _ = ARGV0.set(raw0);
    let base = std::path::Path::new(argv0_raw())
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "pivot_root".to_string());
    let _ = PROG.set(base);
    pr::set_prog(prog());
    pr::init();

    // C's `argc` — original count including argv[0]; getopt does not
    // modify it, so the check counts *all* raw arguments.
    let raw_args: Vec<Vec<u8>> = env::args_os().map(|a| a.as_bytes().to_vec()).collect();
    let argc = raw_args.len(); // includes argv[0]
    let args: Vec<Vec<u8>> = raw_args[1..].to_vec();

    let p = getopt(&args);

    // `if (argc != 3)` — original argc, not optind-adjusted.
    if argc != 3 {
        pr::warnx("bad usage");
        pr::tryhelp_exit(1);
    }

    // Post-permutation argv[1], argv[2]: option region first
    // (`--`), then operands — exactly two elements when argc == 3.
    let mut permuted: Vec<&[u8]> = Vec::new();
    for e in &p.option_region {
        permuted.push(e);
    }
    for e in &p.operands {
        permuted.push(e);
    }
    // permuted[0] -> argv[1], permuted[1] -> argv[2]
    let (a1, a2) = if permuted.len() >= 2 {
        (permuted[0], permuted[1])
    } else {
        // Shouldn't happen for argc == 3, but stay total.
        (b"".as_slice(), b"".as_slice())
    };
    let s1 = String::from_utf8_lossy(a1).into_owned();
    let s2 = String::from_utf8_lossy(a2).into_owned();

    if let Err(e) = pr::pivot_root(&s1, &s2) {
        pr::err_errno(
            1,
            &format!("failed to change root from `{}' to `{}'", s1, s2),
            e,
        );
    }
    pr::close_stdout_or_exit(0);
}
