// SPDX-License-Identifier: GPL-3.0-or-later
//! Execute an unchanged function module plus a separately parsed benchmark call.
use std::{env, fs, time::Instant};
fn main() -> Result<(), String> {
    let mut args = env::args().skip(1);
    let source =
        fs::read_to_string(args.next().ok_or("missing source")?).map_err(|e| e.to_string())?;
    let limit = args
        .next()
        .ok_or("missing limit")?
        .parse::<u64>()
        .map_err(|e| e.to_string())?;
    let runs = args
        .next()
        .ok_or("missing runs")?
        .parse::<usize>()
        .map_err(|e| e.to_string())?;
    let mut module = pyrs_parser::parse(&source)?;
    module.extend(pyrs_parser::parse(&format!(
        "print(longest_collatz_sequence({limit}))"
    ))?);
    let code = pyrs_compiler::compile(&module)?;
    for _ in 0..runs {
        let mut output = vec![];
        let now = Instant::now();
        pyrs_vm::execute(&code, &mut output)?;
        let elapsed = now.elapsed().as_nanos();
        println!("{} {}", elapsed, String::from_utf8_lossy(&output).trim());
    }
    Ok(())
}
