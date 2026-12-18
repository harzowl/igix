# LOOP textures

LOOP holds Project IGI `.tex` textures. The parser lives in `igix-formats-loop` and dispatches on the version word to versions 2, 9 and 11 while borrowing the input bytes.

## Version 11 (models, sky, effects)

The header is 32 bytes: `LOOP` magic, version `11`, pixel format code, two zero words, flags/options, width, height, duplicate width, duplicate height and bytes per texel. Top-level pixels start at byte 32.

| Format code | Decode                                                                               |
| ----------- | ------------------------------------------------------------------------------------ |
| `2`         | 16-bit little-endian RGB555; bit 15 is ignored.                                      |
| `3`         | Four bytes per texel in `B, G, R, A` order.                                          |
| `5`         | 16-bit little-endian RGB565; unobserved in the retail corpus and marked provisional. |
| `67`        | Four-byte BGRA followed by a mip chain.                                              |

Channels expand to 8-bit RGBA by bit replication for 5/6-bit formats. Format 67 mip levels halve both dimensions while both exceed one, stopping when the smaller dimension reaches one; for example 16x64 has 1,360 trailing mip bytes. Any bytes beyond the required pixel and mip regions stay available through `Texture11::trailing`.

## Version 2 (legacy standalone textures)

Version 2 uses a 24-byte header. Offset 16 holds pitch, offset 18 height, offset 20 width and offset 22 format (`2`, RGB555). Pixels start at byte 24. The parser currently accepts only RGB555 and exposes trailing bytes.

## Version 9 (terrain atlas)

The 0x34-byte header stores the trailer offset at `+0x1c` and block count at `+0x20`. Each of the block records at `+0x34` is 32 bytes: pixel offset, format code, pitch, width, height and reserved zeros. Block pixels are borrowed slices; a trailer beginning with `LOOP` version 6 is preserved without decoding its internals.

Evidence: [resource and model format research](https://github.com/harzowl/igix/blob/research/4-resource-model-texture/docs/research/4-resource-model-texture.md) and [terrain and sky research](https://github.com/harzowl/igix/blob/research/5-terrain-material-sky/docs/research/5-terrain-material-sky.md).
