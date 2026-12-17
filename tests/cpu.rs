//! Behaviour tests for the zion machine, one group per section of SPEC.md.
//! Every test drives the machine through the public API only.

extern crate zion_vm;

use zion_vm::opcode::*;
use zion_vm::operand_type::*;
use zion_vm::{Cpu, Fault, LoadError, Reg, Status};

// register numbers, as encoded in instructions
const A: u8 = Reg::A as u8;
const B: u8 = Reg::B as u8;
const C: u8 = Reg::C as u8;
const D: u8 = Reg::D as u8;
const E: u8 = Reg::E as u8;
const F: u8 = Reg::F as u8;

const STEP_LIMIT: u64 = 10_000;

fn load(program: &[u8]) -> Cpu {
    Cpu::load(program).expect("program should load")
}

fn run(program: &[u8]) -> Cpu {
    let mut cpu = load(program);
    cpu.run(STEP_LIMIT);
    cpu
}

fn run_halted(program: &[u8]) -> Cpu {
    let cpu = run(program);
    assert_eq!(cpu.status(), Status::Halted);
    cpu
}

/// Everything observable about a machine except its status.
#[derive(Debug, PartialEq)]
struct Snapshot {
    registers: Vec<u8>,
    ip: u16,
    zero: bool,
    carry: bool,
    input: u8,
    output: u8,
    data: Vec<u8>,
}

fn snapshot(cpu: &Cpu) -> Snapshot {
    Snapshot {
        registers: Reg::ALL.iter().map(|&r| cpu.register(r)).collect(),
        ip: cpu.ip(),
        zero: cpu.zero(),
        carry: cpu.carry(),
        input: cpu.input(),
        output: cpu.output(),
        data: (0..=255u8).map(|addr| cpu.data(addr)).collect(),
    }
}

/// Runs `setup_steps` steps, then checks the next step faults with `fault`
/// and changes nothing but the status (SPEC.md §3, §6).
fn assert_faults(program: &[u8], setup_steps: u64, fault: Fault) -> Cpu {
    let mut cpu = load(program);
    for _ in 0..setup_steps {
        assert_eq!(cpu.step(), Status::Running, "setup step faulted early");
    }
    let before = snapshot(&cpu);
    assert_eq!(cpu.step(), Status::Faulted(fault));
    assert_eq!(snapshot(&cpu), before, "a fault must have no effect");
    cpu
}

// ---------------------------------------------------------------- §2 loading

#[test]
fn load_rejects_program_over_256_bytes() {
    assert_eq!(Cpu::load(&[0u8; 257]).err(), Some(LoadError::ProgramTooLarge(257)));
}

#[test]
fn load_accepts_exactly_256_bytes() {
    assert!(Cpu::load(&[0u8; 256]).is_ok());
}

#[test]
fn initial_state_is_all_zero_and_running() {
    let cpu = load(&[MOV, R_IMM, A, 0x42]);
    assert_eq!(cpu.status(), Status::Running);
    assert_eq!(
        snapshot(&cpu),
        Snapshot {
            registers: vec![0; 6],
            ip: 0,
            zero: false,
            carry: false,
            input: 0,
            output: 0,
            data: vec![0; 256],
        }
    );
}

// ------------------------------------------------- §3 step, run, final states

#[test]
fn stp_halts_and_advances_ip() {
    let cpu = run_halted(&[STP]);
    assert_eq!(cpu.ip(), 1);
}

#[test]
fn empty_program_halts_on_zeroed_code_memory() {
    let cpu = run_halted(&[]);
    assert_eq!(cpu.ip(), 1);
}

#[test]
fn nothing_after_stp_runs() {
    let cpu = run_halted(&[STP, MOV, R_IMM, A, 0x42]);
    assert_eq!(cpu.register(Reg::A), 0);
}

#[test]
fn halted_machine_is_a_fixed_point() {
    let mut cpu = run_halted(&[MOV, R_IMM, A, 1, STP]);
    let before = snapshot(&cpu);
    assert_eq!(cpu.step(), Status::Halted);
    assert_eq!(snapshot(&cpu), before);
}

#[test]
fn faulted_machine_is_a_fixed_point() {
    let mut cpu = assert_faults(&[0xFE], 0, Fault::IllegalOpcode(0xFE));
    let before = snapshot(&cpu);
    assert_eq!(cpu.step(), Status::Faulted(Fault::IllegalOpcode(0xFE)));
    assert_eq!(snapshot(&cpu), before);
}

