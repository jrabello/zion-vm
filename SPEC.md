# Zion ISA specification — version 2

This document is the **single source of truth** for how a zion machine behaves. It is
written so it can be transcribed into a proof assistant (such as Lean) as a pure
`step : State → State` function.

**Totality guarantee.** Every machine state and every byte sequence has exactly one defined
outcome. There is no undefined, implementation-defined or unspecified behaviour: anything a
program can do is listed below, and anything else is a [fault](#6-faults).

Notation: `x[i]` is element `i` of `x`. All byte arithmetic is written out explicitly as
"mod 256" where it wraps; everything else is ordinary integer arithmetic.

## 1. Machine state

| Component | Type | Meaning |
| --- | --- | --- |
| `R[0..5]` | 6 bytes | General registers. Index `0..5` is named `a b c d e f`. |
| `ip` | integer, `0 ≤ ip ≤ 256` | Address of the next instruction. `256` means "past the end of code memory". |
| `Z` | bit | Zero flag. |
| `C` | bit | Carry flag. |
| `in` | byte | Input port. |
| `out` | byte | Output port. |
| `code[0..255]` | 256 bytes | Code memory. **Read-only** after loading. |
| `data[0..255]` | 256 bytes | Data memory. |
| `status` | `Running` \| `Halted` \| `Faulted(f)` | `f` is one of the [faults](#6-faults). |

A byte is an integer `0 ≤ x ≤ 255`. Data addresses are bytes, so **every data access is in
bounds**: there is no data-memory fault.

## 2. Loading

Input: a program `P`, a sequence of bytes.

- If `|P| > 256`, loading is **rejected** (`ProgramTooLarge`) and no machine is created.
- Otherwise the initial state is:
  - `code[i] = P[i]` for `i < |P|`, and `code[i] = 0` for `|P| ≤ i ≤ 255`
  - `data[i] = 0` for all `i`
  - `R[i] = 0` for all `i`
  - `ip = 0`, `Z = 0`, `C = 0`, `in = 0`, `out = 0`
  - `status = Running`

Nothing in version 2 changes `in` after loading, so `in` is always `0`.

## 3. The step function

`step(s)`:

1. If `s.status ≠ Running`: return `s` unchanged. **Halted and faulted states are final.**
2. [Decode](#4-decoding) the instruction at `s.ip`.
3. If decoding produces a fault `f`: return `s` with `status = Faulted(f)` and **every other
   component unchanged**. In particular `ip` still points at the faulting instruction.
4. Otherwise, [execute](#5-instruction-semantics) the instruction. Unless the instruction
   says otherwise, the new `ip` is `s.ip + size`, where `size` is the instruction's size.

Execution never faults: every check happens during decoding, so an instruction either
faults with **no effect** or runs to completion.

`run(s, n)` applies `step` until `status ≠ Running` or `n` steps have been taken. A result
with `status = Running` means the step limit was reached.

## 4. Decoding

Decoding reads bytes starting at `code[ip]` and performs these checks **in this order**.
The first check that fails determines the fault.

| # | Check | Fault if it fails |
| --- | --- | --- |
| 1 | `ip ≤ 255` | `CodeOutOfBounds` |
| 2 | `op = code[ip]` is in the [opcode table](#41-opcodes) | `IllegalOpcode(op)` |
| 3 | `ip + size(op) ≤ 256` (the whole instruction is inside code memory) | `CodeOutOfBounds` |
| 4 | Each operand that names a register is `≤ 5`, checked first operand first | `IllegalRegister(x)` |

The bytes are: `code[ip]` = opcode, `code[ip+1]` = operand 1, `code[ip+2]` = operand 2. An
instruction only reads as many bytes as its size. Every operand is exactly one byte.

### 4.1 Opcodes

The opcode alone determines the instruction's size and the kind of each operand. Every byte
not in this table is illegal.

| Opcode | Instruction | Size | Operand 1 | Operand 2 |
| --- | --- | --- | --- | --- |
| `0x00` | `STP` | 1 | — | — |
| `0x01` | `MOV dst, src` | 3 | `dst` | `src` |
| `0x02` | `MOV dst, imm` | 3 | `dst` | `imm` |
| `0x03` | `MOV dst, [ptr]` | 3 | `dst` | `ptr` |
| `0x04` | `MOV [ptr], src` | 3 | `ptr` | `src` |
| `0x05` | `ADD dst, src` | 3 | `dst` | `src` |
| `0x06` | `ADD dst, imm` | 3 | `dst` | `imm` |
| `0x07` | `ADC dst, src` | 3 | `dst` | `src` |
| `0x08` | `ADC dst, imm` | 3 | `dst` | `imm` |
| `0x09` | `INC reg` | 2 | `reg` | — |
| `0x0A` | `DEC reg` | 2 | `reg` | — |
| `0x0B` | `JMP target` | 2 | `target` | — |
| `0x0C` | `JNZ target` | 2 | `target` | — |
| `0x0D` | `IN dst` | 2 | `dst` | — |
| `0x0E` | `OUT src` | 2 | `src` | — |

### 4.2 Operands

Each operand name says what the instruction does with that byte:

| Name | The operand byte is | The instruction uses it as |
| --- | --- | --- |
| `dst` | a register number | the register the result is written to (`ADD`/`ADC` also read it first) |
| `src` | a register number | the register a value is read from |
| `reg` | a register number | a register that is read, then written (`INC`/`DEC`) |
| `ptr` | a register number | a pointer: `[ptr]` is `data[R[ptr]]`, the data byte at the address held in `R[ptr]` |
| `imm` | any byte | the value itself ("immediate") |
| `target` | any byte | a code address to jump to |

`dst`, `src`, `reg` and `ptr` are register operands: each is checked by check 4.
`imm` and `target` are never checked, because every byte is a valid value or address.

**Load-store.** Data memory is reached only through a pointer register, and only by the two
`MOV` forms with `[ptr]`. Every other instruction works on registers and immediates.

## 5. Instruction semantics

All reads happen before any write. Flags not mentioned are **unchanged**.
`next = ip + size`.

| Instruction | Effect | `Z` | `C` | New `ip` |
| --- | --- | --- | --- | --- |
| `STP` | `status := Halted` | — | — | `next` |
| `MOV dst, src` | `R[dst] := R[src]` | — | — | `next` |
| `MOV dst, imm` | `R[dst] := imm` | — | — | `next` |
| `MOV dst, [ptr]` | `R[dst] := data[R[ptr]]` | — | — | `next` |
| `MOV [ptr], src` | `data[R[ptr]] := R[src]` | — | — | `next` |
| `ADD dst, val` | `R[dst] := (R[dst] + val) mod 256` | — | `1` if `R[dst] + val > 255`, else `0` | `next` |
| `ADC dst, val` | `R[dst] := (R[dst] + val + C) mod 256` | — | `1` if `R[dst] + val + C > 255`, else `0` | `next` |
| `INC reg` | `R[reg] := (R[reg] + 1) mod 256` | `1` if the new `R[reg] = 0`, else `0` | — | `next` |
| `DEC reg` | `R[reg] := (R[reg] − 1) mod 256` (`0` becomes `255`) | `1` if the new `R[reg] = 0`, else `0` | — | `next` |
| `JMP target` | — | — | — | `target` |
| `JNZ target` | — | — | — | `target` if `Z = 0`, else `next` |
| `IN dst` | `R[dst] := in` | — | — | `next` |
| `OUT src` | `out := R[src]` | — | — | `next` |

For `ADD` and `ADC`, `val` is `R[src]` in the register form (`ADD dst, src`) and `imm` in the
immediate form (`ADD dst, imm`). In `ADC`, `C` on the right-hand side is the carry **before**
the instruction.

`STP` advances `ip` like any other instruction, so a halted machine's `ip` is the address
just past the `STP` that halted it.

### Flag ownership

- **Carry** belongs to addition: only `ADD` and `ADC` change it.
- **Zero** belongs to counting: only `INC` and `DEC` change it.
- `ADD` and `ADC` **never** change `Z`. `INC` and `DEC` **never** change `C`, so a loop
  counter cannot break a multi-byte addition chain.

## 6. Faults

A fault puts the machine in the final state `Faulted(f)`. It has **no other effect**.

| Fault | Cause |
| --- | --- |
| `CodeOutOfBounds` | `ip = 256`, or the instruction at `ip` would extend past `code[255]`. |
| `IllegalOpcode(op)` | `code[ip]` is not in the [opcode table](#41-opcodes). |
| `IllegalRegister(x)` | A register operand is `x > 5`. |

There is no wraparound in code memory: a program that runs past `code[255]` faults instead
of continuing from address `0`. Programs shorter than 256 bytes cannot reach this, because
the unused code memory is `0x00`, which is `STP`.

## 7. Properties

These follow from the rules above and are intended as the first theorems to prove:

1. **Totality:** `step` is defined for every state.
2. **`ip` stays in range:** `0 ≤ ip ≤ 256` in every reachable state.
3. **Faults are atomic:** a faulting step changes only `status`.
4. **Final states are fixed points:** if `status ≠ Running`, `step(s) = s`.
5. **Code is immutable:** no step changes `code`.
6. **Flag ownership:** only `ADD`/`ADC` change `C`; only `INC`/`DEC` change `Z`.
7. **Determinism:** `step` depends only on the state; there is no hidden input.

## 8. Planned instructions

Later versions plan to add `SUB`, `CMP`, `AND`, `OR`, `XOR`, `NOT`, `ROL`, `ROR`, `JZ`, `JC`,
`JNC`, `SEC`, `CLC`, `SWAP` and `NOP`. In version 2 they have no opcodes: like every byte
outside §4.1, the opcodes they will get fault with `IllegalOpcode`. A version that assigns
them will have a new version number.

## 9. Changes from version 1

- The operand-type byte is gone. Each operand form has its own opcode (§4.1), so every
  instruction is one byte shorter and the `IllegalType` fault no longer exists.
- Zion is load-store: data memory is reached only through `MOV dst, [ptr]` and
  `MOV [ptr], src`.
  Absolute data addresses are gone, along with the memory forms of `MOV`, `ADD`, `ADC`,
  `IN` and `OUT`. To use a fixed address, put it in a register first.
- Opcodes are renumbered `0x00`–`0x0E`.
