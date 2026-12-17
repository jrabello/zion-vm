//! Decoding (SPEC.md §4): turns the bytes at ip into a validated Instruction or a Fault.
//! The checks run in exactly the order the spec lists, so the first failure wins.

use zion::instruction::opcode::*;
use zion::instruction::operand_type::*;
use zion::instruction::{Instruction, Operand, Place, Reg};
use zion::status::Fault;

/// Size in bytes of each legal opcode, or None if the opcode is illegal (SPEC.md §4.1).
fn size_of(opcode: u8) -> Option<usize> {
    match opcode {
        STP => Some(1),
        ADD | ADC | MOV => Some(4),
        INC | DEC | JMP | JNZ | IN | OUT => Some(3),
        _ => None,
    }
}

/// Decodes the instruction at the start of `code`: the code memory from ip to its end
/// (empty when ip is 256). Returns the instruction and its size in bytes.
pub fn decode(code: &[u8]) -> Result<(Instruction, u8), Fault> {
    // check 1: ip ≤ 255
    let opcode = match code.first() {
        Some(&byte) => byte,
        None => return Err(Fault::CodeOutOfBounds),
    };
    // check 2: legal opcode
    let size = size_of(opcode).ok_or(Fault::IllegalOpcode(opcode))?;
    // check 3: the whole instruction is inside code memory
    if code.len() < size {
        return Err(Fault::CodeOutOfBounds);
    }

    // checks 4 and 5: each match on the type byte runs before any register is checked,
    // and constructor arguments are evaluated first operand first
    let instruction = match code[..size] {
        [STP] => Instruction::Stp,
        [MOV, type_, x, y] => match type_ {
            R_R => Instruction::Mov(reg_place(x)?, reg_operand(y)?),
            R_IMM => Instruction::Mov(reg_place(x)?, Operand::Imm(y)),
            R_MEM => Instruction::Mov(reg_place(x)?, Operand::Place(Place::Mem(y))),
            MEM_R => Instruction::Mov(Place::Mem(x), reg_operand(y)?),
            R_IND => Instruction::Mov(reg_place(x)?, Operand::Place(Place::Ind(reg(y)?))),
            IND_R => Instruction::Mov(Place::Ind(reg(x)?), reg_operand(y)?),
            _ => return Err(Fault::IllegalType(MOV, type_)),
        },
        [op @ ADD, type_, x, y] | [op @ ADC, type_, x, y] => {
            let (dst, src) = match type_ {
                R_R => (reg(x)?, reg_operand(y)?),
                R_IMM => (reg(x)?, Operand::Imm(y)),
                R_MEM => (reg(x)?, Operand::Place(Place::Mem(y))),
                _ => return Err(Fault::IllegalType(op, type_)),
            };
            if op == ADD {
                Instruction::Add(dst, src)
            } else {
                Instruction::Adc(dst, src)
            }
        }
        [op @ INC, type_, x] | [op @ DEC, type_, x] => match type_ {
            R if op == INC => Instruction::Inc(reg(x)?),
            R => Instruction::Dec(reg(x)?),
            _ => return Err(Fault::IllegalType(op, type_)),
        },
        [op @ JMP, type_, target] | [op @ JNZ, type_, target] => match type_ {
            IMM if op == JMP => Instruction::Jmp(target),
            IMM => Instruction::Jnz(target),
            _ => return Err(Fault::IllegalType(op, type_)),
        },
        [op @ IN, type_, x] | [op @ OUT, type_, x] => {
            let place = match type_ {
                R => reg_place(x)?,
                MEM => Place::Mem(x),
                _ => return Err(Fault::IllegalType(op, type_)),
            };
            if op == IN {
                Instruction::In(place)
            } else {
                Instruction::Out(place)
            }
        }
        // size_of and these patterns list the same opcodes, so this arm never runs;
        // it keeps decode total instead of panicking if the two ever disagree
        _ => return Err(Fault::IllegalOpcode(opcode)),
    };
    Ok((instruction, size as u8))
}

fn reg(byte: u8) -> Result<Reg, Fault> {
    Reg::from_byte(byte).ok_or(Fault::IllegalRegister(byte))
}

fn reg_place(byte: u8) -> Result<Place, Fault> {
    reg(byte).map(Place::Reg)
}

fn reg_operand(byte: u8) -> Result<Operand, Fault> {
    reg_place(byte).map(Operand::Place)
}
