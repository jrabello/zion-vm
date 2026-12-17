use std;
use zion::status::LoadError;

/// Size of each memory bank: every byte address (0x00..=0xFF) is valid.
pub const MEM_SIZE: usize = 0x100;

/// Code and data memory, kept separate. Code memory is read-only after loading.
#[derive(Clone)]
pub struct Cache {
    code: [u8; MEM_SIZE],
    data: [u8; MEM_SIZE],
}

impl Cache {
    /// Copies the program into code memory; the rest of both memories is zero.
    pub fn load(program: &[u8]) -> Result<Cache, LoadError> {
        if program.len() > MEM_SIZE {
            return Err(LoadError::ProgramTooLarge(program.len()));
        }
        let mut code = [0; MEM_SIZE];
        code[..program.len()].copy_from_slice(program);
        Ok(Cache { code, data: [0; MEM_SIZE] })
    }

    /// Code memory from `ip` to its end: empty when ip is 256 (or more).
    pub fn code_from(&self, ip: u16) -> &[u8] {
        self.code.get(ip as usize..).unwrap_or(&[])
    }

    pub fn data(&self, addr: u8) -> u8 {
        self.data[addr as usize]
    }

    pub fn set_data(&mut self, addr: u8, value: u8) {
        self.data[addr as usize] = value;
    }
}

impl std::fmt::Debug for Cache {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "\n\tcode:[ ")?;
        for &byte in &self.code[..] {
            write!(f, "{:X} ", byte)?;
        }
        write!(f, "]\n\tdata:[ ")?;
        for &byte in &self.data[..] {
            write!(f, "{:X} ", byte)?;
        }
        write!(f, "]")
    }
}
