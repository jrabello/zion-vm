//! Instruction encoding (SPEC.md §4) and the validated form the decoder produces.

/// Opcodes: the first byte of every instruction (SPEC.md §4.1). Each operand form has its
/// own opcode, named after the form: `MOV_R_IND` is `mov r, [p]`. Any other byte is illegal.
pub mod opcode {
    pub const STP: u8 = 0x00;
    pub const MOV_R_R: u8 = 0x01;
    pub const MOV_R_IMM: u8 = 0x02;
    pub const MOV_R_IND: u8 = 0x03;
    pub const MOV_IND_R: u8 = 0x04;
    pub const ADD_R_R: u8 = 0x05;
    pub const ADD_R_IMM: u8 = 0x06;
    pub const ADC_R_R: u8 = 0x07;
    pub const ADC_R_IMM: u8 = 0x08;
    pub const INC: u8 = 0x09;
    pub const DEC: u8 = 0x0A;
    pub const JMP: u8 = 0x0B;
    pub const JNZ: u8 = 0x0C;
    pub const IN: u8 = 0x0D;
    pub const OUT: u8 = 0x0E;
}

/// A general register. The discriminant is its number in an instruction.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reg {
    A = 0,
    B = 1,
    C = 2,
    D = 3,
    E = 4,
    F = 5,
}

impl Reg {
    /// Every register, in number order.
    pub const ALL: [Reg; 6] = [Reg::A, Reg::B, Reg::C, Reg::D, Reg::E, Reg::F];

    /// The register with this number, or None if the number is above 5.
    pub fn from_byte(byte: u8) -> Option<Reg> {
        Reg::ALL.get(byte as usize).cloned()
    }
}

/// The source of MOV, ADD and ADC: a register, or a byte written in the instruction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operand {
    Reg(Reg),
    Imm(u8),
}

/// A fully validated instruction. Every value of this type can be executed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Instruction {
    Stp,
    /// `mov r, s` and `mov r, n`
    Mov(Reg, Operand),
    /// `mov r, [p]`: the destination, then the pointer register
    Load(Reg, Reg),
    /// `mov [p], r`: the pointer register, then the source
    Store(Reg, Reg),
    Add(Reg, Operand),
    Adc(Reg, Operand),
    Inc(Reg),
    Dec(Reg),
    Jmp(u8),
    Jnz(u8),
    In(Reg),
    Out(Reg),
}