#[test]
fn run_stops_at_step_limit_and_stays_running() {
    // loop: jmp loop
    let mut cpu = load(&[JMP, IMM, 0x00]);
    assert_eq!(cpu.run(5), Status::Running);
    assert_eq!(cpu.ip(), 0);
}

#[test]
fn run_takes_exactly_the_given_number_of_steps() {
    let mut cpu = load(&[INC, R, A, INC, R, A, INC, R, A, STP]);
    assert_eq!(cpu.run(2), Status::Running);
    assert_eq!(cpu.register(Reg::A), 2);
}

// ---------------------------------------------------------------------- MOV

#[test]
fn mov_register_immediate() {
    let cpu = run_halted(&[MOV, R_IMM, A, 0x42, STP]);
    assert_eq!(cpu.register(Reg::A), 0x42);
    assert_eq!(cpu.ip(), 5);
}

#[test]
fn mov_register_register() {
    let cpu = run_halted(&[MOV, R_IMM, A, 0x42, MOV, R_R, F, A, STP]);
    assert_eq!(cpu.register(Reg::F), 0x42);
    assert_eq!(cpu.register(Reg::A), 0x42);
}

#[test]
fn mov_through_direct_memory() {
    let cpu = run_halted(&[
        MOV, R_IMM, A, 0x42,
        MOV, MEM_R, 0x10, A,
        MOV, R_MEM, B, 0x10,
        STP,
    ]);
    assert_eq!(cpu.data(0x10), 0x42);
    assert_eq!(cpu.register(Reg::B), 0x42);
}

#[test]
fn last_data_address_is_usable() {
    let cpu = run_halted(&[MOV, R_IMM, A, 0x42, MOV, MEM_R, 0xFF, A, MOV, R_MEM, B, 0xFF, STP]);
    assert_eq!(cpu.register(Reg::B), 0x42);
}

#[test]
fn bytes_above_0x7f_load_correctly() {
    let cpu = run_halted(&[MOV, R_IMM, A, 0xFF, MOV, R_IMM, B, 0x80, STP]);
    assert_eq!(cpu.register(Reg::A), 0xFF);
    assert_eq!(cpu.register(Reg::B), 0x80);
}

#[test]
fn mov_indirect_store_writes_where_the_pointer_points() {
    // b = 0x30; a = 0x42; data[b] = a
    let cpu = run_halted(&[MOV, R_IMM, B, 0x30, MOV, R_IMM, A, 0x42, MOV, IND_R, B, A, STP]);
    assert_eq!(cpu.data(0x30), 0x42);
    assert_eq!(cpu.register(Reg::B), 0x30, "the pointer itself is unchanged");
}

#[test]
fn mov_indirect_load_reads_where_the_pointer_points() {
    // data[0x30] = 0x42; b = 0x30; c = data[b]
    let cpu = run_halted(&[
        MOV, R_IMM, A, 0x42,
        MOV, MEM_R, 0x30, A,
        MOV, R_IMM, B, 0x30,
        MOV, R_IND, C, B,
        STP,
    ]);
    assert_eq!(cpu.register(Reg::C), 0x42);
}

#[test]
fn indirect_pointer_follows_register_changes() {
    // the same instruction reads two different addresses as the pointer moves
    let cpu = run_halted(&[
        MOV, R_IMM, A, 0x11, MOV, MEM_R, 0x20, A,
        MOV, R_IMM, A, 0x22, MOV, MEM_R, 0x21, A,
        MOV, R_IMM, B, 0x20,
        MOV, R_IND, C, B,
        INC, R, B,
        MOV, R_IND, D, B,
        STP,
    ]);
    assert_eq!(cpu.register(Reg::C), 0x11);
    assert_eq!(cpu.register(Reg::D), 0x22);
}

#[test]
fn indirect_pointer_can_reach_last_address() {
    let cpu = run_halted(&[MOV, R_IMM, B, 0xFF, MOV, R_IMM, A, 0x42, MOV, IND_R, B, A, STP]);
    assert_eq!(cpu.data(0xFF), 0x42);
}

#[test]
fn mov_leaves_flags_unchanged() {
    // set both flags: 0xFF + 1 sets carry; dec 1 sets zero
    let cpu = run_halted(&[
        MOV, R_IMM, A, 0xFF, ADD, R_IMM, A, 1,
        MOV, R_IMM, B, 1, DEC, R, B,
        MOV, R_IMM, C, 0x42,
        STP,
    ]);
    assert!(cpu.carry());
    assert!(cpu.zero());
}

