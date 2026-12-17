use std;
use zion;
use zion::{Instruction, Registers, Flags, Cache, Io};


pub struct Cpu {
    io: Io,
    registers: Registers,
    flags: Flags,
    cache: Cache,
}

impl Cpu {
    pub fn new() -> Cpu {
        Cpu {
            registers: Registers::new(),
            flags: Flags::new(),
            cache: Cache::new(),
            io: Io::new(),
        }
    }

    /// loads the program into code memory and runs it until a STP instruction
    pub fn run(&mut self, program: &[u8]) {
        //copying program to cache(code)
        self.cache.store_code(program);

        //cpu pipeline
        loop {
            let byte = self.fetch(0);
            let current_instruction = self.decode(byte);
            if !self.execute(current_instruction) {
                break;
            }
        }
    }

    fn fetch(&self, offset: u8) -> u8 {
        //get current byte from cache mem(code), wrapping around the end of memory
        let addr = self.registers.ip().wrapping_add(offset);
        self.cache.get_code_at(addr)
    }

    fn decode(&mut self, byte: u8) -> Instruction {
        //decode instruction
        let mut instr = Instruction::new(byte);
        match instr.get_id() {
            zion::instruction::Id::In => {
                instr.set_type(self.fetch(1));
                instr.set_op1(self.fetch(2));
            }
            zion::instruction::Id::Out => {
                instr.set_type(self.fetch(1));
                instr.set_op1(self.fetch(2));
            }
            zion::instruction::Id::Add => {
                instr.set_type(self.fetch(1));
                instr.set_op1(self.fetch(2));
                instr.set_op2(self.fetch(3));
            }
            zion::instruction::Id::Mov => {
                instr.set_type(self.fetch(1));
                instr.set_op1(self.fetch(2));
                instr.set_op2(self.fetch(3));
            }
            zion::instruction::Id::Stp => {}
            id => panic!("instruction not implemented: {:?}", id),
        }
        //update instruction pointer
        self.registers.ip_update(instr.get_size());
        instr
    }

    /// executes an instruction; returns false when the cpu should stop
    fn execute(&mut self, instr: Instruction) -> bool {
        // execute instruction
        // TODO: matching the id is done here again, let's just consider 
        // implementing a polymorphic instruction(struct) or do some kind of pre-calc
        // table dispatcher
        match instr.get_id() {
            zion::instruction::Id::In => {
                match instr.get_type() {
                    zion::instruction::Type::R => {
                        let reg = instr.get_op1();
                        self.registers.set_value(reg, self.io.get_in());
                    }
                    zion::instruction::Type::MEM => {
                        let mem_addr = instr.get_op1();
                        self.cache.set_data_at(mem_addr, self.io.get_in());
                    }
                    _ => panic!("unknown Id::In type!"),
                }
            }
            zion::instruction::Id::Out => {
                match instr.get_type() {
                    zion::instruction::Type::R => {
                        let reg = instr.get_op1();
                        self.io.set_out(self.registers.get_value(reg));
                    }
                    zion::instruction::Type::MEM => {
                        let mem_addr = instr.get_op1();
                        self.io.set_out(self.cache.get_data_at(mem_addr));
                    }
                    _ => panic!("unknown Id::Out type!"),
                }
            }
            zion::instruction::Id::Mov => {
                match instr.get_type() {
                    zion::instruction::Type::R_R => {
                        //move register, register
                        let reg1 = instr.get_op1();
                        let reg2 = instr.get_op2();
                        let reg_value = self.registers.get_value(reg2);
                        self.registers.set_value(reg1, reg_value);
                    }
                    zion::instruction::Type::R_IMM => {
                        //move register, IMM
                        let reg1 = instr.get_op1();
                        let imm = instr.get_op2();
                        self.registers.set_value(reg1, imm);
                    }
                    zion::instruction::Type::R_MEM => {
                        //move cache(data), register
                        let reg1 = instr.get_op1();
                        let mem_addr = instr.get_op2();
                        self.registers.set_value(
                            reg1,
                            self.cache.get_data_at(mem_addr),
                        );
                    }
                    zion::instruction::Type::MEM_R => {
                        let mem_addr = instr.get_op1();
                        let reg = instr.get_op2();
                        self.cache.set_data_at(
                            mem_addr,
                            self.registers.get_value(reg),
                        );
                    }
                    _ => panic!("unknown Id::Mov type!"),
                }
            }
            zion::instruction::Id::Add => {
                match instr.get_type() {
                    zion::instruction::Type::R_R => {
                        let reg2_value = self.registers.get_value(instr.get_op2());
                        self.add_to_register(instr.get_op1(), reg2_value);
                    }
                    zion::instruction::Type::R_IMM => {
                        self.add_to_register(instr.get_op1(), instr.get_op2());
                    }
                    zion::instruction::Type::R_MEM => {
                        let mem_value = self.cache.get_data_at(instr.get_op2());
                        self.add_to_register(instr.get_op1(), mem_value);
                    }
                    _ => panic!("unknown Id::Add type!"),
                }
            }
            zion::instruction::Id::Stp => return false,
            id => panic!("instruction not implemented: {:?}", id),
        }
        true
    }

