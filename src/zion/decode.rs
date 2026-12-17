//! Decoding (SPEC.md §4): turns the bytes at ip into a validated Instruction or a Fault.
//! The checks run in exactly the order the spec lists, so the first failure wins.

use zion::instruction::opcode::*;
use zion::instruction::{Instruction, Operand, Reg};
use zion::status::Fault;

/// Size in bytes of each legal opcode, or None if the opcode is illegal (SPEC.md §4.1).
fn size_of(opcode: u8) -> Option<usize> {
    match opcode {
        STP => Some(1),
        MOV_R_R | MOV_R_IMM | MOV_R_IND | MOV_IND_R | ADD_R_R | ADD_R_IMM | ADC_R_R
        | ADC_R_IMM => Some(3),
        INC | DEC | JMP | JNZ | IN | OUT => Some(2),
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

    // check 4: constructor arguments are evaluated left to right, so registers are
    // checked first operand first
    let instruction = match code[..size] {
        [STP] => Instruction::Stp,
        [MOV_R_R, r, s] => Instruction::Mov(reg(r)?, Operand::Reg(reg(s)?)),
        [MOV_R_IMM, r, n] => Instruction::Mov(reg(r)?, Operand::Imm(n)),
        [MOV_R_IND, r, p] => Instruction::Load(reg(r)?, reg(p)?),
        [MOV_IND_R, p, r] => Instruction::Store(reg(p)?, reg(r)?),
        [ADD_R_R, r, s] => Instruction::Add(reg(r)?, Operand::Reg(reg(s)?)),
        [ADD_R_IMM, r, n] => Instruction::Add(reg(r)?, Operand::Imm(n)),
        [ADC_R_R, r, s] => Instruction::Adc(reg(r)?, Operand::Reg(reg(s)?)),
        [ADC_R_IMM, r, n] => Instruction::Adc(reg(r)?, Operand::Imm(n)),
        [INC, r] => Instruction::Inc(reg(r)?),
        [DEC, r] => Instruction::Dec(reg(r)?),
        [JMP, n] => Instruction::Jmp(n),
        [JNZ, n] => Instruction::Jnz(n),
        [IN, r] => Instruction::In(reg(r)?),
        [OUT, r] => Instruction::Out(reg(r)?),
        // size_of and these patterns list the same opcodes, so this arm never runs;
        // it keeps decode total instead of panicking if the two ever disagree
        _ => return Err(Fault::IllegalOpcode(opcode)),
    };
    Ok((instruction, size as u8))
}

fn reg(byte: u8) -> Result<Reg, Fault> {
    Reg::from_byte(byte).ok_or(Fault::IllegalRegister(byte))
}
