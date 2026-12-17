use std;

pub struct Flags {
    zero: u8,
    carry: u8,
}

impl Flags {
    pub fn new() -> Flags {
        Flags { zero: 0, carry: 0 }
    }

    #[cfg(test)]
    pub fn zero(&self) -> bool {
        self.zero != 0
    }

    #[cfg(test)]
    pub fn carry(&self) -> bool {
        self.carry != 0
    }

    /// updates flags from the result of an arithmetic operation
    pub fn set_from_result(&mut self, result: u8, carry: bool) {
        self.zero = (result == 0) as u8;
        self.carry = carry as u8;
    }
}

impl std::fmt::Debug for Flags {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(
            f,
            r"
            zero:  {} 
            carry: {}",
            &self.zero,
            &self.carry
        )
    }
}
