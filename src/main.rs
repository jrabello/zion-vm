//! Command-line runner: loads a program file, runs it and prints the final machine state.
//!
//! Exit codes: 0 halted, 1 the program could not be read or loaded,
//! 2 faulted, 3 still running when the step limit was reached.

extern crate zion_vm;

use std::env;
use std::fs;
use std::process;
use zion_vm::{Cpu, Status};

/// Steps to run before giving up on a program that never halts.
const STEP_LIMIT: u64 = 10_000_000;

fn main() {
    let path = env::args().nth(1).unwrap_or_else(|| "program.bin".to_string());
    let program = fs::read(&path).unwrap_or_else(|e| {
        eprintln!("error: unable to read {}: {}", path, e);
        process::exit(1);
    });
    let mut cpu = Cpu::load(&program).unwrap_or_else(|e| {
        eprintln!("error: {}: {}", path, e);
        process::exit(1);
    });

    let status = cpu.run(STEP_LIMIT);
    println!("{:?}", cpu);
    process::exit(match status {
        Status::Halted => 0,
        Status::Faulted(_) => 2,
        Status::Running => 3,
    });
}