// ---------------------------------------------------------------------- ADD

#[test]
fn add_register_register() {
    let cpu = run_halted(&[MOV, R_IMM, A, 2, MOV, R_IMM, B, 3, ADD, R_R, A, B, STP]);
    assert_eq!(cpu.register(Reg::A), 5);
    assert!(!cpu.carry());
}

#[test]
fn add_register_immediate() {
    let cpu = run_halted(&[MOV, R_IMM, A, 2, ADD, R_IMM, A, 40, STP]);
    assert_eq!(cpu.register(Reg::A), 42);
}

#[test]
fn add_register_memory() {
    let cpu = run_halted(&[
        MOV, R_IMM, B, 40,
        MOV, MEM_R, 0x20, B,
        MOV, R_IMM, A, 2,
        ADD, R_MEM, A, 0x20,
        STP,
    ]);
    assert_eq!(cpu.register(Reg::A), 42);
}

#[test]
fn add_overflow_wraps_and_sets_carry() {
    let cpu = run_halted(&[MOV, R_IMM, A, 0xFF, ADD, R_IMM, A, 0xFF, STP]);
    assert_eq!(cpu.register(Reg::A), 0xFE);
    assert!(cpu.carry());
}

#[test]
fn add_without_overflow_clears_carry() {
    let cpu = run_halted(&[MOV, R_IMM, A, 0xFF, ADD, R_IMM, A, 1, ADD, R_IMM, A, 1, STP]);
    assert_eq!(cpu.register(Reg::A), 1);
    assert!(!cpu.carry());
}

#[test]
fn add_never_sets_zero() {
    // 0xFF + 1 = 0x00, but zero stays 0
    let cpu = run_halted(&[MOV, R_IMM, A, 0xFF, ADD, R_IMM, A, 1, STP]);
    assert_eq!(cpu.register(Reg::A), 0);
    assert!(!cpu.zero());
}

#[test]
fn add_never_clears_zero() {
    // dec 1 sets zero; a later add with a non-zero result leaves it set
    let cpu = run_halted(&[MOV, R_IMM, B, 1, DEC, R, B, ADD, R_IMM, A, 5, STP]);
    assert_eq!(cpu.register(Reg::A), 5);
    assert!(cpu.zero());
}

// ---------------------------------------------------------------------- ADC

#[test]
fn adc_adds_the_carry_in() {
    // 0xFF + 1 sets carry; then 1 + 1 + carry = 3
    let cpu = run_halted(&[
        MOV, R_IMM, A, 0xFF, ADD, R_IMM, A, 1,
        MOV, R_IMM, B, 1, ADC, R_IMM, B, 1,
        STP,
    ]);
    assert_eq!(cpu.register(Reg::B), 3);
    assert!(!cpu.carry());
}

#[test]
fn adc_without_carry_in_is_add() {
    let cpu = run_halted(&[MOV, R_IMM, A, 2, ADC, R_IMM, A, 3, STP]);
    assert_eq!(cpu.register(Reg::A), 5);
}

#[test]
fn adc_largest_sum_is_0x1ff() {
    // 0xFF + 0xFF + 1 = 0x1FF: result 0xFF, carry 1
    let cpu = run_halted(&[
        MOV, R_IMM, A, 0xFF, ADD, R_IMM, A, 1,
        MOV, R_IMM, B, 0xFF, ADC, R_IMM, B, 0xFF,
        STP,
    ]);
    assert_eq!(cpu.register(Reg::B), 0xFF);
    assert!(cpu.carry());
}

#[test]
fn adc_register_and_memory_forms() {
    let cpu = run_halted(&[
        MOV, R_IMM, B, 3, MOV, MEM_R, 0x40, B,
        MOV, R_IMM, A, 1,
        ADC, R_R, A, B,
        ADC, R_MEM, A, 0x40,
        STP,
    ]);
    assert_eq!(cpu.register(Reg::A), 7);
}

#[test]
fn adc_never_changes_zero() {
    let cpu = run_halted(&[MOV, R_IMM, A, 0xFF, ADC, R_IMM, A, 1, STP]);
    assert_eq!(cpu.register(Reg::A), 0);
    assert!(!cpu.zero());
}

#[test]
fn sixteen_bit_addition_with_adc() {
    // b:a = 0x01FF, d:c = 0x0001; b:a += d:c → 0x0200
    let cpu = run_halted(&[
        MOV, R_IMM, A, 0xFF, MOV, R_IMM, B, 0x01,
        MOV, R_IMM, C, 0x01, MOV, R_IMM, D, 0x00,
        ADD, R_R, A, C,
        ADC, R_R, B, D,
        STP,
    ]);
    assert_eq!((cpu.register(Reg::B), cpu.register(Reg::A)), (0x02, 0x00));
    assert!(!cpu.carry());
}

