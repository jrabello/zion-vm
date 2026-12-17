use std;

/// size of each memory bank: every u8 address (0x00..=0xFF) is valid
pub const MEM_SIZE: usize = 0x100;

pub struct Cache {
    code: [u8; MEM_SIZE],
    data: [u8; MEM_SIZE],
}

impl Cache {
    pub fn new() -> Cache {
        Cache {
            code: [0; MEM_SIZE],
            data: [0; MEM_SIZE],
        }
    }

    pub fn store_code(&mut self, program: &[u8]) {
        //copies program to cache memory(code)
        if program.len() > self.code.len() {
            panic!(
                "your program is too big to fit in cache memory! ({} bytes, max {})",
                program.len(),
                self.code.len()
            );
        }
        self.code[..program.len()].copy_from_slice(program);
    }

    pub fn get_code_at(&self, addr: u8) -> u8 {
        //gets a byte from cache memory(code)
        self.code[addr as usize]
    }

    pub fn get_data_at(&self, mem_addr: u8) -> u8 {
        //gets data from cache memory(data)
        self.data[mem_addr as usize]
    }

    pub fn set_data_at(&mut self, mem_addr: u8, data: u8) {
        self.data[mem_addr as usize] = data;
    }
}

impl std::fmt::Debug for Cache {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        //formatting code
        write!(f, "\n\tcode:[ ")?;
        for &byte in &self.code[..] {
            write!(f, "{:X} ", byte)?;
        }
        //formatting data
        write!(f, "]\n\tdata:[ ")?;
        for &byte in &self.data[..] {
            write!(f, "{:X} ", byte)?;
        }
        write!(f, "]")
    }
}
