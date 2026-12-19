# Terrain

Terrain assets are split across five files: `.ctr` control cells, `.cmd` packed geometry blocks, `.bit` bitmap grids, `.hmp` height grids and `.lmp` indexed lightmaps. `.hmp` is optional for levels with no `HeightMap` tasks; its absence leaves heightmap placements empty. The parsers live in `igix-formats-terrain` and borrow payload bytes from the caller.

## Control tree (`.ctr`)

Cells are 32-byte little-endian records: eight `u16` child indices at `+0x00`, eight rotation bytes at `+0x10`, active-child mask at `+0x18`, and a `u32` `.cmd` byte offset at `+0x1c`. Cell 0 is unused and cell 1 is the root. Child bounds and rotation values (`0..7`) are validated only for slots whose active-mask bit is set; inactive child and rotation bytes are preserved raw. `TerrainControlTree::validate_geometry` checks every cell offset addresses a parsed block start.

Level14 uses a 44-byte cell stride that does not expose usable `.cmd` geometry offsets through the 32-byte layout; the parser rejects it and world assembly loads such a level with no drawable terrain. The documented 32-byte cells cover level1 and levels 1–13.

## Packed geometry (`.cmd`)

Blocks are concatenated sequentially and addressed by `.ctr` byte offsets. Each block starts with four signed little-endian `i16` fields: triangle count, vertex-array byte offset from block start plus eight, group-A vertex count and group-B vertex count. Counts must be nonnegative and the vertex offset must equal `4 * triangleCount`.

The block then contains `triangleCount` four-byte words (three vertex-index bytes plus an opaque high byte) and `(groupA + groupB)` four-byte packed vertices. Packed fields are six-bit X/Y/Z at bit 26/20/14 minus 24, two-bit UV selectors at bits 6..7 and 8..9, and a six-bit group-B reference at bits 0..5 into group A. Every triangle index and group-B reference is range-checked.

## Bitmap and height grids (`.bit`, `.hmp`)

Both start with 256 twelve-byte records: stale `dataOffset`, `flags`, and `count`. Count is zero or one of 32, 64, 128 or 256. Payloads follow at `0xC00` in record order:

- `.bit`: `count * count / 8` bytes of row-major bits. `BitmapGrid::bit` samples `(x, y)` with byte index `y * (count / 8) + x / 8` and bit `x & 7`.
- `.hmp`: `(count + 1) * (count + 1)` signed sample bytes forming a bordered square grid. `HeightGrid::sample` reads with stride `count + 1`.

Bytes after the last payload are exposed through `trailing`.

## Lightmaps (`.lmp`)

A headerless sequence of chunks: little-endian `u32` square dimension followed by `dimension * dimension` palette-index bytes. Each chunk exposes row-major texels and `texel(x, y)`. Trailing all-zero padding after at least one chunk is preserved through `trailing`; zero dimensions elsewhere are rejected.

Evidence: [terrain, material and sky research](https://github.com/harzowl/igix/blob/research/5-terrain-material-sky/docs/research/5-terrain-material-sky.md).
