# ILFF

ILFF is the chunked container used by Project IGI `.res` resource archives and `.fnt` font files. The parser lives in `igix-formats-ilff` and borrows payload slices from the caller's bytes.

## Root header

| Offset  | Type      | Meaning                                                              |
| ------- | --------- | -------------------------------------------------------------------- |
| `+0x00` | `char[4]` | Magic `ILFF`.                                                        |
| `+0x04` | `u32 LE`  | Root region size in bytes, at least 20 and no larger than the input. |
| `+0x08` | `u32 LE`  | Root alignment, a nonzero power of two.                              |
| `+0x0c` | `u32 LE`  | Reserved word preserved by the parser.                               |
| `+0x10` | `char[4]` | Form `IRES` for resources or `FONT` for fonts.                       |

`IlffFile::parse` recognises the `IRES` and `FONT` forms. The lower-level `IlffContainer::parse` shares the same framing while accepting any form bytes, which inner MEF model containers use.

The first chunk starts at `align_up(20, root_alignment)`. Alignment 32 therefore has a 12-byte gap after the root header.

## Chunk chain

Each chunk has a 16-byte header: four-byte ASCII tag, little-endian payload size, chunk alignment (nonzero power of two), and a next-sibling offset relative to the chunk start. Payload starts at `align_up(chunk_start + 16, chunk_alignment)`; `next_offset` includes zero padding after the payload. A zero next offset ends the chain. The parser rejects truncated headers, payloads outside the root region, backwards or out-of-range next offsets and excessive chains.

All chunks are exposed as borrowed `Chunk` values, including unknown tags; trailing bytes inside and after the root region are preserved through `IlffFile`.

## Resource archives

An `IRES` archive pairs each `NAME` chunk with the following value chunk:

- `NAME`: UTF-8 logical path up to its first NUL byte, with trailing NUL padding discarded.
- `BODY`: binary resource payload, such as a MEF model or LOOP texture.
- `CSTR`: inline text payload.
- `PATH`: semicolon-separated path list.
- Any other tag: preserved as `ArchiveValue::Other` with its raw tag and payload.

Unpaired names, orphan value chunks, empty names, missing NUL terminators and non-UTF-8 names are rejected. `ResourceArchive::get` returns the first exact-name match; mount precedence and normalization belong to `igix-assets`.

Evidence: [resource and model format research](https://github.com/harzowl/igix/blob/research/4-resource-model-texture/docs/research/4-resource-model-texture.md).
