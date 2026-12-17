//! Behaviour tests for the zion machine, one group per section of SPEC.md.
//! Every test drives the machine through the public API only.

extern crate zion_vm;

use zion_vm::opcode::*;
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

/// A full 256-byte program: `start` at address 0, `end` ending at address 0xFF,
/// zeros in between.
fn full_program(start: &[u8], end: &[u8]) -> Vec<u8> {
    let mut program = vec![0u8; 256];
    program[..start.len()].copy_from_slice(start);
    program[256 - end.len()..].copy_from_slice(end);
    program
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
    let cpu = load(&[MOV_R_IMM, A, 0x42]);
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
    let cpu = run_halted(&[STP, MOV_R_IMM, A, 0x42]);
    assert_eq!(cpu.register(Reg::A), 0);
}

#[test]
fn halted_machine_is_a_fixed_point() {
    let mut cpu = run_halted(&[MOV_R_IMM, A, 1, STP]);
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
    let mut cpu = load(&[JMP, 0x00]);
    assert_eq!(cpu.run(5), Status::Running);
    assert_eq!(cpu.ip(), 0);
}

#[test]
fn run_takes_exactly_the_given_number_of_steps() {
    let mut cpu = load(&[INC, A, INC, A, INC, A, STP]);
    assert_eq!(cpu.run(2), Status::Running);
    assert_eq!(cpu.register(Reg::A), 2);
}

// ---------------------------------------------------------------------- MOV

#[test]
fn mov_register_immediate() {
    let cpu = run_halted(&[MOV_R_IMM, A, 0x42, STP]);
    assert_eq!(cpu.register(Reg::A), 0x42);
    assert_eq!(cpu.ip(), 4);
}

#[test]
fn mov_register_register() {
    let cpu = run_halted(&[MOV_R_IMM, A, 0x42, MOV_R_R, F, A, STP]);
    assert_eq!(cpu.register(Reg::F), 0x42);
    assert_eq!(cpu.register(Reg::A), 0x42);
}

#[test]
fn bytes_above_0x7f_load_correctly() {
    let cpu = run_halted(&[MOV_R_IMM, A, 0xFF, MOV_R_IMM, B, 0x80, STP]);
    assert_eq!(cpu.register(Reg::A), 0xFF);
    assert_eq!(cpu.register(Reg::B), 0x80);
}

#[test]
fn store_writes_where_the_pointer_points() {
    // b = 0x30; a = 0x42; mov [b], a
    let cpu = run_halted(&[MOV_R_IMM, B, 0x30, MOV_R_IMM, A, 0x42, MOV_IND_R, B, A, STP]);
    assert_eq!(cpu.data(0x30), 0x42);
    assert_eq!(cpu.register(Reg::B), 0x30, "the pointer itself is unchanged");
}

#[test]
fn load_reads_where_the_pointer_points() {
    // store 0x42 at 0x30 through b, then read it back through a different pointer, d
    let cpu = run_halted(&[
        MOV_R_IMM, B, 0x30,
        MOV_R_IMM, A, 0x42,
        MOV_IND_R, B, A,
        MOV_R_IMM, D, 0x30,
        MOV_R_IND, C, D,
        STP,
    ]);
    assert_eq!(cpu.register(Reg::C), 0x42);
}

#[test]
fn pointer_follows_register_changes() {
    // the same load reads two different addresses as the pointer moves
    let cpu = run_halted(&[
        MOV_R_IMM, B, 0x20,
        MOV_R_IMM, A, 0x11, MOV_IND_R, B, A,
        INC, B,
        MOV_R_IMM, A, 0x22, MOV_IND_R, B, A,
        MOV_R_IMM, B, 0x20,
        MOV_R_IND, C, B,
        INC, B,
        MOV_R_IND, D, B,
        STP,
    ]);
    assert_eq!(cpu.register(Reg::C), 0x11);
    assert_eq!(cpu.register(Reg::D), 0x22);
}

#[test]
fn pointer_can_reach_last_data_address() {
    let cpu = run_halted(&[
        MOV_R_IMM, B, 0xFF,
        MOV_R_IMM, A, 0x42,
        MOV_IND_R, B, A,
        MOV_R_IND, C, B,
        STP,
    ]);
    assert_eq!(cpu.data(0xFF), 0x42);
    assert_eq!(cpu.register(Reg::C), 0x42);
}

