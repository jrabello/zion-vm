# zion-vm

zion-vm is a small virtual machine, written in Rust, for **zion**: a made-up 8-bit computer.
You give it a file of raw bytes (a machine-code program), it runs the program one instruction
at a time, and when the program stops it prints the machine's final state.

It is a learning project: small enough to read in one sitting, and a good way to see how a
CPU fetches, decodes and executes instructions.

> **Status:** 5 of the 26 planned instructions work (`STP`, `MOV`, `ADD`, `IN`, `OUT`).
> There are no jumps yet, so programs run straight through from top to bottom.
> See [What doesn't work yet](#what-doesnt-work-yet).

-----------------

## Contents

- [Quick start](#quick-start)
- [How the machine works](#how-the-machine-works)
- [Writing a program](#writing-a-program)
- [Instruction reference](#instruction-reference)
- [Reading the output](#reading-the-output)
- [What doesn't work yet](#what-doesnt-work-yet)
- [Errors](#errors)
- [Project layout](#project-layout)

## Quick start

You need Rust. If `cargo --version` doesn't work, install it with
[rustup](https://rustup.rs):

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

Create a program. This one puts `0x10` in register `a`, `0x11` in register `b`, and stops:

```bash
echo "13 04 00 10  13 04 01 11  00" | xxd -r -p > program.bin
```

Run it:

```bash
cargo run
```

Run any other program file by passing its path:

```bash
cargo run -- path/to/other.bin
```

Run the tests:

```bash
cargo test
```

`program.bin` is in `.gitignore`, so it is never committed: each person makes their own.

## How the machine works

Everything in zion is 8 bits wide: every register, every memory cell and every address holds
a number from `0x00` to `0xFF` (0 to 255).

| Part | What it is |
| --- | --- |
| **Registers** | Six general-purpose registers, `a` to `f`, plus `ip` (the instruction pointer: the address of the next instruction). Programs can't read or write `ip` directly. |
| **Code memory** | 256 bytes that hold the program. Your file is copied here starting at address `0x00`. |
| **Data memory** | A separate 256 bytes for the program's data. It starts as all zeros. |
| **Flags** | `zero` and `carry`. Only `ADD` changes them (see [ADD](#add--0x01)). |
| **I/O** | An input port `in` and an output port `out`, one byte each. |

Code and data are separate memories (a "Harvard" design), so address `0x10` in code memory
and address `0x10` in data memory are different bytes. Instructions that touch memory
(`@0x10` below) always mean **data** memory. In the source code both memories live in a
struct called `Cache`; it is plain memory, not a cache.

### The run loop

1. Start with `ip = 0x00`.
2. **Fetch** the byte at `ip` in code memory: that's the opcode.
3. **Decode**: read the instruction's other bytes and move `ip` past the whole instruction.
4. **Execute** it.
5. Repeat until an `STP` instruction runs, then print the machine state.

Two consequences worth knowing:

- **Running off the end of your program stops the machine.** Unused code memory is zero, and
  `0x00` is `STP`.
- **`ip` wraps around.** An instruction that starts near the end of code memory reads its
  remaining bytes from address `0x00` onward, and after `0xFF` the next instruction is read
  from `0x00`.

## Writing a program

There is no assembler yet, so programs are written directly as bytes. Every instruction has
the same layout, and the shorter ones just leave the last bytes off:

```
 opcode   type   operand 1   operand 2
  1 byte  1 byte   1 byte      1 byte
```

- **opcode**: which instruction (`0x13` is `MOV`). See the [opcode table](#all-opcodes).
- **type**: what kind of operands follow: a register, a number, or a memory address.
- **operands**: register numbers, numbers or addresses, depending on the type.

### Operand types

| Type byte | Name | Meaning | Example |
| --- | --- | --- | --- |
| `0x00` | `R` | one register | `out a` |
| `0x01` | `IMM` | one number | *(reserved for jumps)* |
| `0x02` | `MEM` | one data-memory address | `out @0x20` |
| `0x03` | `R_R` | register, register | `mov a, b` |
| `0x04` | `R_IMM` | register, number | `mov a, 0x10` |
| `0x05` | `R_MEM` | register, data-memory address | `mov a, @0x20` |
| `0x06` | `MEM_R` | data-memory address, register | `mov @0x20, a` |

"IMM" is short for *immediate*: a number written directly into the instruction.
`@0x20` means "the byte stored at data-memory address `0x20`", not the number `0x20`.

### Register numbers

| Register | `a` | `b` | `c` | `d` | `e` | `f` |
| --- | --- | --- | --- | --- | --- | --- |
| Number | `0x00` | `0x01` | `0x02` | `0x03` | `0x04` | `0x05` |

### Worked example

This program shows overflow, the flags and output:

```
mov a, 0xFF   →  13 04 00 FF   a = 0xFF
add a, 1      →  01 04 00 01   0xFF + 1 doesn't fit in 8 bits: a = 0x00, zero = 1, carry = 1
mov b, 0x2A   →  13 04 01 2A   b = 0x2A
out b         →  18 00 01      out = 0x2A
stp           →  00            stop and print the state
```

Write it to a file and run it:

```bash
echo "13 04 00 FF  01 04 00 01  13 04 01 2A  18 00 01  00" | xxd -r -p > example.bin
```

```bash
cargo run -- example.bin
```

In the output you'll see `a: 0h`, `b: 2Ah`, `zero: 1`, `carry: 1`, `out: 2Ah` and
`ip: 10h` (16 bytes of program ran).

## Instruction reference

`dst` is where the result goes; `src` is where the value comes from.

### STP · `0x00`

**Size:** 1 byte · **Encoding:** `00`

Stops the machine and prints its state. Nothing after it runs.

### MOV · `0x13`

**Size:** 4 bytes · **Encoding:** `13 type dst src`

Copies a value. The source is left unchanged.

| Form | Type | Bytes | Effect |
| --- | --- | --- | --- |
| `mov a, b` | `R_R` | `13 03 00 01` | `a = b` |
| `mov a, 0x10` | `R_IMM` | `13 04 00 10` | `a = 0x10` |
| `mov a, @0x20` | `R_MEM` | `13 05 00 20` | `a = data[0x20]` |
| `mov @0x20, a` | `MEM_R` | `13 06 20 00` | `data[0x20] = a` |

Note that in `MEM_R` the **address comes first**, then the register.

### ADD · `0x01`

**Size:** 4 bytes · **Encoding:** `01 type dst src`

Adds `src` to the register `dst`.

| Form | Type | Bytes | Effect |
| --- | --- | --- | --- |
| `add a, b` | `R_R` | `01 03 00 01` | `a = a + b` |
| `add a, 0x10` | `R_IMM` | `01 04 00 10` | `a = a + 0x10` |
| `add a, @0x20` | `R_MEM` | `01 05 00 20` | `a = a + data[0x20]` |

The result is always 8 bits. If the true sum is larger than `0xFF`, it **wraps around**
(`0xF0 + 0x20 = 0x10`) and the carry flag records it. After every `ADD`:

- `carry` is `1` if the sum went past `0xFF`, otherwise `0`.
- `zero` is `1` if the result is `0x00`, otherwise `0`.

### IN · `0x17`

**Size:** 3 bytes · **Encoding:** `17 type dst`

Reads the input port.

| Form | Type | Bytes | Effect |
| --- | --- | --- | --- |
| `in a` | `R` | `17 00 00` | `a = in` |
| `in @0x20` | `MEM` | `17 02 20` | `data[0x20] = in` |

There is no way to feed input in yet, so `in` is always `0x00`.

### OUT · `0x18`

**Size:** 3 bytes · **Encoding:** `18 type src`

Writes to the output port.

| Form | Type | Bytes | Effect |
| --- | --- | --- | --- |
| `out a` | `R` | `18 00 00` | `out = a` |
| `out @0x20` | `MEM` | `18 02 20` | `out = data[0x20]` |

The value is not printed when `OUT` runs; it shows up as `out:` in the final state.

### All opcodes

Only the **bold** ones work. The rest are reserved: running one stops the VM with
`instruction not implemented`.

| Opcode | Name | Opcode | Name | Opcode | Name |
| --- | --- | --- | --- | --- | --- |
| `0x00` | **STP** | `0x09` | JNZ | `0x12` | XOR |
| `0x01` | **ADD** | `0x0A` | JC | `0x13` | **MOV** |
| `0x02` | SUB | `0x0B` | JNC | `0x14` | NOP |
| `0x03` | ROR | `0x0C` | CMP | `0x15` | SEC |
| `0x04` | ROL | `0x0D` | TM1 | `0x16` | CLC |
| `0x05` | INC | `0x0E` | TM2 | `0x17` | **IN** |
| `0x06` | DEC | `0x0F` | AND | `0x18` | **OUT** |
| `0x07` | JMP | `0x10` | OR | `0x19` | SWAP |
| `0x08` | JZ | `0x11` | NOT | | |

## Reading the output

When `STP` runs, the VM prints the whole machine. For the quick-start program:

```
regs:
            a:  10h 10000b
            b:  11h 10001b
            c:  0h 0b
            d:  0h 0b
            e:  0h 0b
            f:  0h 0b
            ip: 9h 1001b

flags:
            zero:  0
            carry: 0

io:
            in:  0h 0b
            out: 0h 0b

cache:
	code:[ 13 4 0 10 13 4 1 11 0 0 0 0 0 0 … ]
	data:[ 0 0 0 0 0 0 0 0 0 0 0 0 0 0 … ]
```

- Each register shows its value in **hex** (`10h`) and **binary** (`10000b`).
- `ip: 9h` is the address just past the `STP` that stopped the machine. The program is 9 bytes,
  so the `STP` at address 8 was the last thing to run.
- `code` and `data` list all 256 bytes of each memory in hex, without leading zeros
  (`4` means `0x04`).

## What doesn't work yet

- **21 of the 26 instructions**, including all jumps (`JMP`, `JZ`, …) and compares (`CMP`).
  Without them there are no loops or `if`s.
- **The flags aren't read by anything**: they exist for the future conditional jumps.
- **Input:** nothing feeds the `in` port, so it always reads `0x00`.
- **Output:** `OUT` doesn't print; the value only appears in the final state.
- **No assembler**: programs are hand-written bytes.
- **Errors crash the VM** (see below) instead of being reported cleanly.

## Errors

Any problem stops the VM with a Rust panic and a message:

| Message | Cause |
| --- | --- |
| `Unable to read program.bin: No such file or directory` | The program file doesn't exist. Create it (see [Quick start](#quick-start)) or pass a path. |
| `your program is too big to fit in cache memory!` | The file is over 256 bytes. |
| `unknown instruction!` | The opcode byte isn't in the [opcode table](#all-opcodes) (anything above `0x19`). |
| `instruction not implemented: Jmp` | The opcode exists but isn't built yet. |
| `unknown Id::Mov type!` (or `Add`, `In`, `Out`) | That instruction doesn't support this operand type. |
| `unknown register: 6` | A register number above `0x05`. |
| `called Option::unwrap() on a None value` | A type byte above `0x06`. |

## Project layout

```
src/
├── main.rs              reads the program file, runs it, prints the state
└── zion/
    ├── cpu.rs           the fetch → decode → execute loop, and the tests
    ├── instruction.rs   opcode and operand-type numbers
    ├── registers.rs     registers a–f and ip
    ├── cache.rs         code and data memory (256 bytes each)
    ├── flags.rs         zero and carry
    └── io.rs            the in/out ports
```

Tests live at the bottom of `src/zion/cpu.rs`. Each one runs a small program and checks
the registers, memory, flags and output afterwards.
