//! The zion machine and its step function (SPEC.md §3, §5).

use std;
use zion::cache::Cache;
use zion::decode::decode;
use zion::flags::Flags;
use zion::instruction::{Instruction, Operand, Place, Reg};
use zion::io::Io;
use zion::registers::Registers;
use zion::status::{LoadError, Status};

#[derive(Clone)]
pub struct Cpu {
    status: Status,
    registers: Registers,
    flags: Flags,
    io: Io,
    cache: Cache,
}

impl Cpu {
    /// Creates a machine in its initial state with `program` in code memory (SPEC.md §2).
    pub fn load(program: &[u8]) -> Result<Cpu, LoadError> {
        Ok(Cpu {
            status: Status::Running,
            registers: Registers::new(),
            flags: Flags::new(),
            io: Io::new(),
            cache: Cache::load(program)?,
        })
    }

    /// Runs one instruction. A halted or faulted machine is left unchanged.
    /// A fault changes only the status.
    pub fn step(&mut self) -> Status {
        if self.status != Status::Running {
            return self.status;
        }
        let ip = self.registers.ip();
        match decode(self.cache.code_from(ip)) {
            Err(fault) => self.status = Status::Faulted(fault),
            Ok((instruction, size)) => self.execute(instruction, ip + u16::from(size)),
        }
        self.status
    }

    /// Steps until the machine halts or faults, or `max_steps` steps have run.
    /// Returns Running if the step limit was reached.
    pub fn run(&mut self, max_steps: u64) -> Status {
        for _ in 0..max_steps {
            if self.step() != Status::Running {
                break;
            }
        }
        self.status
    }

    pub fn status(&self) -> Status {
        self.status
    }

    pub fn register(&self, reg: Reg) -> u8 {
        self.registers[reg]
    }

    /// The instruction pointer: 0..=256, where 256 means past the end of code memory.
    pub fn ip(&self) -> u16 {
        self.registers.ip()
    }

    pub fn zero(&self) -> bool {
        self.flags.zero
    }

    pub fn carry(&self) -> bool {
        self.flags.carry
    }

    pub fn input(&self) -> u8 {
        self.io.input
    }

    pub fn output(&self) -> u8 {
        self.io.output
    }

    pub fn data(&self, addr: u8) -> u8 {
        self.cache.data(addr)
    }

    /// Applies a decoded instruction (SPEC.md §5). Never fails: decoding already
    /// rejected everything that could. `next` is the address after the instruction.
    fn execute(&mut self, instruction: Instruction, next: u16) {
        let mut new_ip = next;
        match instruction {
            Instruction::Stp => self.status = Status::Halted,
            Instruction::Mov(dst, src) => {
                let value = self.read(src);
                self.write(dst, value);
            }
            Instruction::Add(dst, src) => {
                let sum = u16::from(self.registers[dst]) + u16::from(self.read(src));
                self.set_sum(dst, sum);
            }
            Instruction::Adc(dst, src) => {
                let sum = u16::from(self.registers[dst])
                    + u16::from(self.read(src))
                    + u16::from(self.flags.carry);
                self.set_sum(dst, sum);
            }
            Instruction::Inc(reg) => {
                let value = self.registers[reg].wrapping_add(1);
                self.set_count(reg, value);
            }
            Instruction::Dec(reg) => {
                let value = self.registers[reg].wrapping_sub(1);
                self.set_count(reg, value);
            }
            Instruction::Jmp(target) => new_ip = u16::from(target),
            Instruction::Jnz(target) => {
                if !self.flags.zero {
                    new_ip = u16::from(target);
                }
            }
            Instruction::In(dst) => {
                let value = self.io.input;
                self.write(dst, value);
            }
            Instruction::Out(src) => self.io.output = self.read_place(src),
        }
        self.registers.set_ip(new_ip);
    }

    /// Stores the low byte of an ADD/ADC sum and sets carry from the high bit. Zero is untouched.
    fn set_sum(&mut self, reg: Reg, sum: u16) {
        self.registers[reg] = (sum & 0xFF) as u8;
        self.flags.carry = sum > 0xFF;
    }

    /// Stores an INC/DEC result and sets zero from it. Carry is untouched.
    fn set_count(&mut self, reg: Reg, value: u8) {
        self.registers[reg] = value;
        self.flags.zero = value == 0;
    }

    fn read(&self, operand: Operand) -> u8 {
        match operand {
            Operand::Imm(value) => value,
            Operand::Place(place) => self.read_place(place),
        }
    }

    fn read_place(&self, place: Place) -> u8 {
        match place {
            Place::Reg(reg) => self.registers[reg],
            Place::Mem(addr) => self.cache.data(addr),
            Place::Ind(pointer) => self.cache.data(self.registers[pointer]),
        }
    }

    fn write(&mut self, place: Place, value: u8) {
        match place {
            Place::Reg(reg) => self.registers[reg] = value,
            Place::Mem(addr) => self.cache.set_data(addr, value),
            Place::Ind(pointer) => {
                let addr = self.registers[pointer];
                self.cache.set_data(addr, value);
            }
        }
    }
}

impl std::fmt::Debug for Cpu {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(
            f,
            "status: {}\n\nregs:{:?}\n\nflags:{:?}\n\nio:{:?}\n\ncache:{:?}",
            self.status, self.registers, self.flags, self.io, self.cache
        )
    }
}
