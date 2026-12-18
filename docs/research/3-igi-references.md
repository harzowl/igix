# Research 3: IGI recovery references and provenance rules

## Decision

IGIX has two public recovery references and one user-supplied retail corpus.
The clean-room C++/Python reader repo is the primary source for format facts and corpus validation.
The older C89 matching-decompilation repo is a secondary behavioral lead and must never be copied into IGIX public records.
The retail corpus is the final arbiter for measurements, and is pinned by executable hash plus aggregate counts, not by local path.

| Reference | Pinned revision | Role |
| --- | --- | --- |
| `harzowl/project_igi-decomp` | `c5782c93e8ac126290165953975b6fd37f98ca9f` (public main, 2026-12-18) | Primary clean-room format, reader, VM and corpus-validation reference |
| `harzowl/projectigi-decomp-old` | `598e23bd0c79e9e9d5a7e02a8d5e22a4bafed4ff` (public main, 2026-12-17) | Secondary behavior and feature cross-check only; not clean-room material |
| Retail corpus (`IGI.exe` plus data tree) | `IGI.exe` 1,384,448 bytes, SHA-256 `d0bae7af8c1ff5c73c4aa5c81d62054e5d9c4419b59b65cc6404f81ac4c8da21`; 1,957 files, 499,394,154 bytes | Authoritative measurement input; never committed |

Do not pin feature branches, execution branches, lane branches, research branches or dirty working trees.
Re-pin only after a public main changes, and re-measure corpus facts when the executable hash differs.

## Primary clean-room reference: `harzowl/project_igi-decomp`

Pinned main covers read-only readers and tooling for the map-viewer input formats.
The Python reader validated 1,957 of 1,957 retail corpus files with zero failures under this revision.

- Formats parsed: ILFF `.res`/`.fnt` (94), LOOP `.tex` versions 2/9/11 (26), ILSF `.wav` (413), FORM/IFF `.mtp`/`.iff` (23), RIFF/AVI (5), DAT (317), terrain `.bit/.lmp/.hmp/.ctr/.cmd` (62), QVM v8 (997), and QSC/QAS (1 each).
- QVM coverage includes container parsing, disassembly, string/symbol tables, opcode inventory and the script VM/compiler surface; high-level decompilation of mission scripts is explicitly deferred.
- Terrain readers validate framing and preserve all bytes; semantic fields remain pending in pinned main.
- MTP files are handled as generic FORM trees; model geometry inside `.res` archives is extracted losslessly as ILFF `NAME`/`BODY` segments, not decoded semantically in pinned main.
- LOOP v11 headers and v9 terrain block records are partly inferred or opaque; raw layers, payload regions and embedded trailer bytes are preserved.
- Unpublished local work was observed in a private branch and dirty worktree: 22 modified tracked files and 4 untracked paths, including mission-slice notes claiming level bootstrap, model, terrain, material and graph semantics. None of this is public or pinned; treat it as pending.
- Pinned recovery notes themselves contain binary anchors, decompiler identifiers and addresses in some sections. Cite them by repo and commit, paraphrase the result, and never copy those anchors into IGIX.

## Secondary reference: `harzowl/projectigi-decomp-old`

Pinned main is a broad C89 matching-reconstruction checkout with 603 tracked entries.
It spans script/QVM/QTask, rendering/display, config/input, system/resources, gameplay/mission flow, physics, audio and AI.
Map-viewer scope is documented mainly in `docs/architecture.md`, `docs/modules/rendering.md`, `qvm.md`, `qtask.md`, `config_input.md`, `system.md`, `gameplay.md` and `integration_notes.md`.

- Its verification ledger is point-in-time evidence: 45 capability rows at pinned main, with 35 verified-family rows and 10 partial rows. Terrain/sky rendering, terrain materials/lighting, world models, camera movement and gameplay are partial.
- Its proof ledger has 4,205 rows: 0 byte-identical, 163 strict canonical assembly matches, 4,007 differing rows and 35 rows without candidates. This is triage evidence, not semantic proof.
- Pinned docs contain machine-local paths, decompiler identifiers, addresses and reconstructed source references. Never copy their text or code into IGIX public records.
- The working tree is dirty at research time (84 modified, 2 added, 2 untracked entries) and local branches hold unmerged work. Only public main is pinned.
- Function-count notes disagree: architecture states 3,799 functions, the README refers to a 3,9xx manifest, and the proof ledger totals 4,205. Treat the count claims as stale and use the proof-ledger total only as its own row count.
- Loader docs mention old LOOP versions such as v7, but the retail corpus has only v2, v9 and v11 `.tex` files. Do not infer v7 corpus assets from loader capability.
- Integration notes record known risks: parallel renderer backend state and a texture-archive layout that differs from the canonical LOOP collection loader. Treat renderer and terrain claims as inferred leads until reproduced.

## Retail corpus inventory and measurements

Measured on the read-only corpus: 1,957 files, 499,394,154 bytes (476.3 MiB).
The primary analysis notes say "about 483 MB"; that total is stale or unit-mismatched, so use the measured byte count.

Extension counts match the primary inventory work:

- `.qvm` 997; `.wav` 413; `.dat` 317; `.res` 92; `.tex` 26; `.mtp` 17.
- `.bit`, `.cmd`, `.ctr`, `.lmp` 14 each; `.hmp`, `.iff`, `.rtf`, `.txt` 6 each.
- `.avi`, `.url` 5 each; `.fnt` 2; `.exe`, `.qsc`, `.qas` 1 each.

