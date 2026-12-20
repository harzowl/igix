# MEF

MEF is the static-model geometry payload stored inside resource archive `BODY` chunks. Each payload is an inner ILFF container whose form and chunk tags are stored byte-reversed; its sizes, alignments and next offsets follow ILFF little-endian framing. The parser lives in `igix-formats-mef` and uses the generic `IlffContainer` from `igix-formats-ilff`.

## Chunks

The outer form bytes are preserved as stored (`OCEM`) and after reversal (`MECO`). Logical chunk names are decoded by reversing stored tags. `MefModel::parse` requires one each of `MESH`, `RD3D`, `VRTX` and `REND`; duplicate or missing required chunks fail. Optional chunks such as `ATTA`, `MVTX`, `PORT`, `PTVX`, `PTFC`, `CVTX`, `CFCE`, `CMAT`, `CSPH`, `LTMP`, `CMSH` and `NAXT`, plus unknown tags, are preserved in chain order with both raw and logical tags.

## MESH and RD3D

`MESH` is at least 156 bytes and preserves its full raw payload. The parser validates version float `0.1`, geometry format `0`, `1` or `3`, triangle count at `+0x60`, total VRTX count at `+0x64`, and combined `VRTX + REND + RD3D` byte size at `+0x68`.

`RD3D` has fixed length 48 for format 0 and 56 for formats 1 and 3, with leading word 4. Format 0 reads triangle, section and vertex counts at `+0x04`, `+0x08`, `+0x0c`. Format 1 reads triangle and section counts at `+0x04`, `+0x08`, attachment count at `+0x0c`, base vertex count at `+0x10` and total vertex count at `+0x14`; base plus attachments must equal total. Format 3 reads triangle, section and vertex counts at `+0x08`, `+0x0c`, `+0x10`. Counts must agree with MESH, and format-1 REND spans cover base vertices only.

## VRTX vertices

Every VRTX record is `f32` position at `+0x00`, `f32` normal at `+0x0c`, and `f32[2]` UV at `+0x18`:

| Format | Stride | Trailing bytes                                                      |
| ------ | -----: | ------------------------------------------------------------------- |
| 0      |     32 | None.                                                               |
| 3      |     40 | Two `f32` values exposed as provisional `SecondaryUv` fields.       |
| 1      |     40 | `f32 weight`, `u16 outputIndex`, `u16 boneIndex` exposed as `Skin`. |

## REND sections

`REND` is a linked list of sections. Header size is `0x1c` for formats 0/1 and `0x20` for format 3; leading floats and opaque words are preserved in `RenderSection::raw_header` and the whole payload stays available through the input slice.

- `+0x0c u16`: index count, a multiple of three.
- `+0x0e u16`: `0xffff` terminator on the last section; otherwise `2 * indexCount` bytes of indices follow the header.
- `+0x10 u16`: texture slot; `0xffff` is exposed as `None` (untextured).
- Formats 0/1: `+0x12 u16` vertex base, `+0x14 u16` vertex count.
- Format 3: `+0x14 u16` vertex base, `+0x16 u16` vertex count.

Section vertex spans must tile the model's base vertex range contiguously, and decoded `u16` indices must lie inside their section span. `RenderSection::indices` returns them rebased into model vertex space. Empty geometry is accepted when counts and section totals are zero.

## MVTX magic anchors

An optional `MVTX` chunk holds fixed sixteen-byte records. Each record starts with three little-endian `f32` coordinates in raw model units; the fourth four-byte word is not interpreted. World model loading exposes the leading coordinates as model-local engine positions in `ModelMesh::magic_vertices`, in record order. The trailing partial record is ignored, and a missing chunk yields no anchors. Train placement reads the first two anchors as coupler points for coupling distance and model-origin pivot fraction.

## ATTA attachments

An optional `ATTA` chunk is decoded as a sequence of 68-byte attachment records. Each record holds a NUL-padded 16-byte child part name, three `f32` local position values at `+0x10`, nine `f32` rotation-basis values at `+0x1c`, and an `i32` parent bone index at `+0x40`. Positions stay in raw model units and the rotation basis stays in stored file order. A payload length not divisible by 68 fails with `MefErrorKind::InvalidAttachment`; a missing or empty `ATTA` chunk yields no attachments. `MefModel::attachments()` exposes the decoded names, positions, bases and bone indices for world assembly.

## Collision meshes

Optional collision chunks form up to two parts in chain order (`CVTX` vertices, `CFCE` triangles, `CMAT` materials, with `CSPH` acceleration data kept opaque). `CVTX` holds 16-byte records with three little-endian `f32` coordinates in raw model units and a trailing word; `CFCE` holds 8-byte records with four `u16` values (three vertex indices and a material index); `CMAT` holds 12-byte records with `f32` opacity, `u16` portal, `i16` diffuse, `i16` material id and two opaque trailing bytes. Malformed chunk lengths, out-of-range vertex indices or out-of-range material indices fail with `MefErrorKind::InvalidCollision`. World assembly converts collision vertices into model-local engine metres and exposes the parts through `ModelMesh::collision_parts`.

Evidence: [resource and model format research](https://github.com/harzowl/igix/blob/research/4-resource-model-texture/docs/research/4-resource-model-texture.md).
