#!/usr/bin/env python3
"""Summarize an IGIX Trace Event Format report.

Usage:
    python3 tools/trace_report.py trace.json
    python3 tools/trace_report.py trace.json --frames
    python3 tools/trace_report.py trace.json --after 20
    python3 tools/trace_report.py trace.json --span gameplay_advance
"""

from __future__ import annotations

import argparse
import collections
import json
from dataclasses import dataclass

DEFAULT_FRAME_THRESHOLD_MS = 50.0
FRAME_NAMES = ("frame",)


@dataclass(frozen=True)
class MetricEvent:
    """One instant event carrying recorded metric fields."""

    name: str
    timestamp_us: float
    fields: tuple[tuple[str, str], ...]


@dataclass(frozen=True)
class Span:
    """One completed begin/end pair or complete event."""

    name: str
    start_us: float
    duration_us: float
    thread: int
    fields: tuple[tuple[str, str], ...] = ()

    @property
    def start_seconds(self) -> float:
        return self.start_us / 1_000_000.0

    @property
    def duration_ms(self) -> float:
        return self.duration_us / 1_000.0

    @property
    def end_seconds(self) -> float:
        return (self.start_us + self.duration_us) / 1_000_000.0


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("trace", help="Trace Event Format JSON file")
    parser.add_argument(
        "--after",
        type=float,
        default=0.0,
        help="only include spans that start after this many seconds",
    )
    parser.add_argument(
        "--span",
        help="only show individual spans whose name starts with this prefix",
    )
    parser.add_argument(
        "--frames",
        action="store_true",
        help="only show frame statistics and stalls",
    )
    parser.add_argument(
        "--frame-threshold-ms",
        type=float,
        default=DEFAULT_FRAME_THRESHOLD_MS,
        help=f"frame stall threshold in ms (default {DEFAULT_FRAME_THRESHOLD_MS:g})",
    )
    parser.add_argument(
        "--limit",
        type=int,
        default=20,
        help="number of rows per table (default 20)",
    )

    return parser.parse_args()


def load_events(path: str) -> list[dict]:
    with open(path, encoding="utf-8") as file:
        events = json.load(file)

    if not isinstance(events, list):
        raise SystemExit("expected a JSON array of trace events")

    return events


def parse_fields(event: dict) -> tuple[tuple[str, str], ...]:
    """Parses the `k=v;k=v` text written under `args.fields`."""

    args = event.get("args")
    if not isinstance(args, dict):
        return ()

    text = args.get("fields")
    if not isinstance(text, str) or not text:
        return ()

    fields: list[tuple[str, str]] = []

    for entry in text.split(";"):
        key, separator, value = entry.partition("=")
        if separator and key:
            fields.append((key, value))

    return tuple(fields)


def merge_fields(
    first: tuple[tuple[str, str], ...],
    second: tuple[tuple[str, str], ...],
) -> tuple[tuple[str, str], ...]:
    """Overrides earlier span fields with later recorded values."""

    merged = dict(first)
    merged.update(second)

    return tuple(merged.items())


def format_fields(fields: tuple[tuple[str, str], ...]) -> str:
    """Formats recorded fields for one report line."""

    return " ".join(f"{key}={value}" for key, value in fields)


def completed_spans(events: list[dict]) -> list[Span]:
    """Pairs B/E events on each thread and reads X complete events."""

    stacks: dict[int, list[tuple[str, float, tuple[tuple[str, str], ...]]]] = (
        collections.defaultdict(list)
    )
    spans: list[Span] = []

    for event in events:
        phase = event.get("ph")
        thread = int(event.get("tid", 0))
        timestamp = float(event.get("ts", 0.0))
        name = str(event.get("name", ""))
        fields = parse_fields(event)

        if phase == "B":
            stacks[thread].append((name, timestamp, fields))
        elif phase == "E" and stacks[thread]:
            start_name, start, start_fields = stacks[thread].pop()
            spans.append(
                Span(
                    name=start_name,
                    start_us=start,
                    duration_us=timestamp - start,
                    thread=thread,
                    fields=merge_fields(start_fields, fields),
                )
            )
        elif phase == "X":
            duration = float(event.get("dur", 0.0))
            spans.append(
                Span(
                    name=name,
                    start_us=timestamp,
                    duration_us=duration,
                    thread=thread,
                    fields=fields,
                )
            )

    return spans


