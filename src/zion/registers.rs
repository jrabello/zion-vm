use std;
use std::ops::{Index, IndexMut};
use zion::instruction::Reg;

/// The general registers a–f and the instruction pointer.
#[derive(Clone)]
pub struct Registers {
    general: [u8; 6],
    /// Address of the next instruction: 0..=256, where 256 means past the end of code memory.
    ip: u16,
}

impl Registers {
    pub fn new() -> Registers {
        Registers { general: [0; 6], ip: 0 }
    }

    pub fn ip(&self) -> u16 {
        self.ip
    }

    /// Sets ip. Callers keep it in 0..=256: a jump target is a byte, and a fall-through
    /// address is at most 256 because decoding checked the instruction fits.
    pub fn set_ip(&mut self, ip: u16) {
        self.ip = ip;
    }
}

impl Index<Reg> for Registers {
    type Output = u8;
    fn index(&self, reg: Reg) -> &u8 {
        &self.general[reg as usize]
    }
}

impl IndexMut<Reg> for Registers {
    fn index_mut(&mut self, reg: Reg) -> &mut u8 {
        &mut self.general[reg as usize]
    }
}

impl std::fmt::Debug for Registers {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        for (name, value) in ["a", "b", "c", "d", "e", "f"].iter().zip(self.general.iter()) {
            write!(f, "\n            {}:  {:X}h {:b}b", name, value, value)?;
        }
        write!(f, "\n            ip: {:X}h {:b}b", self.ip, self.ip)
    }
}
