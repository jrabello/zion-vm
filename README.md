# zion-vm

A small virtual machine, written in Rust, for **zion**: a made-up 8-bit computer. Give it a
file of raw bytes (a machine-code program), and it runs the program and prints the machine's
final state.

Zion is designed to be **formally verifiable**: every program has exactly one defined outcome,
and a bad instruction stops the machine in a well-defined *fault* state instead of crashing
the VM. **[SPEC.md](SPEC.md)** is the single source of truth for the exact rules.

> **Status:** 10 instructions: `STP`, `MOV`, `ADD`, `ADC`, `INC`, `DEC`, `JMP`, `JNZ`, `IN`,
> `OUT`. That is enough for loops, pointers and addition of any width: zion is Turing
> complete, up to its 256 bytes of memory.

## Quick start

With [Rust](https://rustup.rs) installed, create a program that puts `0x10` in `a` and `0x11`
in `b`, then stops:

```bash
echo "13 04 00 10  13 04 01 11  00" | xxd -r -p > program.bin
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
| **Data memory** | A separate 256 bytes, starting as zeros. `@0x10` always means data memory. |
| **Flags** | `carry`, changed only by `ADD`/`ADC`; `zero`, changed only by `INC`/`DEC` |
| **I/O** | One-byte ports `in` (always `0x00` for now) and `out` |

The machine decodes and runs one instruction at a time until an `STP` runs or it faults.
Unused code memory is `0x00`, which is `STP`, so running off the end of a program stops it.
Programs that never stop are cut off after 10,000,000 instructions.

## Writing a program

There is no assembler yet, so programs are written as bytes:

```
opcode  type  operand 1  operand 2
```

`STP` is 1 byte (opcode only); `MOV`, `ADD` and `ADC` are 4; everything else is 3.

| Type | Name | Operands | Example |
| --- | --- | --- | --- |
| `0x00` | `R` | register | `dec b` |
| `0x01` | `IMM` | number | `jmp 0x04` |
| `0x02` | `MEM` | data address | `out @0x20` |
| `0x03` | `R_R` | register, register | `mov a, b` |
| `0x04` | `R_IMM` | register, number | `mov a, 0x10` |
| `0x05` | `R_MEM` | register, data address | `mov a, @0x20` |
| `0x06` | `MEM_R` | data address, register | `mov @0x20, a` |
| `0x07` | `R_IND` | register, pointer register | `mov a, @b` |
| `0x08` | `IND_R` | pointer register, register | `mov @b, a` |

Registers `a`–`f` are numbered `0x00`–`0x05`. `@b` means the data byte at the address held in
`b`.

### Example: a loop

This adds 5 + 4 + 3 + 2 + 1 and outputs the total:

```
addr  assembly      bytes
0x00  mov b, 5      13 04 01 05
0x04  add a, b      01 03 00 01    ← loop
0x08  dec b         06 00 01       zero = 1 when b reaches 0
0x0B  jnz 0x04      09 01 04
0x0E  out a         18 00 00
0x11  stp           00
```

```bash
echo "13 04 01 05  01 03 00 01  06 00 01  09 01 04  18 00 00  00" | xxd -r -p > sum.bin
```

```bash
cargo run -- sum.bin
```

The output shows `status: halted`, `a: Fh` (15) and `out: Fh`. For a pointer loop, see
`thirty_two_bit_addition_loop` in [tests/cpu.rs](tests/cpu.rs).

## Instructions

Flags not listed are unchanged. All arithmetic wraps at 8 bits. Exact rules are in
[SPEC.md §4–5](SPEC.md#4-decoding).

| Opcode | Instruction | Types | Effect | Flags |
| --- | --- | --- | --- | --- |
| `0x00` | `STP` | — | stop (`halted`) | — |
| `0x13` | `MOV dst, src` | `R_R` `R_IMM` `R_MEM` `MEM_R` `R_IND` `IND_R` | `dst = src` | — |
| `0x01` | `ADD dst, src` | `R_R` `R_IMM` `R_MEM` | `dst = dst + src` | carry |
| `0x1A` | `ADC dst, src` | `R_R` `R_IMM` `R_MEM` | `dst = dst + src + carry` | carry |
| `0x05` | `INC r` | `R` | `r = r + 1` | zero |
| `0x06` | `DEC r` | `R` | `r = r − 1` | zero |
| `0x07` | `JMP addr` | `IMM` | go to `addr` | — |
| `0x09` | `JNZ addr` | `IMM` | go to `addr` if zero is 0 | — |
| `0x17` | `IN dst` | `R` `MEM` | `dst = in` | — |
| `0x18` | `OUT src` | `R` `MEM` | `out = src` | — |

To add numbers wider than 8 bits, `add` the lowest bytes, then `adc` each higher byte. A loop
counter (`DEC`) never disturbs the carry. Other opcodes are reserved and fault
([SPEC.md §8](SPEC.md#8-reserved-opcodes)).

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

A faulting instruction has no effect. The possible faults are illegal opcode, illegal type for
the opcode, illegal register (above `0x05`), and an instruction running past the end of code
memory. When several apply, the first in [SPEC.md §4](SPEC.md#4-decoding) order is reported.

## Project layout

```
SPEC.md                  the authoritative definition of the machine
src/
├── main.rs              command line: read the program, run it, print the state
├── lib.rs               the library's public interface
└── zion/
    ├── cpu.rs           load, step, run, and executing each instruction
    ├── decode.rs        bytes to a valid instruction, or a fault
    ├── instruction.rs   opcodes, types, registers and decoded instructions
    ├── status.rs        status, faults and load errors
    ├── registers.rs     registers a–f and ip
    ├── cache.rs         code and data memory
    ├── flags.rs         zero and carry
    └── io.rs            the in/out ports
tests/
└── cpu.rs               tests grouped by SPEC.md section, including all 65,536 opcode/type pairs
```
