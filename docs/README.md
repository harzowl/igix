# Docs

- [Glossary](../GLOSSARY.md) - shared domain vocabulary.
- [Architecture decisions](adr/) - settled decisions and why they were made.
- [Crate graph](design/crate-graph.md) - target workspace packages, facade and Bevy boundary.
- [Mission loading](design/mission-loading.md) - data root, archive lookup, bootstrap QVM execution and typed extraction.
- [Gameplay definitions](design/gameplay-data.md) - retail definition script loading and typed mission gameplay projections.
- [Static world assembly](design/world-assembly.md) - model, terrain, sky and lighting scene assembly in the Bevy-free world crate.
- [Static legacy renderer](design/rendering.md) - Bevy asset planning, custom legacy materials, shaders, fog, sky and pass ordering.
- [Viewer host](design/viewer-host.md) - launch order, exit contract, window, free-fly controls, capture and debug HUD.
- [Diagnostics and tracing](design/diagnostics.md) - console logs, `--trace` reports, trace spans, filtering and report tooling.
- [Parity](parity/README.md) - capability ledger, evidence rules and maintainer playtest workflow.
- [Playtest checklist](parity/playtest-checklist.md) - S0–S8 maintainer route, gates and capability mapping.
- [Playtest template](parity/playtest-template.md) - issue, comment and confirmation recording templates.
- [Formats](formats/README.md) - container and texture format guides.

Generated references and format guides arrive with the crates that own them. Repository rules live in [AGENTS.md](../AGENTS.md) and the shared [agent rules](repo-kit/rules/README.md).
