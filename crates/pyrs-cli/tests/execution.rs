// SPDX-License-Identifier: GPL-3.0-or-later
use std::process::Command;
fn check(args: &[&str], status: i32, stdout: &str, err: &str) {
    let result = Command::new(env!("CARGO_BIN_EXE_pyrs"))
        .args(args)
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(status));
    assert_eq!(result.stdout, stdout.as_bytes());
    let diagnostic = String::from_utf8_lossy(&result.stderr);
    let message = if diagnostic.starts_with("Traceback (most recent call last):") {
        diagnostic.lines().last().unwrap_or("")
    } else {
        &diagnostic
    };
    assert!(message.starts_with(err), "{diagnostic}");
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
fn finally_warns_only_for_transfers_out_of_the_suite() {
    let source =
        "def f():\n try: return 1\n finally:\n  for i in range(2): break\n  return 3\nprint(f())";
    let result = Command::new(env!("CARGO_BIN_EXE_pyrs"))
        .args(["-c", source])
        .output()
        .unwrap();
    assert!(result.status.success());
    assert_eq!(result.stdout, b"3\n");
    assert_eq!(
        result.stderr,
        b"<string>:5: SyntaxWarning: 'return' in a 'finally' block\n"
    );
}

#[test]
fn traceback_uses_original_locations_after_unwinding() {
    let source = "def fail(x):\n    try:\n        return ('я', 1 // x)\n    except ArithmeticError as e:\n        raise\n    finally:\n        print('cleanup')\nprint(fail(0))";
    for engine in ["--engine=vm", "--engine=adaptive"] {
        let result = Command::new(env!("CARGO_BIN_EXE_pyrs"))
            .args([engine, "-c", source])
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(1));
        assert_eq!(result.stdout, b"cleanup\n");
        let error = String::from_utf8(result.stderr).unwrap();
        assert_eq!(
            error,
            concat!(
                "Traceback (most recent call last):\n",
                "  File \"<string>\", line 8, in <module>\n",
                "    print(fail(0))\n",
                "          ^^^^^^^\n",
                "  File \"<string>\", line 3, in fail\n",
                "    return ('я', 1 // x)\n",
                "                 ^^^^^^\n",
                "ZeroDivisionError: division by zero\n",
            )
        );
    }
}

#[test]
fn traceback_distinguishes_implicit_explicit_and_suppressed_context() {
    for (suffix, marker) in [
        ("", Some("During handling of the above exception")),
        (" from e", Some("The above exception was the direct cause")),
        (" from None", None),
    ] {
        let source =
            format!("try: 1/0\nexcept ZeroDivisionError as e: raise ValueError('bad'){suffix}");
        let result = Command::new(env!("CARGO_BIN_EXE_pyrs"))
            .args(["-c", &source])
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(1));
        let diagnostic = String::from_utf8(result.stderr).unwrap();
        assert!(diagnostic.ends_with("ValueError: bad\n"));
        assert_eq!(
            diagnostic.contains("ZeroDivisionError: division by zero"),
            marker.is_some()
        );
        if let Some(marker) = marker {
            assert!(diagnostic.contains(marker));
        }
    }
}

#[test]
fn stdin_traceback_preserves_line_numbers_and_nested_expression() {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = Command::new(env!("CARGO_BIN_EXE_pyrs"))
        .arg("-")
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"\nprint(\n    1 / 0\n)\n")
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    let diagnostic = String::from_utf8(output.stderr).unwrap();
    assert!(diagnostic.contains("File \"<stdin>\", line 3, in <module>\n    1 / 0\n    ^^^^^"));
}
#[test]
fn no_fallback() {
    check(&["-c", "import sys"], 1, "", "NotImplementedError:")
}
#[test]
fn integer_paths() {
    check(
        &[
            "-c",
            "def f(n):\n n+=1\n return n,n//-3,n%-3,n&1,n>>1\nprint(f(9223372036854775807))",
        ],
        0,
        "(9223372036854775808, -3074457345618258603, -1, 0, 4611686018427387904)\n",
        "",
    );
}
#[test]
fn conditional_and_locals() {
    check(
        &[
            "-c",
            "def f(x):\n y=x if x else 1\n if y%2==0: y+=1\n return y\nprint(f(0),f(2),f(3))",
        ],
        0,
        "1 3 3\n",
        "",
    );
    check(
        &["-c", "x=5\ndef f():\n print(x)\n x=2\nf()"],
        1,
        "",
        "UnboundLocalError:",
    );
}

#[test]
fn hot_loop_guards_and_order() {
    check(
        &[
            "-c",
            r#"
def run(x):
    n = 40
    while n:
        x = x + (n - 1)
        n = n - 1
    return x
print(run(0), run(9223372036854775500))
"#,
        ],
        0,
        "780 9223372036854776280\n",
        "",
    );
}