#[test]
fn load_reads_the_pointer_before_overwriting_it() {
    // data[0x10] = 7; a = 0x10; mov a, [a] → a = 7
    let cpu = run_halted(&[
        MOV_R_IMM, A, 0x10,
        MOV_R_IMM, B, 0x07,
        MOV_IND_R, A, B,
        MOV_R_IND, A, A,
        STP,
    ]);
    assert_eq!(cpu.register(Reg::A), 0x07);
}

#[test]
fn store_pointer_and_source_can_be_the_same_register() {
    // mov [a], a stores a's value at the address a holds
    let cpu = run_halted(&[MOV_R_IMM, A, 0x33, MOV_IND_R, A, A, STP]);
    assert_eq!(cpu.data(0x33), 0x33);
}

#[test]
fn mov_leaves_flags_unchanged() {
    // set both flags: 0xFF + 1 sets carry; dec 1 sets zero
    let cpu = run_halted(&[
        MOV_R_IMM, A, 0xFF, ADD_R_IMM, A, 1,
        MOV_R_IMM, B, 1, DEC, B,
        MOV_R_IMM, C, 0x42,
        MOV_R_IMM, D, 0x50,
        MOV_IND_R, D, C,
        MOV_R_IND, E, D,
        MOV_R_R, F, E,
        STP,
    ]);
    assert!(cpu.carry());
    assert!(cpu.zero());
}

// ---------------------------------------------------------------------- ADD

#[test]
fn add_register_register() {
    let cpu = run_halted(&[MOV_R_IMM, A, 2, MOV_R_IMM, B, 3, ADD_R_R, A, B, STP]);
    assert_eq!(cpu.register(Reg::A), 5);
    assert!(!cpu.carry());
}

#[test]
fn add_register_immediate() {
    let cpu = run_halted(&[MOV_R_IMM, A, 2, ADD_R_IMM, A, 40, STP]);
    assert_eq!(cpu.register(Reg::A), 42);
}

#[test]
fn add_register_to_itself() {
    // 0x81 + 0x81 = 0x102
    let cpu = run_halted(&[MOV_R_IMM, A, 0x81, ADD_R_R, A, A, STP]);
    assert_eq!(cpu.register(Reg::A), 0x02);
    assert!(cpu.carry());
}

#[test]
fn add_overflow_wraps_and_sets_carry() {
    let cpu = run_halted(&[MOV_R_IMM, A, 0xFF, ADD_R_IMM, A, 0xFF, STP]);
    assert_eq!(cpu.register(Reg::A), 0xFE);
    assert!(cpu.carry());
}

#[test]
fn add_without_overflow_clears_carry() {
    let cpu = run_halted(&[MOV_R_IMM, A, 0xFF, ADD_R_IMM, A, 1, ADD_R_IMM, A, 1, STP]);
    assert_eq!(cpu.register(Reg::A), 1);
    assert!(!cpu.carry());
}

#[test]
fn add_never_sets_zero() {
    // 0xFF + 1 = 0x00, but zero stays 0
    let cpu = run_halted(&[MOV_R_IMM, A, 0xFF, ADD_R_IMM, A, 1, STP]);
    assert_eq!(cpu.register(Reg::A), 0);
    assert!(!cpu.zero());
}

#[test]
fn add_never_clears_zero() {
    // dec 1 sets zero; a later add with a non-zero result leaves it set
    let cpu = run_halted(&[MOV_R_IMM, B, 1, DEC, B, ADD_R_IMM, A, 5, STP]);
    assert_eq!(cpu.register(Reg::A), 5);
    assert!(cpu.zero());
}

// ---------------------------------------------------------------------- ADC

#[test]
fn adc_adds_the_carry_in() {
    // 0xFF + 1 sets carry; then 1 + 1 + carry = 3
    let cpu = run_halted(&[
        MOV_R_IMM, A, 0xFF, ADD_R_IMM, A, 1,
        MOV_R_IMM, B, 1, ADC_R_IMM, B, 1,
        STP,
    ]);
    assert_eq!(cpu.register(Reg::B), 3);
    assert!(!cpu.carry());
}

#[test]
fn adc_without_carry_in_is_add() {
    let cpu = run_halted(&[MOV_R_IMM, A, 2, ADC_R_IMM, A, 3, STP]);
    assert_eq!(cpu.register(Reg::A), 5);
}

