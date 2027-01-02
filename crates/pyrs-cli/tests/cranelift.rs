// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(feature = "cranelift")]
use pyrs_vm::{Engine, Program, Stats};

fn run(src: &str, expected: &str) -> Stats {
    let code = pyrs_compiler::compile(&pyrs_parser::parse(src).unwrap()).unwrap();
    let mut program = Program::new(&code, Engine::Cranelift);
    let mut out = vec![];
    let stats = program.run(&mut out).unwrap();
    assert_eq!(out, expected.as_bytes());
    stats
}

#[test]
fn branch_join_and_cache_reuse() {
    let src = "def f(n):\n s=0\n while n:\n  s+=(n if n & 1 else n >> 1)\n  n=n-1\n return s\nprint(f(100))";
    let code = pyrs_compiler::compile(&pyrs_parser::parse(src).unwrap()).unwrap();
    let mut program = Program::new(&code, Engine::Cranelift);
    for expected in [1, 0] {
        let mut out = vec![];
        let stats = program.run(&mut out).unwrap();
        assert_eq!(out, b"3775\n");
        assert_eq!(stats.jit_compiled, expected);
        assert_eq!(stats.jit_entries, 1);
    }
}

#[test]
fn overflow_replays_without_double_writes() {
    let stats = run(
        "def f(n):\n x=9223372036854775780\n while n:\n  n=n-1\n  x+=1\n return x\nprint(f(50))",
        "9223372036854775830\n",
    );
    assert_eq!(stats.jit_compiled, 1);
    assert!(stats.jit_bailouts > 0);
}

#[test]
fn negative_division_and_shift_return_to_vm() {
    let stats = run(
        "def f(n):\n x=0\n while n:\n  x=(n-10)//3\n  n=n-1\n return x\nprint(f(60))",
        "-3\n",
    );
    assert!(stats.jit_bailouts > 0);
    let stats = run(
        "def f(n):\n x=0\n while n:\n  x=1 >> n\n  n=n-1\n return x\nprint(f(100))",
        "0\n",
    );
    assert!(stats.jit_bailouts > 0 && stats.jit_entries > 0);
}

#[test]
fn unsupported_effects_are_never_replayed() {
    let stats = run(
        "def f(n):\n while n:\n  n=n-1\n  if n==1: print(n)\nf(40)",
        "1\n",
    );
    assert_eq!(stats.jit_rejected, 1);
    assert_eq!(stats.jit_entries, 0);
}

#[test]
fn mixed_types_do_not_reuse_stale_native_values() {
    let stats = run(
        "def f(n,x):\n while n:\n  x=x+x\n  n=n-1\n return x\nprint(f(32,1), f(3,'a'))",
        "4294967296 aaaaaaaa\n",
    );
    assert_eq!(stats.jit_entries, 1);
    assert!(stats.jit_bailouts > 0);
}

#[test]
fn separate_functions_with_the_same_backedge_do_not_share_code() {
    let stats = run(
        "def a(n):\n s=0\n while n:\n  s+=n\n  n=n-1\n return s\ndef b(n):\n s=0\n while n:\n  s=s-n\n  n=n-1\n return s\nprint(a(40),b(40),a(40))",
        "820 -820 820\n",
    );
    assert_eq!(stats.jit_compiled, 2);
    assert_eq!(stats.jit_entries, 3);
}

#[test]
fn uninitialized_slots_are_not_filled_by_the_jit() {
    let stats = run(
        "def f(n):\n while n:\n  if n==1: x=9\n  n=n-1\n return x\nprint(f(20))",
        "9\n",
    );
    assert_eq!(stats.jit_compiled, 1);
    assert!(stats.jit_bailouts > 0);
}

#[test]
fn division_error_is_raised_by_the_interpreter() {
    let code = pyrs_compiler::compile(
        &pyrs_parser::parse("def f(n):\n x=0\n while n:\n  n=n-1\n  x=100//n\nprint(f(40))")
            .unwrap(),
    )
    .unwrap();
    let mut out = vec![];
    let error = Program::new(&code, Engine::Cranelift)
        .run(&mut out)
        .unwrap_err();
    assert!(error.starts_with("ZeroDivisionError:"));
    assert!(out.is_empty());
}

#[test]
fn native_bailout_preserves_handlers_and_runs_cleanup_once() {
    let stats = run(
        "def f(n):\n try:\n  while n:\n   n-=1\n   x=100//n\n except ArithmeticError as e: print(e); return n\n finally: print('cleanup')\nprint(f(60))",
        "division by zero\ncleanup\n0\n",
    );
    assert!(stats.jit_bailouts > 0);
}

#[test]
fn range_counter_is_independent_of_target_and_uses_vm_for_other_steps() {
    let stats = run(
        "def f(n,step):\n s=0\n for i in range(0,n,step):\n  s+=i*i\n  i=0\n else: s+=1\n return s,i\nprint(f(200,1),f(10,2))",
        "(2646701, 0) (121, 0)\n",
    );
    assert_eq!(stats.jit_entries, 1);
}

#[test]
fn range_overflow_replays_the_unconsumed_iterator() {
    let stats = run(
        "def f(n):\n s=9223372036854775700\n for i in range(n):\n  s+=1\n return s,i\nprint(f(200))",
        "(9223372036854775900, 199)\n",
    );
    assert!(stats.jit_bailouts > 0);
}