// ------------------------------------------------------------------ INC/DEC

#[test]
fn inc_adds_one_and_clears_zero() {
    let cpu = run_halted(&[MOV, R_IMM, B, 1, DEC, R, B, INC, R, A, STP]);
    assert_eq!(cpu.register(Reg::A), 1);
    assert!(!cpu.zero());
}

#[test]
fn inc_wraps_to_zero_and_sets_zero() {
    let cpu = run_halted(&[MOV, R_IMM, A, 0xFF, INC, R, A, STP]);
    assert_eq!(cpu.register(Reg::A), 0);
    assert!(cpu.zero());
}

#[test]
fn dec_to_zero_sets_zero() {
    let cpu = run_halted(&[MOV, R_IMM, A, 1, DEC, R, A, STP]);
    assert_eq!(cpu.register(Reg::A), 0);
    assert!(cpu.zero());
}

#[test]
fn dec_wraps_from_zero_to_0xff() {
    let cpu = run_halted(&[DEC, R, A, STP]);
    assert_eq!(cpu.register(Reg::A), 0xFF);
    assert!(!cpu.zero());
}

#[test]
fn inc_and_dec_never_change_carry() {
    // carry = 1, then inc/dec through zero
    let cpu = run_halted(&[
        MOV, R_IMM, A, 0xFF, ADD, R_IMM, A, 1,
        MOV, R_IMM, B, 0xFF, INC, R, B, DEC, R, B,
        STP,
    ]);
    assert!(cpu.carry());

    // carry = 0, then inc/dec through zero
    let cpu = run_halted(&[MOV, R_IMM, B, 0xFF, INC, R, B, DEC, R, B, STP]);
    assert!(!cpu.carry());
}

// ---------------------------------------------------------------- JMP / JNZ

#[test]
fn jmp_skips_to_target() {
    //  0: jmp 7
    //  3: mov a, 0x42   (skipped)
    //  7: stp
    let cpu = run_halted(&[JMP, IMM, 7, MOV, R_IMM, A, 0x42, STP]);
    assert_eq!(cpu.register(Reg::A), 0);
    assert_eq!(cpu.ip(), 8);
}

#[test]
fn jnz_jumps_when_zero_is_clear() {
    // zero starts at 0, so the jump is taken and the mov is skipped
    let cpu = run_halted(&[JNZ, IMM, 7, MOV, R_IMM, A, 0x42, STP]);
    assert_eq!(cpu.register(Reg::A), 0);
}

#[test]
fn jnz_falls_through_when_zero_is_set() {
    //  0: mov b, 1
    //  4: dec b          (zero = 1)
    //  7: jnz 14         (not taken)
    // 10: mov a, 0x42
    // 14: stp
    let cpu = run_halted(&[MOV, R_IMM, B, 1, DEC, R, B, JNZ, IMM, 14, MOV, R_IMM, A, 0x42, STP]);
    assert_eq!(cpu.register(Reg::A), 0x42);
}

#[test]
fn countdown_loop_runs_body_n_times() {
    //  0: mov b, 5
    //  4: add a, 2       ← loop
    //  8: dec b
    // 11: jnz 4
    // 14: stp
    let cpu = run_halted(&[MOV, R_IMM, B, 5, ADD, R_IMM, A, 2, DEC, R, B, JNZ, IMM, 4, STP]);
    assert_eq!(cpu.register(Reg::A), 10);
    assert_eq!(cpu.register(Reg::B), 0);
}

#[test]
fn jumps_leave_flags_unchanged() {
    let cpu = run_halted(&[
        MOV, R_IMM, A, 0xFF, ADD, R_IMM, A, 1,  // carry = 1
        MOV, R_IMM, B, 1, DEC, R, B,            // zero = 1
        JMP, IMM, 18,
        STP,
    ]);
    assert!(cpu.carry());
    assert!(cpu.zero());
}

