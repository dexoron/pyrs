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
