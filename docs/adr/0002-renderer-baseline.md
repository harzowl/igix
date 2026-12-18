# 0002 Bevy-first static rendering baseline

- **Status:** Accepted
- **Date:** 2026-12-18

## Context

The retail static-world look is a Direct3D 7 fixed-function 8-bit pipeline, while IGIX uses Rust and Bevy on modern PCs. PBR lighting, default aspect behavior, tonemapping and global distance fog would visibly diverge from the original look; a full custom wgpu renderer would duplicate Bevy facilities.

## Decision

Bevy owns the window, schedules, assets, camera, meshes, images and material pipeline. Custom legacy materials and shaders implement the static-look baseline: direct 8-bit display-space colour, linear min/mag/mip sampling, diffuse-only vertex lighting for unlightmapped models, baked two-stage `.olm` object lightmaps for format-3 sections, shared exponential fog, full multi-pass terrain with projection-A/B material masks (opaque first layer, additive remaining layers, multiplicative lightmaps once per cell), a custom vertex-coloured sky dome with projected scrolling cloud layers, per-material-section meshes, explicit pass states with Bevy transparency sorting, and rebased render-local f64-to-f32 transforms.

Use the modern aspect-driven widescreen projection anchored at 73.74° vertical FOV (90° horizontal at 4:3) as a deliberate presentation deviation from retail's stretched 4:3 framing. Terrain/model LOD, heightmap displacement, animated lighting, gamma and fixed-function dither are deferred; all unconfirmed behavior stays provisional and visual comparison is diagnostic.

Investigation: [issue #11](https://github.com/harzowl/igix/issues/11), resolution [comment](https://github.com/harzowl/igix/issues/11#issuecomment-7842792512).

## Alternatives

- StandardMaterial PBR approximation: quick to show a world, but its lighting, colour and fog models conflict with the retail look and require a rewrite.
- Custom wgpu render phase: closest fixed-function control, but duplicates Bevy camera, mesh and material handling.
- Optional alternatives for projection: retail stretched 4:3 or letterboxed 4:3; rejected in favour of modern aspect-driven widescreen for the default viewer.

## Consequences

Static scene assembly stays Bevy-free in `igix-world`; Bevy lives only at the renderer/host edge. Visual fidelity differences are recorded as diagnostic issues, not pixel gates.
