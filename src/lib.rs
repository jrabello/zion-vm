//! zion-vm: a virtual machine for the zion 8-bit architecture.
//!
//! The machine's behaviour is defined by SPEC.md; this crate implements it.
//! Every input has a defined outcome: invalid programs fault, they never panic.

mod zion;

pub use zion::instruction::{opcode, operand_type, Reg};
pub use zion::status::{Fault, LoadError, Status};
pub use zion::Cpu;
