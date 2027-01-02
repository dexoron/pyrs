// SPDX-License-Identifier: GPL-3.0-or-later
use pyrs_vm::Engine;
use std::{
    env, fs,
    io::{self, Read, Write},
    process::ExitCode,
};

const HELP: &str = r#"py.rs — Experimental Python interpreter in Rust

Usage: pyrs [options] [-c CODE | FILE | -]
       pyrs --version [--verbose]

Input:
  -c CODE                 Execute Python source supplied as one argument
  FILE                    Read a UTF-8 Python file
  -                       Read stdin until EOF (also the default)
  --                      End options before a filename beginning with '-'

Execution:
  --engine=adaptive       Specialize hot integer loops (default)
  --engine=vm             Run the baseline bytecode VM
  --stats                 Print VM counters to stderr after execution

Inspection (choose one, no execution):
  --check                 Parse and compile the supported subset silently
  --emit-ast              Print the py.rs syntax tree
  --emit-bytecode         List instructions and jump targets

Information:
  -h, --help              Show this help
  -V, --version           Show py.rs version, CPython target and engine
  -VV, --version --verbose
                          Include compiler, target and build settings

Examples:
  pyrs -c 'print(2**100)'
  pyrs --stats examples/fib.py
  pyrs --emit-bytecode -c 'print(6 * 7)'

Exit codes: 0 success, 1 program error, 2 usage or input error"#;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Run,
    Check,
    Ast,
    Bytecode,
}

fn usage(message: &str) -> ExitCode {
    eprintln!("pyrs: {message}\nTry 'pyrs --help' for usage.");
    ExitCode::from(2)
}

fn version(out: &mut impl Write, engine: Engine, verbose: bool) -> io::Result<()> {
    let version = env!("CARGO_PKG_VERSION");
    let target = version.split_once('-').map_or(version, |(base, _)| base);
    writeln!(out, "py.rs {version}")?;
    writeln!(out, "CPython compatibility target: {target} (partial)")?;
    writeln!(out, "Execution engine: {engine:?}")?;
    if verbose {
        writeln!(out, "Implementation: pyrs")?;
        writeln!(out, "Cranelift available: {}", cfg!(feature = "cranelift"))?;
        writeln!(out, "Architecture: {}", env::consts::ARCH)?;
        writeln!(out, "Platform: {}", env::consts::OS)?;
        writeln!(out, "Build target: {}", env!("PYRS_TARGET"))?;
        writeln!(out, "Compiler: {}", env!("PYRS_COMPILER"))?;
        writeln!(out, "Optimization level: {}", env!("PYRS_OPT_LEVEL"))?;
        writeln!(out, "Debug assertions: {}", cfg!(debug_assertions))?;
        writeln!(out, "Pointer width: {} bits", usize::BITS)?;
    }
    Ok(())
}

fn run(out: &mut impl Write) -> io::Result<ExitCode> {
    let mut args = env::args().skip(1);
    let mut engine = Engine::default();
    let mut stats = false;
    let mut mode = Mode::Run;
    let mut show_version = false;
    let mut verbose = false;
    let mut command = None;
    let file = loop {
        let Some(arg) = args.next() else { break None };
        match arg.as_str() {
            "-h" | "--help" => {
                writeln!(out, "{HELP}")?;
                #[cfg(feature = "cranelift")]
                writeln!(
                    out,
                    "\nExperimental: --engine=cranelift (alias --engine=jit), --jit-stats"
                )?;
                return Ok(ExitCode::SUCCESS);
            }
            "-V" | "--version" | "-VV" => {
                verbose |= show_version || arg == "-VV";
                show_version = true;
            }
            "--verbose" => verbose = true,
            "--stats" => stats = true,
            #[cfg(feature = "cranelift")]
            "--jit-stats" => stats = true,
            "--check" | "--emit-ast" | "--emit-bytecode" => {
                if mode != Mode::Run {
                    return Ok(usage("choose one inspection mode"));
                }
                mode = match arg.as_str() {
                    "--check" => Mode::Check,
                    "--emit-ast" => Mode::Ast,
                    _ => Mode::Bytecode,
                };
            }
            "-c" => {
                let Some(code) = args.next() else {
                    return Ok(usage("argument expected for -c"));
                };
                command = Some(code);
                break None;
            }
            "--" => break args.next(),
            _ if arg.starts_with("--engine=") => {
                engine = match arg["--engine=".len()..].parse() {
                    Ok(choice) => choice,
                    Err(e) => return Ok(usage(&e)),
                };
            }
            _ if arg.starts_with('-') && arg != "-" => {
                return Ok(usage(&format!("unknown option {arg}")));
            }
            _ => break Some(arg),
        }
    };
    if show_version {
        version(out, engine, verbose)?;
        return Ok(ExitCode::SUCCESS);
    }
    if verbose {
        return Ok(usage("--verbose requires --version"));
    }
    if stats && mode != Mode::Run {
        return Ok(usage("--stats requires execution"));
    }

    let filename = if command.is_some() {
        "<string>"
    } else {
        file.as_deref().filter(|p| *p != "-").unwrap_or("<stdin>")
    };
    let source = if let Some(code) = command {
        code
    } else if let Some(path) = file.as_deref().filter(|p| *p != "-") {
        match fs::read_to_string(path) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("pyrs: cannot read {path:?}: {e}");
                return Ok(ExitCode::from(2));
            }
        }
    } else {
        let mut buf = String::new();
        if let Err(e) = io::stdin().read_to_string(&mut buf) {
            eprintln!("pyrs: cannot read stdin: {e}");
            return Ok(ExitCode::from(2));
        }
        buf
    };
    let ast = match pyrs_parser::parse(&source) {
        Ok(ast) => ast,
        Err(e) => {
            eprintln!("{e}");
            return Ok(ExitCode::FAILURE);
        }
    };
    if mode == Mode::Ast {
        writeln!(out, "{ast:#?}")?;
        return Ok(ExitCode::SUCCESS);
    }
    let code = match pyrs_compiler::compile(&ast) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("{e}");
            return Ok(ExitCode::FAILURE);
        }
    };
    for (line, keyword) in code.finally_warnings() {
        eprintln!("{filename}:{line}: SyntaxWarning: '{keyword}' in a 'finally' block");
    }
    if mode == Mode::Bytecode {
        pyrs_bytecode::disassemble(&code, out)?;
    } else if mode == Mode::Run {
        match pyrs_vm::execute_with_source(&code, out, engine, filename, &source) {
            Ok(s) if stats => eprintln!(
                "engine={engine:?} blocks={} guard_failures={} frames_reused={} jit_compiled={} jit_rejected={} jit_entries={} jit_bailouts={} jit_ns={}",
                s.blocks_executed,
                s.guard_failures,
                s.frames_reused,
                s.jit_compiled,
                s.jit_rejected,
                s.jit_entries,
                s.jit_bailouts,
                s.jit_ns
            ),
            Ok(_) => {}
            Err(e) => {
                eprintln!("{e}");
                return Ok(ExitCode::FAILURE);
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    match run(&mut io::stdout().lock()) {
        Ok(status) => status,
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("pyrs: {e}");
            ExitCode::FAILURE
        }
    }
}
