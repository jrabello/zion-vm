use std;

/// The input and output ports. Nothing sets `input` in version 1, so it is always 0.
#[derive(Clone)]
pub struct Io {
    pub input: u8,
    pub output: u8,
}

impl Io {
    pub fn new() -> Io {
        Io { input: 0, output: 0 }
    }
}

impl std::fmt::Debug for Io {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(
            f,
            "\n            in:  {:X}h {:b}b\n            out: {:X}h {:b}b",
            self.input, self.input, self.output, self.output
        )
    }
}
