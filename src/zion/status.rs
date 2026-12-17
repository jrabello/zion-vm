//! Machine status and the errors a program can cause (SPEC.md §2, §3, §6).

use std::fmt;

/// Where the machine is in its life. Halted and Faulted are final.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Running,
    Halted,
    Faulted(Fault),
}

/// Why an instruction could not run. A fault changes nothing but the status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    /// ip is 256, or the instruction at ip extends past the end of code memory.
    CodeOutOfBounds,
    /// The opcode byte is not a zion instruction.
    IllegalOpcode(u8),
    /// The type byte (second value) is not legal for the opcode (first value).
    IllegalType(u8, u8),
    /// A register operand is above 5.
    IllegalRegister(u8),
}

/// Why a program could not be loaded. No machine is created.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadError {
    /// The program is longer than the 256 bytes of code memory (its length).
    ProgramTooLarge(usize),
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match *self {
            Status::Running => write!(f, "running (step limit reached)"),
            Status::Halted => write!(f, "halted"),
            Status::Faulted(fault) => write!(f, "faulted: {}", fault),
        }
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match *self {
            Fault::CodeOutOfBounds => write!(f, "instruction runs past the end of code memory"),
            Fault::IllegalOpcode(op) => write!(f, "illegal opcode 0x{:02X}", op),
            Fault::IllegalType(op, t) => {
                write!(f, "illegal type 0x{:02X} for opcode 0x{:02X}", t, op)
            }
            Fault::IllegalRegister(r) => write!(f, "illegal register 0x{:02X}", r),
        }
    }
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match *self {
            LoadError::ProgramTooLarge(len) => write!(
                f,
                "program is {} bytes, but code memory holds at most 256",
                len
            ),
        }
    }
}
