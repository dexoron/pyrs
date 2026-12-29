// SPDX-License-Identifier: GPL-3.0-or-later
use std::process::Command;
fn check(args: &[&str], status: i32, stdout: &str, err: &str) {
    let result = Command::new(env!("CARGO_BIN_EXE_pyrs"))
        .args(args)
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(status));
    assert_eq!(result.stdout, stdout.as_bytes());
    assert!(String::from_utf8_lossy(&result.stderr).starts_with(err));
    if err.is_empty() {
        assert!(result.stderr.is_empty())
    }
}
#[test]
fn recursion() {
    check(
        &["../../examples/fib.py"],
        0,
        "0 0\n1 1\n2 1\n3 2\n4 3\n5 5\n6 8\n7 13\n8 21\n9 34\n",
        "",
    )
}
#[test]
fn values() {
    check(
        &["-c", "print(2**100,len('🐍я'),'abc'*2)"],
        0,
        "1267650600228229401496703205376 2 abcabc\n",
        "",
    )
}
#[test]
fn syntax_before_execution() {
    check(&["-c", "print(1); x ="], 1, "", "SyntaxError:")
}
#[test]
fn runtime_error() {
    check(&["-c", "print(1); 1/0"], 1, "1\n", "ZeroDivisionError:")
}
#[test]
fn no_fallback() {
    check(&["-c", "import sys"], 1, "", "NotImplementedError:")
}
