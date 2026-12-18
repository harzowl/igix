# MTP

MTP packages map each model instance to its ordered texture list. They are big-endian `FORM`/`MTP ` containers, but the count words, names and index fields inside chunk payloads are little-endian. The parser lives in `igix-formats-mtp` and borrows names and payload slices from the caller's bytes.

## FORM framing

| Offset  | Type      | Meaning                                                         |
| ------- | --------- | --------------------------------------------------------------- |
| `+0x00` | `char[4]` | Magic `FORM`.                                                   |
| `+0x04` | `u32 BE`  | Payload size including the form word; `8 + size` equals length. |
| `+0x08` | `char[4]` | Form type `MTP `.                                               |
| `+0x0c` | chunks    | Eight-byte tag/size headers followed by payloads.               |

Chunk sizes are big-endian. Odd payload sizes carry one trailing pad byte before the next chunk. `MtpForm` preserves every chunk in order, including unknown tags, and exposes the original bytes. `MtpPackage::parse` requires exactly one `MODS`, `VNAM`, `INST`, `TEXF` and `GTT ` chunk; optional and unrecognised chunks remain untouched.

## Mapping payloads

All payload counts and name lists below use little-endian counts and NUL-terminated UTF-8 names. Bytes after the counted names must be zero padding.

- `MODS`: `u32 count`, then counted model stem names.
- `VNAM`: `u32 count`, then `count` little-endian `u32` offsets, then counted instance names. The offset table matches the measured cumulative `(4 + 4 * materialCount)` size before each INST record; its original purpose remains unresolved.
- `INST`: one record per VNAM entry: `u32 modelIndex`, `u32 materialCount`, then `materialCount` little-endian `u32` GTT indices. Records consume the chunk exactly; `modelIndex` must address MODS.
- `TEXF`: `u32 count`, then counted texture names.
- `GTT `: `u32 count`, then counted `(i32 textureIndex, i32 paletteIndex)` pairs. Texture indices must address TEXF; palette indices are `-1` or address the optional `PALF` count.
- `PALF`: optional count word read for palette-index validation; entries and other optional chunks are preserved raw.

`MtpPackage::textures_for_model` resolves each INST material index through GTT to its TEXF name, and `ModelMapping` exposes both the raw material indices and ordered texture names.

Evidence: [resource and model format research](https://github.com/harzowl/igix/blob/research/4-resource-model-texture/docs/research/4-resource-model-texture.md).