#[test]
fn adc_largest_sum_is_0x1ff() {
    // 0xFF + 0xFF + 1 = 0x1FF: result 0xFF, carry 1
    let cpu = run_halted(&[
        MOV_R_IMM, A, 0xFF, ADD_R_IMM, A, 1,
        MOV_R_IMM, B, 0xFF, ADC_R_IMM, B, 0xFF,
        STP,
    ]);
    assert_eq!(cpu.register(Reg::B), 0xFF);
    assert!(cpu.carry());
}

#[test]
fn adc_register_form_adds_the_carry_in() {
    // carry = 1; then 1 + 3 + carry = 5
    let cpu = run_halted(&[
        MOV_R_IMM, A, 0xFF, ADD_R_IMM, A, 1,
        MOV_R_IMM, B, 3,
        MOV_R_IMM, A, 1,
        ADC_R_R, A, B,
        STP,
    ]);
    assert_eq!(cpu.register(Reg::A), 5);
    assert!(!cpu.carry());
}

#[test]
fn adc_never_changes_zero() {
    let cpu = run_halted(&[MOV_R_IMM, A, 0xFF, ADC_R_IMM, A, 1, STP]);
    assert_eq!(cpu.register(Reg::A), 0);
    assert!(!cpu.zero());
}

#[test]
fn sixteen_bit_addition_with_adc() {
    // b:a = 0x01FF, d:c = 0x0001; b:a += d:c → 0x0200
    let cpu = run_halted(&[
        MOV_R_IMM, A, 0xFF, MOV_R_IMM, B, 0x01,
        MOV_R_IMM, C, 0x01, MOV_R_IMM, D, 0x00,
        ADD_R_R, A, C,
        ADC_R_R, B, D,
        STP,
    ]);
    assert_eq!((cpu.register(Reg::B), cpu.register(Reg::A)), (0x02, 0x00));
    assert!(!cpu.carry());
}

// ------------------------------------------------------------------ INC/DEC

#[test]
fn inc_adds_one_and_clears_zero() {
    let cpu = run_halted(&[MOV_R_IMM, B, 1, DEC, B, INC, A, STP]);
    assert_eq!(cpu.register(Reg::A), 1);
    assert!(!cpu.zero());
}

#[test]
fn inc_wraps_to_zero_and_sets_zero() {
    let cpu = run_halted(&[MOV_R_IMM, A, 0xFF, INC, A, STP]);
    assert_eq!(cpu.register(Reg::A), 0);
    assert!(cpu.zero());
}

#[test]
fn dec_to_zero_sets_zero() {
    let cpu = run_halted(&[MOV_R_IMM, A, 1, DEC, A, STP]);
    assert_eq!(cpu.register(Reg::A), 0);
    assert!(cpu.zero());
}

#[test]
fn dec_wraps_from_zero_to_0xff() {
    let cpu = run_halted(&[DEC, A, STP]);
    assert_eq!(cpu.register(Reg::A), 0xFF);
    assert!(!cpu.zero());
}

#[test]
fn inc_and_dec_never_change_carry() {
    // carry = 1, then inc/dec through zero
    let cpu = run_halted(&[
        MOV_R_IMM, A, 0xFF, ADD_R_IMM, A, 1,
        MOV_R_IMM, B, 0xFF, INC, B, DEC, B,
        STP,
    ]);
    assert!(cpu.carry());

    // carry = 0, then inc/dec through zero
    let cpu = run_halted(&[MOV_R_IMM, B, 0xFF, INC, B, DEC, B, STP]);
    assert!(!cpu.carry());
}

// ---------------------------------------------------------------- JMP / JNZ

#[test]
fn jmp_skips_to_target() {
    //  0: jmp 5
    //  2: mov a, 0x42   (skipped)
    //  5: stp
    let cpu = run_halted(&[JMP, 5, MOV_R_IMM, A, 0x42, STP]);
    assert_eq!(cpu.register(Reg::A), 0);
    assert_eq!(cpu.ip(), 6);
}

#[test]
fn jnz_jumps_when_zero_is_clear() {
    // zero starts at 0, so the jump is taken and the mov is skipped
    let cpu = run_halted(&[JNZ, 5, MOV_R_IMM, A, 0x42, STP]);
    assert_eq!(cpu.register(Reg::A), 0);
}

