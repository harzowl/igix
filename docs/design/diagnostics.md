# Diagnostics and tracing

- IGIX logs through the shared `keel_tools::trace` runtime.
- It writes a console log on stderr.
- It also writes an always-on daily file log under `logs/`.
- The file name is `igix-<UTC date>.log` in the IGIX platform data directory.
- `--trace` adds a Chrome Trace Event Format report alongside the console log.
- The trace layer records only coarse IGIX spans and frame durations.
- Per-frame detail costs nothing when tracing is off.

- Trace flags and configuration keys are generated from the settings schema.
- See the [diagnostics section of the configuration reference](../configuration.md#diagnostics).
- The generated reference is the source of truth for accepted values and defaults.
- It is also the source of truth for environment aliases and the output path option.

## Trace reports

- Open a report in a Chrome Trace Event Format viewer such as Perfetto or Chrome tracing.
- Or summarize it in the terminal:

```sh
python3 tools/trace_report.py trace.json
python3 tools/trace_report.py trace.json --frames
python3 tools/trace_report.py trace.json --span gameplay_advance
```

- The report prints frame percentiles, stalls, longest spans and aggregate hot spots.
- It also prints instant metric events.
- Trace span field names and values are stored under `args.fields`.
- Each complete `frame` event records `frame_us` for the full interval between frame ends.
- By default the report is written under `logs/traces/` in the IGIX platform data directory.
- Set `--trace-out` or `IGIX_TRACE_OUT` to choose another path.

## Log levels and filters

| Level   | Use                                                 |
| ------- | --------------------------------------------------- |
| `error` | A failed operation that leaves the session unusable |
| `warn`  | A skipped capability or recoverable failure         |
| `info`  | Startup, session readiness and one-off load phases  |
| `debug` | State transitions and aggregate counts              |
| `trace` | Per-frame spans and hot subsystem detail            |

- Default logs are at `info`, with IGIX crates at `debug`.
- A trace run records IGIX targets at `trace` and keeps other targets at `warn`.
- Set `RUST_LOG` to override the filter.
- Widening it to Bevy's render or ECS spans adds many events and changes frame rate.
- Do not use a widened filter for frame-rate comparisons.

## Tracing rules

- Keep spans coarse: phase boundaries and per-frame systems.
- Never use one span per entity, triangle, collider or fixed substep.
- Log once per batch or phase, with counts or an identifier, not once per item in a loop.
- Do not log inside hot per-frame systems at `info` or `debug`; use a `trace_span!`.
- Record numbers and short names in span fields rather than formatting paths or debug structures.
- Never include local filesystem paths, user names or credentials in shared logs or traces.
- Never include retail asset contents in shared logs or traces.

## Adding a span

```rust
let _span = tracing::trace_span!("subsystem_phase").entered();
```

- Use `info_span!` for one-off startup work.
- Use `trace_span!` for repeated per-frame work.
- The crate emitting the span must depend on `tracing`.
