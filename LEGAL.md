# Legal

IGIX is an independent, clean-room engine for Project IGI: I'm Going In, written in Rust. It is not affiliated with or endorsed by Innerloop Studios, Eidos Interactive, Square Enix or any other rights holder. All trademarks and copyrights belong to their respective owners.

## Game ownership

IGIX does not include Project IGI or any game content. You need a legally owned copy of the 2000 PC release to run it. IGIX does not bypass copy protection or DRM and does not distribute game assets, executables, save files or installers.

The repository contains original code, tests, synthetic fixtures, documentation and development tools. Raw captures, extracted assets and retail game data stay outside the repository and are not published.

## Reference material

Existing reverse-engineering and recovery references may be read to establish observable behavior and file formats. IGIX treats them as reference material, not as source: no reconstructed C/C++ source, decompiler identifiers or addresses, binary dumps or raw decompiler output are copied into the repository or public records. Findings are written in our own words and marked as confirmed, inferred or pending.

## Licence

IGIX's original code and documentation are licensed under GPL-3.0-or-later. The licence text is in `LICENSE`. This licence covers only IGIX's original work and cannot grant rights in the game, its assets or its trademarks.

## Third-party assets

- **Alexandria font**: `crates/igix-host/src/runtime/fonts/alexandria.ttf` is Copyright 1990 by Hank Gillette and released as free by the author; the accompanying notice is in `crates/igix-host/src/runtime/fonts/Alexandria.txt`. It is embedded unmodified in the viewer binary as the English primary HUD font and is separate from IGIX's GPL-3.0-or-later work.
- **Arimo font**: `crates/igix-host/src/runtime/fonts/arimo.ttf` is Copyright 2026 by The Arimo Project Authors and licensed under the SIL Open Font License 1.1; the accompanying licence is in `crates/igix-host/src/runtime/fonts/Arimo.txt`. It is embedded unmodified in the viewer binary as the secondary HUD font and is separate from IGIX's GPL-3.0-or-later work.
- **Kelly Slab font**: `crates/igix-host/src/runtime/fonts/kelly_slab.ttf` is Copyright 2011 by Denis Masharov, with Reserved Font Names "Kelly" and "Kelly Slab", licensed under the SIL Open Font License 1.1; the accompanying licence is in `crates/igix-host/src/runtime/fonts/KellySlab.txt`. It is embedded unmodified in the viewer binary as the other-language primary HUD font and is separate from IGIX's GPL-3.0-or-later work.
