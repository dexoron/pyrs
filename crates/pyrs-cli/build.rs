// SPDX-License-Identifier: GPL-3.0-or-later
use std::{env, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=RUSTC");
    let compiler = Command::new(env::var_os("RUSTC").expect("Cargo provides RUSTC"))
        .arg("--version")
        .output()
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .unwrap_or_else(|| "unknown".into());
    println!("cargo:rustc-env=PYRS_COMPILER={}", compiler.trim());
    for name in ["TARGET", "OPT_LEVEL"] {
        println!(
            "cargo:rustc-env=PYRS_{name}={}",
            env::var(name).expect("Cargo build variable")
        );
    }
}