/// Builds a program that adds two little-endian numbers of `len` bytes stored at
/// data 0x80 and 0xA0, writing the result over the first (the loop from SPEC.md).
fn bignum_add_program(x: &[u8], y: &[u8]) -> Vec<u8> {
    assert_eq!(x.len(), y.len());
    let mut program = Vec::new();
    for (i, (&xi, &yi)) in x.iter().zip(y).enumerate() {
        program.extend_from_slice(&[MOV, R_IMM, A, xi, MOV, MEM_R, 0x80 + i as u8, A]);
        program.extend_from_slice(&[MOV, R_IMM, A, yi, MOV, MEM_R, 0xA0 + i as u8, A]);
    }
    program.extend_from_slice(&[
        MOV, R_IMM, C, 0x80,         // c = pointer to x (and result)
        MOV, R_IMM, D, 0xA0,         // d = pointer to y
        MOV, R_IMM, E, x.len() as u8, // e = bytes left
        ADD, R_IMM, F, 0,            // clear carry: f + 0 never overflows
    ]);
    let loop_start = program.len() as u8;
    program.extend_from_slice(&[
        MOV, R_IND, A, C,
        MOV, R_IND, B, D,
        ADC, R_R, A, B,
        MOV, IND_R, C, A,
        INC, R, C,
        INC, R, D,
        DEC, R, E,
        JNZ, IMM, loop_start,
        STP,
    ]);
    program
}

#[test]
fn thirty_two_bit_addition_loop() {
    // 0x12345678 + 0x11111111 = 0x23456789 (bytes lowest first)
    let cpu = run_halted(&bignum_add_program(&[0x78, 0x56, 0x34, 0x12], &[0x11, 0x11, 0x11, 0x11]));
    let result: Vec<u8> = (0x80..0x84).map(|a| cpu.data(a)).collect();
    assert_eq!(result, vec![0x89, 0x67, 0x45, 0x23]);
    assert!(!cpu.carry());
}

#[test]
fn thirty_two_bit_addition_carries_through_every_byte() {
    // 0xFFFFFFFF + 1 = 0x1_00000000: all bytes 0, carry out 1
    let cpu = run_halted(&bignum_add_program(&[0xFF; 4], &[0x01, 0, 0, 0]));
    let result: Vec<u8> = (0x80..0x84).map(|a| cpu.data(a)).collect();
    assert_eq!(result, vec![0, 0, 0, 0]);
    assert!(cpu.carry());
}

// ------------------------------------------------------------------- IN/OUT

#[test]
fn out_from_register_and_memory() {
    let cpu = run_halted(&[MOV, R_IMM, A, 0x42, OUT, R, A, STP]);
    assert_eq!(cpu.output(), 0x42);

    let cpu = run_halted(&[MOV, R_IMM, A, 0x24, MOV, MEM_R, 0x30, A, OUT, MEM, 0x30, STP]);
    assert_eq!(cpu.output(), 0x24);
}

#[test]
fn in_reads_the_input_port_which_is_always_zero() {
    let cpu = run_halted(&[MOV, R_IMM, A, 0x42, IN, R, A, STP]);
    assert_eq!(cpu.register(Reg::A), 0);

    let cpu = run_halted(&[MOV, R_IMM, A, 0x42, MOV, MEM_R, 0x30, A, IN, MEM, 0x30, STP]);
    assert_eq!(cpu.data(0x30), 0);
}

// ------------------------------------------------------------------- faults

#[test]
fn unknown_opcode_faults() {
    assert_faults(&[0xFE], 0, Fault::IllegalOpcode(0xFE));
}

#[test]
fn reserved_opcode_faults() {
    // 0x02 is reserved for SUB
    assert_faults(&[MOV, R_IMM, A, 1, 0x02, R_R, A, A], 1, Fault::IllegalOpcode(0x02));
}

#[test]
fn illegal_type_faults() {
    assert_faults(&[MOV, R, A, 0], 0, Fault::IllegalType(MOV, R));
    assert_faults(&[MOV, 0x09, A, 0], 0, Fault::IllegalType(MOV, 0x09));
    assert_faults(&[ADD, R_IND, A, B], 0, Fault::IllegalType(ADD, R_IND));
    assert_faults(&[ADC, MEM_R, 0, A], 0, Fault::IllegalType(ADC, MEM_R));
    assert_faults(&[INC, R_R, A], 0, Fault::IllegalType(INC, R_R));
    assert_faults(&[DEC, MEM, 0x10], 0, Fault::IllegalType(DEC, MEM));
    assert_faults(&[JMP, R, A], 0, Fault::IllegalType(JMP, R));
    assert_faults(&[JNZ, MEM, 0], 0, Fault::IllegalType(JNZ, MEM));
    assert_faults(&[IN, IMM, 0], 0, Fault::IllegalType(IN, IMM));
    assert_faults(&[OUT, R_R, A], 0, Fault::IllegalType(OUT, R_R));
}