#[test]
fn jnz_falls_through_when_zero_is_set() {
    //  0: mov b, 1
    //  3: dec b          (zero = 1)
    //  5: jnz 10         (not taken)
    //  7: mov a, 0x42
    // 10: stp
    let cpu = run_halted(&[MOV_R_IMM, B, 1, DEC, B, JNZ, 10, MOV_R_IMM, A, 0x42, STP]);
    assert_eq!(cpu.register(Reg::A), 0x42);
}

#[test]
fn countdown_loop_runs_body_n_times() {
    //  0: mov b, 5
    //  3: add a, 2       ← loop
    //  6: dec b
    //  8: jnz 3
    // 10: stp
    let cpu = run_halted(&[MOV_R_IMM, B, 5, ADD_R_IMM, A, 2, DEC, B, JNZ, 3, STP]);
    assert_eq!(cpu.register(Reg::A), 10);
    assert_eq!(cpu.register(Reg::B), 0);
}

#[test]
fn jumps_leave_flags_unchanged() {
    //  0: mov a, 0xFF; 3: add a, 1   (carry = 1)
    //  6: mov b, 1;    9: dec b      (zero = 1)
    // 11: jmp 13
    // 13: stp
    let cpu = run_halted(&[
        MOV_R_IMM, A, 0xFF, ADD_R_IMM, A, 1,
        MOV_R_IMM, B, 1, DEC, B,
        JMP, 13,
        STP,
    ]);
    assert!(cpu.carry());
    assert!(cpu.zero());
}

