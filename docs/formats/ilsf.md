# ILSF audio samples

ILSF is Project IGI's audio sample container; the retail `.wav` files and sound archive `BODY` members use it instead of RIFF/WAVE. The parser lives in `igix-formats-ilsf` and borrows the input bytes.

## Header

The header is 20 bytes, little-endian, followed by payload at offset `0x14`:

| Offset | Size | Field                                           |
| ------ | ---: | ----------------------------------------------- |
| `0x00` |    4 | Magic `ILSF`                                    |
| `0x04` |    2 | Storage format `0`-`3`                          |
| `0x06` |    2 | Decoded bits per sample (16 in shipped samples) |
| `0x08` |    2 | Channel count: mono `1` or stereo `2`           |
| `0x0a` |    2 | Reserved word preserved without interpretation  |
| `0x0c` |    4 | Sample rate in Hz                               |
| `0x10` |    4 | Sample frame count per channel                  |

Storage format pairs residency with codec: format `0` is streamed raw PCM, `1` resident raw PCM, `2` streamed IMA ADPCM and `3` resident IMA ADPCM. Parsing rejects bad magic, unsupported format or width, non-mono/stereo channel counts, zero sample rate or frame count, and truncated declared payloads with structured `IlsfError` kinds and byte offsets.

## Payload and decoding

- **Raw PCM (formats 0/1):** the declared payload is `frame_count * channels * 2` bytes of little-endian signed 16-bit samples. `decode_pcm()` converts it to interleaved `i16`.
- **IMA ADPCM (formats 2/3):** the payload packs high nibble first with interleaved channels. The minimum required payload is `ceil(frame_count * channels / 2)` bytes; any extra trailing byte or bytes stay available through `payload()`/`trailing()` and are ignored for decoding. The decoder uses the standard 89-entry IMA step table and the repeated 16-entry index adjustment table, starting predictors and step indices at zero.
- **Loop and restart reset:** `AdpcmDecodeState::new` and `reset()` clear predictors, step indices and saved low-nibble state, matching retail replay from the beginning of a sample. `decode_frames()` updates state only after a successful full decode, so a truncated chunk leaves the caller's state unchanged.

Only decoded PCM metadata and data enter the Bevy-free boundary; mixing, voice pooling and spatial playback live in the audio runtime.
