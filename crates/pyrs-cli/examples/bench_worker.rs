// SPDX-License-Identifier: GPL-3.0-or-later
//! Line protocol used by benchmark/run.py. The source and call are parsed separately.
use std::{
    env, fs,
    io::{self, BufRead, Write},
};
fn main() -> Result<(), String> {
    let mut args = env::args().skip(1);
    let source = fs::read_to_string(args.next().ok_or("source")?).map_err(|e| e.to_string())?;
    let entry = args.next().ok_or("entry")?;
    let n = args
        .next()
        .ok_or("input")?
        .parse::<u64>()
        .map_err(|e| e.to_string())?;
    let mut module = pyrs_parser::parse(&source)?;
    module.extend(pyrs_parser::parse(&format!("print({entry}({n}))"))?);
    let code = pyrs_compiler::compile(&module)?;
    let engine = args.next().unwrap_or_else(|| "adaptive".into()).parse()?;
    let mut program = pyrs_vm::Program::new(&code, engine);
    let mut total_ns = 0;
    let mut entries = 0;
    let mut out = io::stdout().lock();
    writeln!(out, "READY").map_err(|e| e.to_string())?;
    for line in io::stdin().lock().lines() {
        if line.map_err(|e| e.to_string())? != n.to_string() {
            return Err("unexpected input".into());
        }
        let stats = program.run(&mut out)?;
        entries += stats.jit_entries;
        total_ns += stats.jit_ns;
        out.flush().map_err(|e| e.to_string())?;
    }
    eprintln!("native_entries {entries}\njit_ns {total_ns}");
    Ok(())
}