def metric_events(events: list[dict]) -> list[MetricEvent]:
    """Collects instant events that carry metric fields."""

    metrics: list[MetricEvent] = []

    for event in events:
        if event.get("ph") != "i":
            continue
        fields = parse_fields(event)
        if not fields:
            continue
        metrics.append(
            MetricEvent(
                name=str(event.get("name", "")),
                timestamp_us=float(event.get("ts", 0.0)),
                fields=fields,
            )
        )

    return metrics


def aggregate(spans: list[Span]) -> list[tuple[str, int, float, float]]:
    totals: dict[str, list[float]] = collections.defaultdict(lambda: [0, 0.0, 0.0])

    for span in spans:
        key = span.name.split(":", 1)[0]
        row = totals[key]
        row[0] += 1
        row[1] += span.duration_us
        row[2] = max(row[2], span.duration_us)

    rows = [
        (key, int(row[0]), row[1] / 1000.0, row[2] / 1000.0)
        for key, row in totals.items()
    ]
    return sorted(rows, key=lambda row: row[2], reverse=True)


def percentile(values: list[float], fraction: float) -> float:
    """Returns one nearest-rank percentile."""

    if not values:
        return 0.0
    ordered = sorted(values)
    index = min(len(ordered) - 1, round((len(ordered) - 1) * fraction))
    return ordered[index]


def print_individual(spans: list[Span], limit: int) -> None:
    print("Longest spans:")
    for span in sorted(spans, key=lambda span: span.duration_us, reverse=True)[:limit]:
        line = (
            f"{span.duration_ms:9.2f} ms  {span.start_seconds:8.2f}s  "
            f"tid={span.thread:<4}  {span.name}"
        )
        if span.fields:
            line += f"  [{format_fields(span.fields)}]"
        print(line)


def print_aggregate(spans: list[Span], limit: int) -> None:
    print("Hot spots by span:")
    print(f"{'count':>7}  {'total ms':>10}  {'max ms':>9}  name")
    for key, count, total_ms, max_ms in aggregate(spans)[:limit]:
        print(f"{count:7d}  {total_ms:10.1f}  {max_ms:9.1f}  {key}")


def print_metrics(metrics: list[MetricEvent], limit: int) -> None:
    if not metrics:
        return
    print("Latest metric events:")
    latest = {metric.name: metric for metric in metrics}
    for metric in sorted(latest.values(), key=lambda item: item.timestamp_us)[-limit:]:
        print(
            f"{metric.timestamp_us / 1_000_000.0:8.2f}s  "
            f"{metric.name}  [{format_fields(metric.fields)}]"
        )


def print_frames(spans: list[Span], threshold_ms: float, limit: int) -> None:
    frames = [span for span in spans if span.name in FRAME_NAMES]
    stalls = [span for span in frames if span.duration_ms >= threshold_ms]
    values = [span.duration_ms for span in frames]

    print(
        f"Frames: {len(frames)}  "
        f"p50 {percentile(values, 0.50):.2f} ms  "
        f"p95 {percentile(values, 0.95):.2f} ms  "
        f"p99 {percentile(values, 0.99):.2f} ms  "
        f"max {max(values, default=0.0):.2f} ms"
    )
    print(f"Stalls: {len(stalls)} at or above {threshold_ms:g} ms")
    for span in sorted(stalls, key=lambda span: span.duration_us, reverse=True)[:limit]:
        line = (
            f"{span.duration_ms:9.2f} ms  "
            f"{span.start_seconds:8.2f}s-{span.end_seconds:8.2f}s"
        )
        if span.fields:
            line += f"  [{format_fields(span.fields)}]"
        print(line)


def main() -> None:
    args = parse_args()
    events = load_events(args.trace)
    spans = [
        span for span in completed_spans(events) if span.start_seconds >= args.after
    ]

    print(f"Events: {len(events)}  Spans: {len(spans)}  After: {args.after:g}s")
    metrics = metric_events(events)

    if args.frames:
        print_frames(spans, args.frame_threshold_ms, args.limit)
        print()
        print_metrics(metrics, args.limit)
        return

    if args.span:
        selected = [span for span in spans if span.name.startswith(args.span)]
        print(f"Matching spans: {len(selected)}")
        print_individual(selected, args.limit)
        print_metrics(
            [metric for metric in metrics if metric.name.startswith(args.span)],
            args.limit,
        )
        return

    print_frames(spans, args.frame_threshold_ms, args.limit)
    print()
    print_individual(spans, args.limit)
    print()
    print_aggregate(spans, args.limit)
    print()
    print_metrics(metrics, args.limit)


if __name__ == "__main__":
    main()
