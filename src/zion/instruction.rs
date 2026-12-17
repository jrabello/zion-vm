//! Instruction encoding (SPEC.md §4) and the validated form the decoder produces.

/// Opcodes: the first byte of every instruction. Any other byte is illegal.
pub mod opcode {
    pub const STP: u8 = 0x00;
    pub const ADD: u8 = 0x01;
    pub const INC: u8 = 0x05;
    pub const DEC: u8 = 0x06;
    pub const JMP: u8 = 0x07;
    pub const JNZ: u8 = 0x09;
    pub const MOV: u8 = 0x13;
    pub const IN: u8 = 0x17;
    pub const OUT: u8 = 0x18;
    pub const ADC: u8 = 0x1A;
}

/// Operand types: the second byte of every instruction except STP.
pub mod operand_type {
    pub const R: u8 = 0x00;
    pub const IMM: u8 = 0x01;
    pub const MEM: u8 = 0x02;
    pub const R_R: u8 = 0x03;
    pub const R_IMM: u8 = 0x04;
    pub const R_MEM: u8 = 0x05;
    pub const MEM_R: u8 = 0x06;
    pub const R_IND: u8 = 0x07;
    pub const IND_R: u8 = 0x08;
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

/// A location an instruction can read and write (SPEC.md §4.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// `R[r]`
    Reg(Reg),
    /// `data[addr]`
    Mem(u8),
    /// `data[R[r]]`: the register holds the address
    Ind(Reg),
}

/// A value an instruction can read: a location, or a byte written in the instruction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operand {
    Place(Place),
    Imm(u8),
}

/// A fully validated instruction. Every value of this type can be executed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Instruction {
    Stp,
    Mov(Place, Operand),
    Add(Reg, Operand),
    Adc(Reg, Operand),
    Inc(Reg),
    Dec(Reg),
    Jmp(u8),
    Jnz(u8),
    In(Place),
    Out(Place),
}