Map-viewer scope is `missions/location0` with 14 levels (`level1` through `level14`) plus `common`.
The mission subtree holds 1,772 files and 416,279,418 bytes.

- Each level has `mission.qvm`, `objects.qvm`, its level `.dat` and `.mtp`, three `.res` archives (models, textures, lightmaps), terrain files, graph `.dat` files, AI `.qvm` scripts, sounds and animation data.
- Per-level terrain inputs are `.bit`, `.cmd`, `.ctr`, `.lmp`, `.qvm` and `.tex`; 6 of 14 levels also have `.hmp`.
- Shared `location0` has `location0.dat`, `location0.mtp`, model and texture `.res` archives, and two sky `.tex` files.
- Mission-scoped archives total 42 per-level `.res` files plus 2 shared archives. Root-level shared archives exist for common textures, sprites, sounds, computer and menus.
- There are 300 graph `.dat` files: 293 carry the graph marker and 7 have other binary headers. The 17 text-header `.dat` files include 15 mission/location files and 2 others.

Format measurements:

- QVM: all 997 files use `LOOP` container magic and version 8.
- ILFF: 94 files, split as 92 `IRES` and 2 `FONT`; 93 use version 4 and 1 uses version 32.
- LOOP: 26 files. Version 2 has 10 files at 8,216 bytes each. Version 9 has 14 files: 10 at 590,764 bytes and 4 at 393,868 bytes. Version 11 has 2 sky files at 16,416 and 8,224 bytes.
- ILSF: 413 files, 410 version 2 and 3 version 0.
- DAT: 317 files, 17 text-header and 300 binary.
- FORM: 23 files (17 `.mtp`, 6 `.iff`); RIFF: 5 files; terrain-framed files: 62.

## Confirmed, inferred and stale notes

**Confirmed by direct measurement or pinned primary reader**

- Reference executable size and SHA-256; corpus file count, byte total and extension breakdown.
- Map-viewer directory layout and per-level file counts.
- QVM v8, ILFF, LOOP v2/v9/v11, ILSF v0/v2, FORM/RIFF and terrain framing.
- The pinned Python reader parses all 1,957 files without failure.
- Primary repo structural contracts for ILFF chunk trees, LOOP raw preservation, QVM v8 containers/opcodes and QSC/QAS shapes. State them in IGIX's own words without copying binary anchors.

**Inferred, secondary or pending**

- Old-repo engine behavior, renderer architecture, model loading, sky, lightmap, terrain material and camera semantics. These are behavior leads with partial verification status.
- Unpublished primary mission-slice claims about MEF/MTP chunk mapping, terrain control-tree and material formulas, sky evaluation, graph streams and level bootstrap. They are not public at the pinned commit.
- MEF chunk tag spelling differs between old-repo module text and unpublished primary notes. Resolve it by direct corpus inspection before recording it.
- Shared root archives may be needed by a map viewer for common textures, sprites or sounds; scope them separately from the 44 mission-scoped archives.

**Stale or inconsistent**

- Primary notes' "about 483 MB" corpus total.
- Old-repo function-count statements (3,799 versus "3,9xx" versus 4,205 proof-ledger rows).
- Old-repo verification ledger snapshot and any dirty-tree updates newer than pinned main.
- Old-repo mention of LOOP v7 support when the retail corpus has no v7 `.tex` files.

## Recommended provenance format

Use one canonical provenance record per fact or small fact group, kept beside the owning format or design note.
Other documents link to that record instead of duplicating the table.

```markdown
### PRV-<id>: <claim in one sentence>

- Status: confirmed | inferred | pending | stale
- Scope: <format or subsystem>
- Claim: <finding in IGIX's own words>
- Evidence: <corpus measurement | repo@commit path | runtime observation>
- Measurement: <relative pattern, count, size, hash or structural property>
- Verification: <portable command or check and expected result>
- Clean-room note: summary only; no source, decompiler names, addresses, local paths or assets
- Recheck: <pinned commit change, corpus hash mismatch, or status promotion trigger>
```

Rules for IGIX public records, issues, comments, review threads and branch files:

- A confirmed record needs a direct corpus measurement or a reproducible check against a pinned public reader or implementation.
- Inferred records name the secondary source and the missing verification. Pending or unpublished work cannot support a confirmed record.
- Cite public repo names and full commit hashes. Use repo-relative doc paths only; never include local filesystem paths, user names, host names or machine details.
- Record corpus evidence as relative patterns, aggregate counts, sizes, hashes and structural metadata. Never publish payloads, extracted segments, images, audio, binary dumps or other game assets.
- Write findings in IGIX's own words. Do not paste reconstructed C/C++ source, decompiler output, decompiler identifiers, binary addresses or function names from recovery repos.
- Treat old-repo claims as leads until reproduced against the corpus or the primary reader.
- Re-measure or re-verify and update the status in one canonical record when a pinned reference or corpus hash changes.

## Open gaps

- Publish or reproduce the unpublished mission-slice findings before promoting any of them to confirmed.
- Resolve MEF/MTP model semantics and the MEF tag-order discrepancy with direct corpus inspection.
- Verify terrain control-tree, material, heightmap, lightmap and sky claims across all 14 levels, not only one mission slice.
- Confirm which shared root archives and common textures the map viewer needs beyond mission-scoped assets.
- Re-pin both public references when their main branches advance.
