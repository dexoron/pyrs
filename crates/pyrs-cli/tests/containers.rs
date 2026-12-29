// SPDX-License-Identifier: GPL-3.0-or-later
use std::process::Command;

#[test]
fn shared_dictionary_and_scalar_keys() {
    let result = Command::new(env!("CARGO_BIN_EXE_pyrs"))
        .args([
            "-c",
            r#"
def increment(d, k: int) -> int:
    d[k] = d.get(k, 0) + 1
    return d[k]
a = {}
b = a
print(increment(a, 1), increment(b, True), a[1], len(b))
b["🐍"] = "value"
print(a["🐍"], b.get(3), a.get(3, 42))
"#,
        ])
        .output()
        .unwrap();
    assert!(result.status.success());
    assert_eq!(result.stdout, b"1 2 2 1\nvalue None 42\n");
}

#[test]
fn unicode_and_tuple_indexing() {
    let result = Command::new(env!("CARGO_BIN_EXE_pyrs"))
        .args([
            "-c",
            r#"
s = "яблоко".replace("локо", "🐍")
for c in s: print(ord(c))
print(((1, 2), 3)[0][-1])
"#,
        ])
        .output()
        .unwrap();
    assert!(result.status.success());
    assert_eq!(result.stdout, b"1103\n1073\n128013\n2\n");
}
