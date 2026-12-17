use std;

/// The zero and carry flags (SPEC.md §5, "Flag ownership").
#[derive(Clone)]
pub struct Flags {
    pub zero: bool,
    pub carry: bool,
}

impl Flags {
    pub fn new() -> Flags {
        Flags { zero: false, carry: false }
    }
}

impl std::fmt::Debug for Flags {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(
            f,
            "\n            zero:  {}\n            carry: {}",
            self.zero as u8, self.carry as u8
        )
    }
}
