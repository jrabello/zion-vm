# Zion — An 8-bit virtual machine in Rust

![Pixel art of Zion’s processor between separate code and data memory banks in a canyon at sunset](img/zion-vm.jpg)

A small virtual machine, written in Rust, for **zion**: a made-up 8-bit computer. Give it a
file of raw bytes (a machine-code program), and it runs the program and prints the machine's
final state.

Zion is designed to be **formally verifiable**: every program has exactly one defined outcome,
and a bad instruction stops the machine in a well-defined *fault* state instead of crashing
the VM. **[SPEC.md](SPEC.md)** is the single source of truth for the exact rules.

> **Status:** version 2 of the [spec](SPEC.md): 10 instructions (`STP`, `MOV`, `ADD`, `ADC`,
> `INC`, `DEC`, `JMP`, `JNZ`, `IN`, `OUT`) in 15 opcodes. That is enough for loops, pointers and addition of any width: zion is Turing
> complete, up to its 256 bytes of memory.

## Quick start

With [Rust](https://rustup.rs) installed, create a program that puts `0x10` in `a` and `0x11`
in `b`, then stops:

```bash
echo "02 00 10  02 01 11  00" | xxd -r -p > program.bin
```

Run it (it defaults to `program.bin`; pass a path to run another file):

```bash
cargo run -- program.bin
```

Run the tests:

```bash
cargo test
```

## The machine

Everything is 8 bits wide: every register, memory cell and address holds `0x00` to `0xFF`.

| Part | What it is |
| --- | --- |
| **Registers** | `a` to `f`, plus `ip`, the address of the next instruction |
| **Code memory** | 256 bytes holding the program, loaded at `0x00`. Read-only. |
| **Data memory** | A separate 256 bytes, starting as zeros, reached only through a pointer register |
| **Flags** | `carry`, changed only by `ADD`/`ADC`; `zero`, changed only by `INC`/`DEC` |
| **I/O** | One-byte ports `in` (always `0x00` for now) and `out` |

The machine decodes and runs one instruction at a time until an `STP` runs or it faults.
Unused code memory is `0x00`, which is `STP`, so running off the end of a program stops it.
Programs that never stop are cut off after 10,000,000 instructions.

## Writing a program

There is no assembler yet, so programs are written as bytes: an opcode, then one byte per
operand. The opcode alone says how many operands follow and what each one is, so every
form of an instruction has its own opcode. Registers `a`–`f` are numbered `0x00`–`0x05`.

Zion is **load-store**, like RISC-V and ARM: arithmetic works only on registers and numbers,
and data memory is reached only by the two `mov` forms with a pointer register. `[b]` means
the data byte at the address held in `b`. To use a fixed address, put it in a register
first.

### Example: a loop

This adds 5 + 4 + 3 + 2 + 1 and outputs the total:

```
addr  assembly      bytes
0x00  mov b, 5      02 01 05
0x03  add a, b      05 00 01    ← loop
0x06  dec b         0A 01       zero = 1 when b reaches 0
0x08  jnz 0x03      0C 03
0x0A  out a         0E 00
0x0C  stp           00
```

```bash
echo "02 01 05  05 00 01  0A 01  0C 03  0E 00  00" | xxd -r -p > sum.bin
```

```bash
cargo run -- sum.bin
```

The output shows `status: halted`, `a: Fh` (15) and `out: Fh`. For a pointer loop, see
`thirty_two_bit_addition_loop` in [tests/cpu.rs](tests/cpu.rs).

## Instructions

Flags not listed are unchanged. All arithmetic wraps at 8 bits. Exact rules are in
[SPEC.md §4–5](SPEC.md#4-decoding).

| Opcode | Instruction | Bytes | Effect | Flags |
| --- | --- | --- | --- | --- |
| `0x00` | `stp` | 1 | stop (`halted`) | — |
| `0x01` | `mov dst, src` | 3 | `dst = src` | — |
| `0x02` | `mov dst, imm` | 3 | `dst = imm` | — |
| `0x03` | `mov dst, [ptr]` | 3 | load: `dst = data[ptr]` | — |
| `0x04` | `mov [ptr], src` | 3 | store: `data[ptr] = src` | — |
| `0x05` | `add dst, src` | 3 | `dst = dst + src` | carry |
| `0x06` | `add dst, imm` | 3 | `dst = dst + imm` | carry |
| `0x07` | `adc dst, src` | 3 | `dst = dst + src + carry` | carry |
| `0x08` | `adc dst, imm` | 3 | `dst = dst + imm + carry` | carry |
| `0x09` | `inc reg` | 2 | `reg = reg + 1` | zero |
| `0x0A` | `dec reg` | 2 | `reg = reg − 1` | zero |
| `0x0B` | `jmp target` | 2 | go to `target` | — |
| `0x0C` | `jnz target` | 2 | go to `target` if zero is 0 | — |
| `0x0D` | `in dst` | 2 | `dst = in` | — |
| `0x0E` | `out src` | 2 | `out = src` | — |

The operand names say what each byte is for:

| Name | Byte is | Used as |
| --- | --- | --- |
| `dst` | register number | where the result goes |
| `src` | register number | where a value is read from |
| `reg` | register number | read, then written back (`inc`/`dec`) |
| `ptr` | register number | a pointer: `[ptr]` is the data byte at the address held in `ptr` |
| `imm` | any byte | the value itself ("immediate") |
| `target` | any byte | the code address to jump to |

To add numbers wider than 8 bits, `add` the lowest bytes, then `adc` each higher byte. A loop
counter (`DEC`) never disturbs the carry. Every other opcode faults; the instructions
planned for later are in [SPEC.md §8](SPEC.md#8-planned-instructions).

## Output and exit codes

When the machine stops, the VM prints its status, registers (hex and binary), flags, ports
and both memories. After `STP`, `ip` is just past it; after a fault, `ip` points at the
faulting instruction.

| Exit code | Meaning |
| --- | --- |
| `0` | Halted with `STP` |
| `1` | The file couldn't be read or is over 256 bytes; nothing ran |
| `2` | Faulted |
| `3` | Still running after 10,000,000 instructions |

A faulting instruction has no effect. The possible faults are illegal opcode, illegal register
(above `0x05`), and an instruction running past the end of code memory. When several apply, the first in [SPEC.md §4](SPEC.md#4-decoding) order is reported.

## Project layout

```
SPEC.md                  the authoritative definition of the machine
src/
├── main.rs              command line: read the program, run it, print the state
├── lib.rs               the library's public interface
└── zion/
    ├── cpu.rs           load, step, run, and executing each instruction
    ├── decode.rs        bytes to a valid instruction, or a fault
    ├── instruction.rs   opcodes, registers and decoded instructions
    ├── status.rs        status, faults and load errors
    ├── registers.rs     registers a–f and ip
    ├── cache.rs         code and data memory
    ├── flags.rs         zero and carry
    └── io.rs            the in/out ports
tests/
└── cpu.rs               tests grouped by SPEC.md section, including every opcode with every first operand
```
