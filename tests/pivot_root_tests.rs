// SPDX-License-Identifier: GPL-3.0-or-later
//! Integration tests for sigmaos-pivot-root.

use std::process::Command;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_sigmaos-pivot-root"))
}

#[test]
fn help_and_version() {
    let o = bin().arg("--help").output().unwrap();
    assert!(o.status.success());
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(out.contains("Usage:"));
    assert!(out.contains("Change the root filesystem."));

    let o = bin().arg("--version").output().unwrap();
    assert!(o.status.success());
    assert_eq!(
        String::from_utf8_lossy(&o.stdout),
        "pivot_root from util-linux 2.41.3\n"
    );
}

#[test]
fn bad_usage_counts() {
    for args in [
        vec![],
        vec!["a"],
        vec!["a", "b", "c"],
        vec!["--"],
        vec!["a", "b", "--"],
    ] {
        let o = bin().args(&args).output().unwrap();
        assert_eq!(o.status.code(), Some(1), "{:?}", args);
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(err.contains("bad usage"), "{:?} -> {}", args, err);
        assert!(err.contains("Try '"), "{:?}", args);
    }
}

#[test]
fn pivot_root_syscall_error() {
    // Unprivileged: EPERM for real dirs, ENOENT for bogus paths.
    for (a, b) in [("/", "/tmp"), ("a", "b")] {
        let o = bin().args([a, b]).output().unwrap();
        assert_eq!(o.status.code(), Some(1));
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(
            err.contains(&format!("failed to change root from `{}' to `{}'", a, b)),
            "{}",
            err
        );
    }
}

#[test]
fn double_dash_is_operand_region_first() {
    // `pivot_root -- a` reports from `--' to `a' — the -- permutes
    // into argv[1].
    let o = bin().args(["--", "a"]).output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("from `--' to `a'"), "{}", err);
}

#[test]
fn invalid_option() {
    let o = bin().arg("-x").output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("invalid option -- 'x'"));
}

#[test]
fn unrecognized_long() {
    let o = bin().arg("--bogus").output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("unrecognized option '--bogus'"));
}

#[test]
fn options_exit_before_operand_check() {
    // -h/-V win over bad usage even with extra operands.
    let o = bin().args(["-h", "a", "b"]).output().unwrap();
    assert!(o.status.success());
    let o = bin().args(["--version", "x"]).output().unwrap();
    assert!(o.status.success());
}
