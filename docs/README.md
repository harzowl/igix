# Docs

- [Glossary](../GLOSSARY.md) — shared domain vocabulary.
- [Architecture decisions](adr/) — settled decisions and why they were made.
- [Crate graph](design/crate-graph.md) — target workspace packages, facade and Bevy boundary.
- [Mission loading](design/mission-loading.md) — data root, archive lookup, bootstrap QVM execution and typed extraction.
- [Static world assembly](design/world-assembly.md) — model, terrain, sky and lighting scene assembly in the Bevy-free world crate.
- [Static legacy renderer](design/rendering.md) — Bevy asset planning, custom legacy materials, shaders, fog, sky and pass ordering.
- [Viewer host](design/viewer-host.md) — launch order, exit contract, window, free-fly controls, capture and debug HUD.
- [Parity](parity/README.md) — capability ledger, evidence rules and maintainer playtest workflow.
- [Formats](formats/README.md) — container and texture format guides.

Generated references and format guides arrive with the crates that own them. Repository rules live in [AGENTS.md](../AGENTS.md) and the shared [agent rules](agent-rules/rules/README.md).