#[test]
fn illegal_register_faults() {
    assert_faults(&[MOV, R_IMM, 6, 0x42], 0, Fault::IllegalRegister(6));
    assert_faults(&[MOV, R_R, A, 0xFF], 0, Fault::IllegalRegister(0xFF));
    assert_faults(&[MOV, IND_R, 7, A], 0, Fault::IllegalRegister(7));
    assert_faults(&[MOV, R_IND, A, 6], 0, Fault::IllegalRegister(6));
    assert_faults(&[INC, R, 6], 0, Fault::IllegalRegister(6));
    assert_faults(&[OUT, R, 6], 0, Fault::IllegalRegister(6));
}

#[test]
fn fault_leaves_earlier_work_intact() {
    let cpu = assert_faults(&[MOV, R_IMM, A, 0x42, MOV, R_IMM, 6, 1], 1, Fault::IllegalRegister(6));
    assert_eq!(cpu.register(Reg::A), 0x42);
    assert_eq!(cpu.ip(), 4, "ip points at the faulting instruction");
}

#[test]
fn type_is_checked_before_registers() {
    assert_faults(&[MOV, 0x09, 6, 6], 0, Fault::IllegalType(MOV, 0x09));
}

#[test]
fn first_operand_register_is_checked_first() {
    assert_faults(&[MOV, R_R, 7, 6], 0, Fault::IllegalRegister(7));
}

#[test]
fn opcode_is_checked_before_bounds() {
    let mut program = [0u8; 256];
    program[0] = JMP;
    program[1] = IMM;
    program[2] = 0xFF;
    program[0xFF] = 0xFE;
    assert_faults(&program, 1, Fault::IllegalOpcode(0xFE));
}

#[test]
fn instruction_crossing_end_of_code_faults() {
    // mov at 0xFE needs bytes 0xFE..=0x101
    let mut program = [0u8; 256];
    program[0..3].copy_from_slice(&[JMP, IMM, 0xFE]);
    program[0xFE] = MOV;
    program[0xFF] = R_IMM;
    let cpu = assert_faults(&program, 1, Fault::CodeOutOfBounds);
    assert_eq!(cpu.ip(), 0xFE);
}

#[test]
fn bounds_are_checked_before_type() {
    // jmp at 0xFE needs 3 bytes; the type byte at 0xFF is illegal, but bounds fail first
    let mut program = [0u8; 256];
    program[0..3].copy_from_slice(&[JMP, IMM, 0xFE]);
    program[0xFE] = JMP;
    program[0xFF] = 0xEE;
    assert_faults(&program, 1, Fault::CodeOutOfBounds);
}

#[test]
fn running_off_the_end_of_code_faults() {
    // 64 four-byte instructions fill code memory exactly; then ip = 256
    let program: Vec<u8> = (0..64).flat_map(|_| vec![MOV, R_IMM, A, 1]).collect();
    let cpu = assert_faults(&program, 64, Fault::CodeOutOfBounds);
    assert_eq!(cpu.ip(), 256);
}

#[test]
fn stp_in_last_byte_halts_with_ip_256() {
    let mut program = [0u8; 256];
    program[0..3].copy_from_slice(&[JMP, IMM, 0xFF]);
    program[0xFF] = STP;
    let cpu = run_halted(&program);
    assert_eq!(cpu.ip(), 256);
}

#[test]
fn jump_target_can_land_mid_instruction() {
    // jumping to 0x05 decodes the bytes there as a fresh instruction: 0x00 is STP
    let cpu = run_halted(&[JMP, IMM, 5, MOV, R_IMM, A, 0x00]);
    assert_eq!(cpu.ip(), 6);
}

// --------------------------------------------------------------- totality

/// SPEC.md §7: every possible first instruction either runs or faults without effect,
/// and never panics. Checks all 65,536 opcode/type pairs with a spread of operands.
#[test]
fn every_opcode_and_type_is_defined() {
    for opcode in 0..=255u8 {
        for type_ in 0..=255u8 {
            for &(op1, op2) in &[(0u8, 0u8), (5, 0xFF), (6, 0), (0, 6), (0xFF, 0xFF)] {
                let mut cpu = load(&[opcode, type_, op1, op2]);
                let before = snapshot(&cpu);
                match cpu.step() {
                    Status::Faulted(_) => assert_eq!(snapshot(&cpu), before),
                    Status::Running | Status::Halted => {}
                }
            }
        }
    }
}
