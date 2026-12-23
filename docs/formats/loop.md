# LOOP textures and sprites

LOOP holds Project IGI `.tex` textures and `.spr` sprite/font containers. The parser lives in `igix-formats-loop` and dispatches on the version word while borrowing the input bytes: `LoopTexture` handles texture versions 2, 9 and 11, while `SpriteContainer` handles sprite/font container versions 1, 7 and 9.

## Version 11 (models, sky, effects)

The header is 32 bytes: `LOOP` magic, version `11`, pixel format code, two zero words, flags/options, width, height, duplicate width, duplicate height and bytes per texel. Top-level pixels start at byte 32.

| Format code | Decode                                                                               |
| ----------- | ------------------------------------------------------------------------------------ |
| `2`         | 16-bit little-endian RGB555; bit 15 is opacity (set opaque, clear transparent).      |
| `3`         | Four bytes per texel in `B, G, R, A` order.                                          |
| `5`         | 16-bit little-endian RGB565; unobserved in the retail corpus and marked provisional. |
| `67`        | Four-byte BGRA followed by a mip chain.                                              |

Channels expand to 8-bit RGBA by bit replication for 5/6-bit formats. Format 67 mip levels halve both dimensions while both exceed one, stopping when the smaller dimension reaches one; for example 16x64 has 1,360 trailing mip bytes. Any bytes beyond the required pixel and mip regions stay available through `Texture11::trailing`.

## Version 2 (legacy standalone textures)

Version 2 uses a 24-byte header. Offset 16 holds pitch, offset 18 height, offset 20 width and offset 22 format (`2`, RGB555). Pixels start at byte 24. The parser currently accepts only RGB555 and exposes trailing bytes. As in version 11, bit 15 is the per-texel opacity bit.

## Version 9 (terrain atlas)

The 0x34-byte header stores the trailer offset at `+0x1c` and block count at `+0x20`. Each of the block records at `+0x34` is 32 bytes: pixel offset, format code, pitch, width, height and reserved zeros. Block pixels are borrowed slices; a trailer beginning with `LOOP` version 6 is preserved without decoding its internals.

Evidence: [resource and model format research](https://github.com/harzowl/igix/blob/research/4-resource-model-texture/docs/research/4-resource-model-texture.md) and [terrain and sky research](https://github.com/harzowl/igix/blob/research/5-terrain-material-sky/docs/research/5-terrain-material-sky.md).

## Sprite/font containers

`SpriteContainer::parse` decodes the LOOP v1 single-surface container and the LOOP v7/v9 multi-surface containers used by `common/sprites/*.spr` entries. Each stored surface becomes one `SpriteFrame` with a borrowed `TextureData` pixel view, row-pitch field, advance, bearings, flags and a full-page normalized UV rectangle (`SpriteUvRect::FULL`); the frame index is also its texture-page index. Format 2 frames decode as RGB555 and format 3 frames decode as four-byte BGRA with alpha; format 67 and paletted records are rejected fail-closed as unsupported for now.

- **v1:** header size `0x1c`; optional palette offset at `+0x0c`; pitch at `+0x16`; width and height at `+0x18` and `+0x1a`; pixels at `+0x1c`. A zero palette offset selects RGB555; no palette record is decoded in this slice.
- **v7:** header prefix `0x34`; options at `+0x12`; palette offset at `+0x18`; layout offset at `+0x1c`; frame count at `+0x20`; default cell dimensions at `+0x28`/`+0x2c`; format code at `+0x30`. Records are `0x28` bytes each starting at `0x34` and store pixel offset, pitch, width, height, advance, bearings and reserved fields.
- **v9:** shared `0x34` header layout, but each `0x20`-byte record holds its own pixel offset, format code, pitch, width, height, advance, bearings and flags. The optional layout offset is bounds-checked and preserved without decoding character-map tables.

`SpriteFrame::data().decode_pixels()` exposes display-space RGBA for effects, weapon sprites and UI drawing. Pixel formats 2/3 match the texture decoder: format 2 frames use bit 15 as opacity, so clear high-bit texels decode transparent and set high-bit texels decode opaque, while format 3 frames carry BGRA alpha. The record `advance` field is retained as sprite/glyph advance metadata and is not used as effect-particle frame timing; authored effect emitters advance one frame per 30 Hz update tick and clamp at the last frame.
