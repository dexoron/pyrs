// SPDX-License-Identifier: GPL-3.0-or-later
use std::{
    env, fs,
    io::{self, Read},
    process::ExitCode,
};
fn main() -> ExitCode {
    let mut args = env::args().skip(1).peekable();
    let mut engine = pyrs_vm::Engine::default();
    let mut show_stats = false;
    loop {
        match args.peek().map(String::as_str) {
            Some("--engine=vm") => engine = pyrs_vm::Engine::Vm,
            Some("--engine=adaptive") => engine = pyrs_vm::Engine::Adaptive,
            Some("--stats") => show_stats = true,
            Some(arg) if arg.starts_with("--engine=") => {
                eprintln!("pyrs: unsupported engine {arg}");
                return ExitCode::from(2);
            }
            _ => break,
        }
        args.next();
    }
    let source = match args.next().as_deref() {
        Some("--version" | "-V") => {
            let version = env!("CARGO_PKG_VERSION");
            println!("py.rs {version}");
            if args.next().as_deref() == Some("--verbose") {
                println!(
                    "CPython compatibility target: {}\nImplementation: pyrs\nExecution engine: {engine:?}\nArchitecture: {}\nPlatform: {}",
                    version.split('-').next().unwrap_or(version),
                    env::consts::ARCH,
                    env::consts::OS
                )
            }
            return ExitCode::SUCCESS;
        }
        Some("-c") => args
            .next()
            .ok_or_else(|| io::Error::other("argument expected for -c")),
        None | Some("-") => {
            let mut buf = String::new();
            io::stdin().read_to_string(&mut buf).map(|_| buf)
        }
        Some(path) => fs::read_to_string(path),
    };
    let source = match source {
        Ok(s) => s,
        Err(e) => {
            eprintln!("pyrs: {e}");
            return ExitCode::from(2);
        }
    };
    match pyrs_parser::parse(&source).and_then(|ast| {
        pyrs_vm::execute_with_engine(
            &pyrs_compiler::compile(&ast),
            &mut io::stdout().lock(),
            engine,
        )
    }) {
        Ok(stats) => {
            if show_stats {
                eprintln!(
                    "engine={engine:?} blocks={} guard_failures={} frames_reused={}",
                    stats.blocks_executed, stats.guard_failures, stats.frames_reused
                );
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
