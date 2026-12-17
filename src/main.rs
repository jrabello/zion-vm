mod zion;
use std::env;
use std::fs;

#[macro_use] extern crate enum_primitive_derive;
extern crate num_traits;

fn main() {
    // path to the compiled program: first argument, or program.bin in the current directory
    let path = env::args().nth(1).unwrap_or_else(|| "program.bin".to_string());
    let program = fs::read(&path)
        .unwrap_or_else(|e| panic!("Unable to read {}: {}", path, e));

    // creating cpu instance, running it and printing the final machine state
    let mut cpu = zion::Cpu::new();
    cpu.run(&program);
    println!("{:?}", cpu);
}