    /// adds addend to reg, wrapping on overflow and updating the zero/carry flags
    fn add_to_register(&mut self, reg: u8, addend: u8) {
        let augend = self.registers.get_value(reg);
        let (result, carry) = augend.overflowing_add(addend);
        self.registers.set_value(reg, result);
        self.flags.set_from_result(result, carry);
    }
}

impl std::fmt::Debug for Cpu {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(
            f,
            "regs:{:?}\n\nflags:{:?}\n\nio:{:?}\n\ncache:{:?}",
            &self.registers,
            &self.flags,
            &self.io,
            &self.cache
        )
    }
}

impl Default for Cpu {
    fn default() -> Cpu {
        Cpu {
            registers: Registers::new(),
            flags: Flags::new(),
            cache: Cache::new(),
            io: Io::new(),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::Cpu;
    use zion::instruction::{Id, Type};

    // opcodes
    const STP: u8 = Id::Stp as u8;
    const ADD: u8 = Id::Add as u8;
    const JMP: u8 = Id::Jmp as u8;
    const MOV: u8 = Id::Mov as u8;
    const IN: u8 = Id::In as u8;
    const OUT: u8 = Id::Out as u8;

    // operand types
    const R: u8 = Type::R as u8;
    const MEM: u8 = Type::MEM as u8;
    const R_R: u8 = Type::R_R as u8;
    const R_IMM: u8 = Type::R_IMM as u8;
    const R_MEM: u8 = Type::R_MEM as u8;
    const MEM_R: u8 = Type::MEM_R as u8;

    // registers (index order in Registers)
    const A: u8 = 0;
    const B: u8 = 1;
    const C: u8 = 2;
    const F: u8 = 5;

    fn run(program: &[u8]) -> Cpu {
        let mut cpu = Cpu::new();
        cpu.run(program);
        cpu
    }

    #[test]
    fn stp_stops_and_returns() {
        let cpu = run(&[STP]);
        assert_eq!(cpu.registers.ip(), 1);
    }

    #[test]
    fn empty_program_stops_on_zeroed_memory() {
        let cpu = run(&[]);
        assert_eq!(cpu.registers.ip(), 1);
    }

    #[test]
    fn nothing_after_stp_runs() {
        let cpu = run(&[STP, MOV, R_IMM, A, 0x42]);
        assert_eq!(cpu.registers.get_value(A), 0);
    }

    #[test]
    fn mov_register_immediate() {
        let cpu = run(&[MOV, R_IMM, A, 0x42, STP]);
        assert_eq!(cpu.registers.get_value(A), 0x42);
        assert_eq!(cpu.registers.ip(), 5);
    }

    #[test]
    fn mov_register_register() {
        let cpu = run(&[MOV, R_IMM, A, 0x42, MOV, R_R, F, A, STP]);
        assert_eq!(cpu.registers.get_value(F), 0x42);
    }

    #[test]
    fn mov_through_memory() {
        let cpu = run(&[
            MOV, R_IMM, A, 0x42,
            MOV, MEM_R, 0x10, A,
            MOV, R_MEM, B, 0x10,
            STP,
        ]);
        assert_eq!(cpu.cache.get_data_at(0x10), 0x42);
        assert_eq!(cpu.registers.get_value(B), 0x42);
    }

    #[test]
    fn last_memory_address_is_usable() {
        let cpu = run(&[MOV, R_IMM, A, 0x42, MOV, MEM_R, 0xFF, A, MOV, R_MEM, B, 0xFF, STP]);
        assert_eq!(cpu.registers.get_value(B), 0x42);
    }

    #[test]
    fn bytes_above_0x7f_load_correctly() {
        // not valid UTF-8: used to panic when the program was read as a String
        let cpu = run(&[MOV, R_IMM, A, 0xFF, MOV, R_IMM, B, 0x80, STP]);
        assert_eq!(cpu.registers.get_value(A), 0xFF);
        assert_eq!(cpu.registers.get_value(B), 0x80);
    }

    #[test]
    fn add_register_register() {
        let cpu = run(&[MOV, R_IMM, A, 2, MOV, R_IMM, B, 3, ADD, R_R, A, B, STP]);
        assert_eq!(cpu.registers.get_value(A), 5);
        assert!(!cpu.flags.zero());
        assert!(!cpu.flags.carry());
    }

    #[test]
    fn add_register_immediate() {
        let cpu = run(&[MOV, R_IMM, A, 2, ADD, R_IMM, A, 40, STP]);
        assert_eq!(cpu.registers.get_value(A), 42);
    }

    #[test]
    fn add_register_memory() {
        let cpu = run(&[
            MOV, R_IMM, B, 40,
            MOV, MEM_R, 0x20, B,
            MOV, R_IMM, A, 2,
            ADD, R_MEM, A, 0x20,
            STP,
        ]);
        assert_eq!(cpu.registers.get_value(A), 42);
    }

    #[test]
    fn add_overflow_wraps_and_sets_carry_and_zero() {
        let cpu = run(&[MOV, R_IMM, A, 0xFF, ADD, R_IMM, A, 1, STP]);
        assert_eq!(cpu.registers.get_value(A), 0);
        assert!(cpu.flags.carry());
        assert!(cpu.flags.zero());
    }

    #[test]
    fn add_overflow_with_nonzero_result() {
        let cpu = run(&[MOV, R_IMM, A, 0xF0, ADD, R_IMM, A, 0x20, STP]);
        assert_eq!(cpu.registers.get_value(A), 0x10);
        assert!(cpu.flags.carry());
        assert!(!cpu.flags.zero());
    }

    #[test]
    fn add_clears_carry_after_overflow() {
        let cpu = run(&[MOV, R_IMM, A, 0xFF, ADD, R_IMM, A, 1, ADD, R_IMM, A, 1, STP]);
        assert_eq!(cpu.registers.get_value(A), 1);
        assert!(!cpu.flags.carry());
        assert!(!cpu.flags.zero());
    }

    #[test]
    fn out_from_register_and_memory() {
        let cpu = run(&[MOV, R_IMM, A, 0x42, OUT, R, A, STP]);
        assert_eq!(cpu.io.get_out(), 0x42);

        let cpu = run(&[MOV, R_IMM, A, 0x24, MOV, MEM_R, 0x30, A, OUT, MEM, 0x30, STP]);
        assert_eq!(cpu.io.get_out(), 0x24);
    }

    #[test]
    fn in_to_register_and_memory() {
        let cpu = run(&[MOV, R_IMM, A, 0x42, IN, R, A, STP]);
        assert_eq!(cpu.registers.get_value(A), 0);

        let cpu = run(&[MOV, R_IMM, A, 0x42, MOV, MEM_R, 0x30, A, IN, MEM, 0x30, STP]);
        assert_eq!(cpu.cache.get_data_at(0x30), 0);
    }

    #[test]
    fn full_256_byte_program_fits() {
        let mut program = [0u8; 256];
        program[..4].copy_from_slice(&[MOV, R_IMM, A, 0x42]);
        program[255] = 0xAB;
        let cpu = run(&program);
        assert_eq!(cpu.registers.get_value(A), 0x42);
        assert_eq!(cpu.cache.get_code_at(0xFF), 0xAB);
    }

    #[test]
    fn instruction_ip_wraps_at_end_of_memory() {
        // There are no jumps yet, so the program walks straight to 0xFE:
        //   0x00: add a, 0            (4 bytes)
        //   0x04: 61 x mov c, 0x99    (244 bytes)
        //   0xF8: 2 x out a           (6 bytes)
        //   0xFE: mov ?, ?            operands wrap around to bytes 0x00 and 0x01
        // The wrapped mov reads its register and immediate from the first instruction's
        // bytes, so it is `mov b, R_IMM` (ADD == register b). ip then wraps to 0x02,
        // where the byte 0x00 (register a, read as an opcode) is STP.
        let mut program = Vec::new();
        program.extend_from_slice(&[ADD, R_IMM, A, 0]);
        for _ in 0..61 {
            program.extend_from_slice(&[MOV, R_IMM, C, 0x99]);
        }
        for _ in 0..2 {
            program.extend_from_slice(&[OUT, R, A]);
        }
        program.extend_from_slice(&[MOV, R_IMM]);
        assert_eq!(program.len(), 256);

        let cpu = run(&program);
        assert_eq!(cpu.registers.get_value(C), 0x99);
        assert_eq!(cpu.registers.get_value(B), R_IMM);
        assert_eq!(cpu.registers.ip(), 3);
    }

    #[test]
    #[should_panic(expected = "too big")]
    fn program_over_256_bytes_panics() {
        run(&[0u8; 257]);
    }

    #[test]
    #[should_panic(expected = "unknown instruction")]
    fn unknown_opcode_panics() {
        run(&[0xFE]);
    }

    #[test]
    #[should_panic(expected = "not implemented")]
    fn unimplemented_opcode_panics() {
        run(&[JMP, 1, 0]);
    }

    #[test]
    #[should_panic(expected = "unknown register")]
    fn unknown_register_panics() {
        run(&[MOV, R_IMM, 6, 0x42, STP]);
    }

    #[test]
    fn example_program_runs() {
        // the example program.bin: mov a, 0x10; mov b, 0x11; stp
        let cpu = run(&[MOV, R_IMM, A, 0x10, MOV, R_IMM, B, 0x11, STP]);
        assert_eq!(cpu.registers.get_value(A), 0x10);
        assert_eq!(cpu.registers.get_value(B), 0x11);
    }
}