/// Builds a program that adds two little-endian numbers of `len` bytes stored at
/// data 0x80 and 0xA0, writing the result over the first.
fn bignum_add_program(x: &[u8], y: &[u8]) -> Vec<u8> {
    assert_eq!(x.len(), y.len());
    let mut program = Vec::new();
    for (i, (&xi, &yi)) in x.iter().zip(y).enumerate() {
        program.extend_from_slice(&[MOV_R_IMM, A, xi, MOV_R_IMM, C, 0x80 + i as u8, MOV_IND_R, C, A]);
        program.extend_from_slice(&[MOV_R_IMM, A, yi, MOV_R_IMM, C, 0xA0 + i as u8, MOV_IND_R, C, A]);
    }
    program.extend_from_slice(&[
        MOV_R_IMM, C, 0x80,           // c = pointer to x (and result)
        MOV_R_IMM, D, 0xA0,           // d = pointer to y
        MOV_R_IMM, E, x.len() as u8,  // e = bytes left
        ADD_R_IMM, F, 0,              // clear carry: f + 0 never overflows
    ]);
    let loop_start = program.len() as u8;
    program.extend_from_slice(&[
        MOV_R_IND, A, C,
        MOV_R_IND, B, D,
        ADC_R_R, A, B,
        MOV_IND_R, C, A,
        INC, C,
        INC, D,
        DEC, E,
        JNZ, loop_start,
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
fn out_copies_a_register_to_the_output_port() {
    let cpu = run_halted(&[MOV_R_IMM, A, 0x42, OUT, A, STP]);
    assert_eq!(cpu.output(), 0x42);
}

#[test]
fn in_reads_the_input_port_which_is_always_zero() {
    let cpu = run_halted(&[MOV_R_IMM, A, 0x42, IN, A, STP]);
    assert_eq!(cpu.register(Reg::A), 0);
}

// ------------------------------------------------------------------- faults

#[test]
fn unknown_opcode_faults() {
    assert_faults(&[0xFE], 0, Fault::IllegalOpcode(0xFE));
}

#[test]
fn first_unassigned_opcode_faults() {
    assert_faults(&[MOV_R_IMM, A, 1, 0x0F, A, A], 1, Fault::IllegalOpcode(0x0F));
}

#[test]
fn version_1_opcodes_fault() {
    // v1 `mov a, 1` was 13 04 00 01; 0x13 is no longer an opcode
    assert_faults(&[0x13, 0x04, A, 1], 0, Fault::IllegalOpcode(0x13));
}

#[test]
fn illegal_register_faults() {
    assert_faults(&[MOV_R_IMM, 6, 0x42], 0, Fault::IllegalRegister(6));
    assert_faults(&[MOV_R_R, A, 0xFF], 0, Fault::IllegalRegister(0xFF));
    assert_faults(&[MOV_R_IND, A, 6], 0, Fault::IllegalRegister(6));
    assert_faults(&[MOV_IND_R, 7, A], 0, Fault::IllegalRegister(7));
    assert_faults(&[ADD_R_R, A, 6], 0, Fault::IllegalRegister(6));
    assert_faults(&[ADD_R_IMM, 6, 0], 0, Fault::IllegalRegister(6));
    assert_faults(&[ADC_R_R, 8, A], 0, Fault::IllegalRegister(8));
    assert_faults(&[ADC_R_IMM, 9, 0], 0, Fault::IllegalRegister(9));
    assert_faults(&[INC, 6], 0, Fault::IllegalRegister(6));
    assert_faults(&[DEC, 6], 0, Fault::IllegalRegister(6));
    assert_faults(&[IN, 6], 0, Fault::IllegalRegister(6));
    assert_faults(&[OUT, 6], 0, Fault::IllegalRegister(6));
}

#[test]
fn byte_operands_are_never_checked_as_registers() {
    let cpu = run_halted(&[MOV_R_IMM, A, 0xFF, ADD_R_IMM, B, 0xFF, ADC_R_IMM, C, 0xFF, STP]);
    assert_eq!(cpu.register(Reg::A), 0xFF);
}

#[test]
fn fault_leaves_earlier_work_intact() {
    let cpu = assert_faults(&[MOV_R_IMM, A, 0x42, MOV_R_IMM, 6, 1], 1, Fault::IllegalRegister(6));
    assert_eq!(cpu.register(Reg::A), 0x42);
    assert_eq!(cpu.ip(), 3, "ip points at the faulting instruction");
}

#[test]
fn first_operand_register_is_checked_first() {
    assert_faults(&[MOV_R_R, 7, 6], 0, Fault::IllegalRegister(7));
    assert_faults(&[MOV_IND_R, 7, 6], 0, Fault::IllegalRegister(7));
}

#[test]
fn opcode_is_checked_before_bounds() {
    assert_faults(&full_program(&[JMP, 0xFF], &[0xFE]), 1, Fault::IllegalOpcode(0xFE));
}

#[test]
fn instruction_crossing_end_of_code_faults() {
    // mov at 0xFE needs bytes 0xFE..=0x100
    let cpu = assert_faults(&full_program(&[JMP, 0xFE], &[MOV_R_IMM, A]), 1, Fault::CodeOutOfBounds);
    assert_eq!(cpu.ip(), 0xFE);
}

#[test]
fn bounds_are_checked_before_registers() {
    // the register byte at 0xFF is illegal, but the instruction needs a byte past it
    assert_faults(&full_program(&[JMP, 0xFE], &[MOV_R_R, 0xEE]), 1, Fault::CodeOutOfBounds);
    // a two-byte instruction in the last byte has no operand at all
    assert_faults(&full_program(&[JMP, 0xFF], &[INC]), 1, Fault::CodeOutOfBounds);
}

#[test]
fn running_off_the_end_of_code_faults() {
    // 128 two-byte instructions fill code memory exactly; then ip = 256
    let program: Vec<u8> = (0..128).flat_map(|_| vec![INC, A]).collect();
    let cpu = assert_faults(&program, 128, Fault::CodeOutOfBounds);
    assert_eq!(cpu.ip(), 256);
    assert_eq!(cpu.register(Reg::A), 128);
}

#[test]
fn stp_in_last_byte_halts_with_ip_256() {
    let cpu = run_halted(&full_program(&[JMP, 0xFF], &[STP]));
    assert_eq!(cpu.ip(), 256);
}

#[test]
fn jump_target_can_land_mid_instruction() {
    // jumping to 0x04 decodes the immediate byte there as a fresh instruction: 0x00 is STP
    let cpu = run_halted(&[JMP, 4, MOV_R_IMM, A, 0x00]);
    assert_eq!(cpu.ip(), 5);
}

// --------------------------------------------------------------- totality

/// SPEC.md §7: every possible first instruction either runs or faults without effect,
/// and never panics. Checks every opcode with every first operand byte and a spread of
/// second operand bytes.
#[test]
fn every_opcode_and_operand_is_defined() {
    for opcode in 0..=255u8 {
        for op1 in 0..=255u8 {
            for &op2 in &[0u8, 5, 6, 0xFF] {
                let mut cpu = load(&[opcode, op1, op2]);
                let before = snapshot(&cpu);
                match cpu.step() {
                    Status::Faulted(_) => assert_eq!(snapshot(&cpu), before),
                    Status::Running | Status::Halted => {}
                }
            }
        }
    }
}