#[test]
fn frames_do_not_leak_iterators_or_locals() {
    check(
        &[
            "-c",
            r#"
def take(n):
    for i in range(n):
        temp = i
        return temp
    return temp
print(take(2))
take(0)
"#,
        ],
        1,
        "0\n",
        "UnboundLocalError:",
    );
}

#[test]
fn hot_loop_error_returns_to_original_instruction() {
    check(
        &[
            "-c",
            r#"
def run(n):
    while n:
        n = n - 1
        x = 25 // n
run(50)
"#,
        ],
        1,
        "",
        "ZeroDivisionError:",
    );
}

#[test]
fn engine_stats_show_specialization_and_fallback() {
    let source = "def f(n):\n x=9223372036854775780\n while n:\n  x+=1\n  n=n-1\n return x\nprint(f(50),f(1))";
    for (flag, adaptive) in [("--engine=vm", false), ("--engine=adaptive", true)] {
        let run = Command::new(env!("CARGO_BIN_EXE_pyrs"))
            .args([flag, "--stats", "-c", source])
            .output()
            .unwrap();
        assert!(run.status.success());
        assert_eq!(run.stdout, b"9223372036854775830 9223372036854775781\n");
        let stats = String::from_utf8(run.stderr).unwrap();
        let count = |key: &str| {
            stats
                .split_whitespace()
                .find_map(|p| p.strip_prefix(key))
                .unwrap()
                .parse::<u64>()
                .unwrap()
        };
        assert_eq!(count("blocks=") > 0, adaptive);
        assert_eq!(count("guard_failures=") > 0, adaptive);
        assert_eq!(count("frames_reused="), 1);
    }
    check(
        &["--engine=unknown", "-c", "print(1)"],
        2,
        "",
        "pyrs: unsupported engine",
    );
}

fn info(args: &[&str]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_pyrs"))
        .args(args)
        .output()
        .unwrap();
    assert!(output.status.success(), "{:?}", output.stderr);
    assert!(output.stderr.is_empty());
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn help_and_versions() {
    let help = info(&["-h"]);
    assert_eq!(help, info(&["--help"]));
    for option in [
        "--version",
        "--engine=vm",
        "--stats",
        "--check",
        "--emit-ast",
        "--emit-bytecode",
    ] {
        assert!(help.contains(option));
    }
    let short = info(&["-V"]);
    assert_eq!(short, info(&["--version"]));
    assert!(short.starts_with(concat!("py.rs ", env!("CARGO_PKG_VERSION"), "\n")));
    let target = env!("CARGO_PKG_VERSION").split('-').next().unwrap();
    assert!(short.contains(&format!("CPython compatibility target: {target}")));
    assert!(short.contains("Execution engine: Adaptive"));
    let long = info(&["-VV"]);
    assert_eq!(long, info(&["--version", "--verbose"]));
    assert_eq!(long, info(&["--verbose", "-V"]));
    assert!(long.starts_with(&short));
    assert!(long.contains(env!("PYRS_TARGET")));
    assert!(long.contains(env!("PYRS_COMPILER")));
    assert!(info(&["--engine=vm", "-V"]).contains("Execution engine: Vm"));
}

#[test]
fn inspection_never_runs_code() {
    let src = "def f(x): return x+1\nprint(f(41))\n1/0";
    check(&["--check", "-c", src], 0, "", "");
    check(&["--check", "-c", "if"], 1, "", "SyntaxError:");
    check(
        &["--check", "-c", "import sys"],
        1,
        "",
        "NotImplementedError:",
    );
    let ast = info(&["--emit-ast", "-c", src]);
    assert!(ast.contains("Def(") && ast.contains("Binary("));
    let code = info(&["--emit-bytecode", "-c", src]);
    assert!(code.contains("0000  Function(args=1, locals=1)"));
    assert!(code.contains("    0000  Local(0)"));
    assert!(code.contains("Binary(Add)"));
    assert!(!code.lines().any(|line| line == "42"));
}

#[test]
fn cli_errors_and_option_boundaries() {
    for args in [
        &["--unknown"][..],
        &["-c"],
        &["--verbose"],
        &["--stats", "--check"],
        &["--emit-ast", "--emit-bytecode"],
    ] {
        check(args, 2, "", "pyrs:");
    }
    check(&["--", "--missing.py"], 2, "", "pyrs: cannot read");
    check(
        &["-c", "print('--version')", "--stats"],
        0,
        "--version\n",
        "",
    );
    check(&["-c", "-1"], 0, "", "");
}

#[test]
fn stdin_inspection() {
    use std::{io::Write, process::Stdio};
    let mut child = Command::new(env!("CARGO_BIN_EXE_pyrs"))
        .args(["--emit-bytecode", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"print(6 * 7)")
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    assert!(
        String::from_utf8(output.stdout)
            .unwrap()
            .contains("Binary(Mul)")
    );
}
