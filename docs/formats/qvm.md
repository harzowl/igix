# QVM

QVM v8 scripts are `LOOP` flat bytecode containers with two string tables and a code section. The parser lives in `igix-formats-qvm`; it validates framing and decodes instructions without executing the VM.

## Header

The 60-byte little-endian header contains fifteen `u32` words:

|  Word | Meaning                                                        |
| ----: | -------------------------------------------------------------- |
|     0 | Magic `LOOP`.                                                  |
|     1 | Version, validated as `8`.                                     |
|     2 | Layout field, validated above `4` (`5` in the corpus).         |
|   3-6 | Identifier table offset, data offset, table bytes, data bytes. |
|  7-10 | String table offset, data offset, table bytes, data bytes.     |
| 11-12 | Code offset and byte size.                                     |
| 13-14 | Raw default stack and global word counts, preserved.           |

All five sections must lie within the input, non-empty sections must not overlap the header, and declared sections must not overlap one another. Bytes after the code section are preserved through `QvmFile::trailing`. Table byte lengths must be multiples of four.

## Tables

Each table is a `u32` offset array indexing a NUL-terminated Latin-1 data block. Every entry offset must be inside the data block and every referenced string must have a terminator inside it. Entries decode one Unicode code point per Latin-1 byte; `QvmTable::get` resolves an index or returns `None`.

## Instructions

`Opcode` maps bytes `0x00..=0x2f` to all 48 mnemonics (`BRK` through `BLK`). `QvmFile::parse` decodes the complete code stream eagerly into `Instruction` values with code-relative `pc`, total byte length, original raw slice and typed `Operand`:

- Scalars: `PUSH` u32, `PUSHB` i8, `PUSHW` i16, `PUSHF` raw float bits/value, `PUSHA` u32; `PUSH0`, `PUSH1` and `PUSHM` (`-1`) need no operand.
- Text: `PUSHS`/`PUSHI` inline NUL-terminated Latin-1 text; `PUSHSI`/`B`/`W` and `PUSHII`/`B`/`W` resolved table indices.
- Control: `BRA`/`BF`/`BT`/`JSR` signed `i32` displacement from the next instruction with a validated in-code target; `CALL` with an argument address table capped at `0x10000` entries, each address inside code; `BLK` with a length-prefixed payload that must fit inside code.

Unknown opcodes, truncated operands, unterminated inline strings, out-of-range table indices, bad branches, malformed call tables and overflowing block lengths return structured `QvmErrorKind` errors. `Instruction` implements `Display` for disassembly lines and `QvmFile::disassembly` renders all instructions. No stack, variables, callbacks or control flow are executed here.

Evidence: [QVM mission bootstrap research](https://github.com/harzowl/igix/blob/research/6-qvm-mission-bootstrap/docs/research/6-qvm-mission-bootstrap.md).
