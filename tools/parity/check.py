"""Validate the IGIX parity ledger and maintainer confirmation records."""

from __future__ import annotations

import argparse
import datetime as dt
import re
import sys
import tomllib
from pathlib import Path
from typing import Any

SCHEMA_VERSION = 1
STATUSES = frozenset({"not-started", "provisional", "confirmed"})
TEST_TIERS = frozenset({"unit", "property", "synthetic", "corpus"})
LEDGER_TOP_KEYS = frozenset({"schema", "capability"})
CAPABILITY_KEYS = frozenset(
    {
        "id",
        "title",
        "area",
        "status",
        "summary",
        "source_refs",
        "implementation",
        "tests",
        "provisional_notes",
        "confirmation",
    }
)
CONFIRMATIONS_TOP_KEYS = frozenset({"schema", "confirmation"})
CONFIRMATION_KEYS = frozenset({"id", "capability", "by", "date", "evidence", "note"})
ID_PATTERN = re.compile(r"^[a-z][a-z0-9_]*(?:\.[a-z][a-z0-9_]*)+$")
AREA_PATTERN = re.compile(r"^[a-z][a-z0-9-]*$")
GITHUB_HANDLE_PATTERN = re.compile(r"^[A-Za-z0-9](?:[A-Za-z0-9-]{0,38})$")
EVIDENCE_PATTERN = re.compile(
    r"^https://github\.com/[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+/issues/[1-9][0-9]*"
    r"(?:#issuecomment-[1-9][0-9]*)?$"
)
TEST_NAME_PATTERN = re.compile(r"^[A-Za-z_][A-Za-z0-9_]*(?:::[A-Za-z_][A-Za-z0-9_]*)*$")
LEDGER_PATH = "parity/ledger.toml"
CONFIRMATIONS_PATH = "parity/confirmations.toml"


def _single_line_text(value: Any) -> bool:
    """Return whether a value is non-empty single-line text."""
    return (
        isinstance(value, str)
        and bool(value.strip())
        and "\n" not in value
        and "\r" not in value
    )


def _relative_path(value: str) -> bool:
    """Return whether a path is repository-relative without traversal."""
    if not value or value.startswith("/") or "\\" in value:
        return False

    return ".." not in Path(value).parts


def _string_list(errors: list[str], location: str, field: str, value: Any) -> list[str]:
    """Validate an optional single-line string list and return its items."""
    if value is None:
        return []

    if not isinstance(value, list):
        errors.append(f"{location}: '{field}' must be a list of strings")

        return []

    items: list[str] = []

    for index, item in enumerate(value):
        if not _single_line_text(item):
            errors.append(
                f"{location}: '{field}[{index}]' must be non-empty single-line text"
            )
            continue

        items.append(item)

    return items


def _load_toml(errors: list[str], root: Path, relative: str) -> dict[str, Any] | None:
    """Load one repository TOML file or record a relative-path error."""
    path = root / relative

    if not path.is_file():
        errors.append(f"{relative}: file not found")

        return None

    try:
        text = path.read_text(encoding="utf-8")
        data = tomllib.loads(text)
    except (OSError, UnicodeDecodeError, tomllib.TOMLDecodeError) as error:
        errors.append(f"{relative}: cannot read TOML ({error})")

        return None

    if not isinstance(data, dict):
        errors.append(f"{relative}: top level must be a table")

        return None

    return data


def _check_top_level(
    errors: list[str],
    relative: str,
    data: dict[str, Any],
    allowed: frozenset[str],
) -> None:
    """Validate schema version and reject unknown top-level keys."""
    unknown = sorted(set(data) - allowed)

    for key in unknown:
        errors.append(f"{relative}: unknown top-level key '{key}'")

    schema = data.get("schema")

    if (
        isinstance(schema, bool)
        or not isinstance(schema, int)
        or schema != SCHEMA_VERSION
    ):
        errors.append(f"{relative}: schema must be {SCHEMA_VERSION}")


def _check_test_reference(
    errors: list[str], root: Path, location: str, reference: str
) -> None:
    """Check that a test reference names an existing file and test symbol."""
    path_part, separator, test_name = reference.partition("::")

    if (
        not separator
        or not _relative_path(path_part)
        or not TEST_NAME_PATTERN.fullmatch(test_name)
    ):
        errors.append(
            f"{location}: test reference '{reference}' must be <relative-path>::<test-name>"
        )

        return

    source = root / path_part

    if not source.is_file():
        errors.append(f"{location}: test source '{path_part}' does not exist")

        return

    try:
        text = source.read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError) as error:
        errors.append(f"{location}: cannot read test source '{path_part}' ({error})")

        return

    leaf_name = test_name.split("::")[-1]
    pattern = rf"(?<![A-Za-z0-9_]){re.escape(leaf_name)}(?![A-Za-z0-9_])"

    if not re.search(pattern, text):
        errors.append(f"{location}: test '{test_name}' was not found in '{path_part}'")


def _validate_capability(
    errors: list[str],
    root: Path,
    index: int,
    raw: Any,
) -> dict[str, Any] | None:
    """Validate one capability record and return it when it is a table."""
    location = f"{LEDGER_PATH} capability[{index}]"

    if not isinstance(raw, dict):
        errors.append(f"{location}: must be a table")

        return None

    raw_id = raw.get("id")

    if isinstance(raw_id, str) and raw_id.strip():
        location = f"{LEDGER_PATH} {raw_id}"

    unknown = sorted(set(raw) - CAPABILITY_KEYS)

    for key in unknown:
        errors.append(f"{location}: unknown field '{key}'")

    capability_id = raw.get("id")

    if not isinstance(capability_id, str) or not ID_PATTERN.fullmatch(capability_id):
        errors.append(f"{location}: 'id' must be a dotted lowercase slug")

    title = raw.get("title")

    if not _single_line_text(title):
        errors.append(f"{location}: 'title' must be non-empty single-line text")

    area = raw.get("area")

    if not isinstance(area, str) or not AREA_PATTERN.fullmatch(area):
        errors.append(f"{location}: 'area' must be a lowercase area slug")
    elif isinstance(capability_id, str) and area != capability_id.split(".")[0]:
        errors.append(f"{location}: 'area' must match the first segment of 'id'")

    status = raw.get("status")

    if not isinstance(status, str) or status not in STATUSES:
        errors.append(
            f"{location}: 'status' must be one of not-started, provisional, confirmed"
        )

    summary = raw.get("summary")

    if not _single_line_text(summary):
        errors.append(f"{location}: 'summary' must be non-empty single-line text")

    source_refs = _string_list(errors, location, "source_refs", raw.get("source_refs"))

    if not source_refs:
        errors.append(f"{location}: 'source_refs' must not be empty")

    for ref_index, source_ref in enumerate(source_refs):
        if not _relative_path(source_ref) and ":" not in source_ref:
            errors.append(
                f"{location}: 'source_refs[{ref_index}]' must be a public reference or relative path"
            )

    implementation = _string_list(
        errors, location, "implementation", raw.get("implementation")
    )
    provisional_notes = _string_list(
        errors, location, "provisional_notes", raw.get("provisional_notes")
    )
    tests_raw = raw.get("tests", [])

    if not isinstance(tests_raw, list):
        errors.append(f"{location}: 'tests' must be a list")
        tests_raw = []

    for test_index, test in enumerate(tests_raw):
        test_location = f"{location} tests[{test_index}]"

        if not isinstance(test, dict):
            errors.append(f"{test_location}: must be a table")
            continue

        unknown_test_keys = sorted(set(test) - {"tier", "reference"})

        for key in unknown_test_keys:
            errors.append(f"{test_location}: unknown field '{key}'")

        tier = test.get("tier")

        if not isinstance(tier, str) or tier not in TEST_TIERS:
            errors.append(
                f"{test_location}: 'tier' must be one of unit, property, synthetic, corpus"
            )

        reference = test.get("reference")

        if not isinstance(reference, str) or not reference.strip():
            errors.append(f"{test_location}: 'reference' must be non-empty text")
        else:
            _check_test_reference(errors, root, test_location, reference)

    for implementation_path in implementation:
        if not _relative_path(implementation_path):
            errors.append(
                f"{location}: implementation path '{implementation_path}' must be repository-relative"
            )
        elif not (root / implementation_path).exists():
            errors.append(
                f"{location}: implementation path '{implementation_path}' does not exist"
            )

    confirmation = raw.get("confirmation")

    if confirmation is not None and not _single_line_text(confirmation):
        errors.append(f"{location}: 'confirmation' must be non-empty single-line text")

    if status == "not-started":
        if implementation:
            errors.append(
                f"{location}: not-started capability must not list implementation paths"
            )

        if tests_raw:
            errors.append(f"{location}: not-started capability must not list tests")

        if confirmation is not None:
            errors.append(
                f"{location}: not-started capability must not have a confirmation"
            )
    elif status == "provisional":
        if not implementation:
            errors.append(
                f"{location}: provisional capability needs implementation paths"
            )

        if not tests_raw:
            errors.append(f"{location}: provisional capability needs at least one test")

        if not provisional_notes:
            errors.append(f"{location}: provisional capability needs provisional_notes")

        if confirmation is not None:
            errors.append(
                f"{location}: provisional capability must not have a confirmation"
            )
    elif status == "confirmed":
        if not implementation:
            errors.append(
                f"{location}: confirmed capability needs implementation paths"
            )

        if not tests_raw:
            errors.append(f"{location}: confirmed capability needs at least one test")

        if confirmation is None:
            errors.append(f"{location}: confirmed capability needs a confirmation id")

    return raw


def _validate_confirmation(
    errors: list[str], index: int, raw: Any
) -> dict[str, Any] | None:
    """Validate one maintainer confirmation record."""
    location = f"{CONFIRMATIONS_PATH} confirmation[{index}]"

    if not isinstance(raw, dict):
        errors.append(f"{location}: must be a table")

        return None

    raw_id = raw.get("id")

    if isinstance(raw_id, str) and raw_id.strip():
        location = f"{CONFIRMATIONS_PATH} {raw_id}"

    for key in sorted(set(raw) - CONFIRMATION_KEYS):
        errors.append(f"{location}: unknown field '{key}'")

    for field in ("id", "capability", "by", "date", "evidence", "note"):
        if not _single_line_text(raw.get(field)):
            errors.append(f"{location}: '{field}' must be non-empty single-line text")

    if isinstance(raw.get("by"), str) and not GITHUB_HANDLE_PATTERN.fullmatch(
        raw["by"]
    ):
        errors.append(f"{location}: 'by' must be a GitHub handle")

    date_value = raw.get("date")

    if isinstance(date_value, str) and len(date_value) == 10:
        try:
            dt.date.fromisoformat(date_value)
        except ValueError:
            errors.append(f"{location}: 'date' must be YYYY-MM-DD")
    elif isinstance(date_value, str) and date_value:
        errors.append(f"{location}: 'date' must be YYYY-MM-DD")

    evidence = raw.get("evidence")

    if isinstance(evidence, str) and not EVIDENCE_PATTERN.fullmatch(evidence):
        errors.append(f"{location}: 'evidence' must be a GitHub issue or comment URL")

    return raw


def check_repository(root: Path) -> list[str]:
    """Return every parity ledger and confirmation validation error."""
    errors: list[str] = []
    ledger = _load_toml(errors, root, LEDGER_PATH)
    confirmations = _load_toml(errors, root, CONFIRMATIONS_PATH)

    if ledger is None or confirmations is None:
        return errors

    _check_top_level(errors, LEDGER_PATH, ledger, LEDGER_TOP_KEYS)
    _check_top_level(errors, CONFIRMATIONS_PATH, confirmations, CONFIRMATIONS_TOP_KEYS)

    capabilities_raw = ledger.get("capability")

    if not isinstance(capabilities_raw, list) or not capabilities_raw:
        errors.append(
            f"{LEDGER_PATH}: 'capability' must be a non-empty array of tables"
        )
        capabilities_raw = []

    confirmations_raw = confirmations.get("confirmation", [])

    if not isinstance(confirmations_raw, list):
        errors.append(
            f"{CONFIRMATIONS_PATH}: 'confirmation' must be an array of tables"
        )
        confirmations_raw = []

    capabilities: dict[str, dict[str, Any]] = {}

    for index, raw in enumerate(capabilities_raw):
        validated = _validate_capability(errors, root, index, raw)

        if validated is None:
            continue

        capability_id = validated.get("id")

        if not isinstance(capability_id, str) or not capability_id.strip():
            continue

        if capability_id in capabilities:
            errors.append(f"{LEDGER_PATH}: duplicate capability id '{capability_id}'")
        else:
            capabilities[capability_id] = validated

    confirmation_records: dict[str, dict[str, Any]] = {}

    for index, raw in enumerate(confirmations_raw):
        validated = _validate_confirmation(errors, index, raw)

        if validated is None:
            continue

        confirmation_id = validated.get("id")

        if not isinstance(confirmation_id, str) or not confirmation_id.strip():
            continue

        if confirmation_id in confirmation_records:
            errors.append(
                f"{CONFIRMATIONS_PATH}: duplicate confirmation id '{confirmation_id}'"
            )
        else:
            confirmation_records[confirmation_id] = validated

    for confirmation_id, confirmation in confirmation_records.items():
        capability_id = confirmation.get("capability")
        capability = (
            capabilities.get(capability_id) if isinstance(capability_id, str) else None
        )

        if not isinstance(capability_id, str) or capability is None:
            errors.append(
                f"{CONFIRMATIONS_PATH} {confirmation_id}: capability '{capability_id}' does not exist"
            )
        elif capability.get("status") != "confirmed":
            errors.append(
                f"{CONFIRMATIONS_PATH} {confirmation_id}: capability '{capability_id}' is not confirmed"
            )

    for capability_id, capability in capabilities.items():
        if capability.get("status") != "confirmed":
            continue

        confirmation_id = capability.get("confirmation")

        if not isinstance(confirmation_id, str):
            continue

        confirmation = confirmation_records.get(confirmation_id)

        if confirmation is None:
            errors.append(
                f"{LEDGER_PATH} {capability_id}: confirmation '{confirmation_id}' does not exist"
            )
        elif confirmation.get("capability") != capability_id:
            errors.append(
                f"{LEDGER_PATH} {capability_id}: confirmation '{confirmation_id}' names another capability"
            )

    return errors


def closure_errors(root: Path) -> list[str]:
    """Return first-slice closure errors for not-started capabilities."""
    errors: list[str] = []
    ledger = _load_toml(errors, root, LEDGER_PATH)

    if ledger is None:
        return errors

    capabilities_raw = ledger.get("capability")

    if not isinstance(capabilities_raw, list) or not capabilities_raw:
        errors.append(f"{LEDGER_PATH}: closure requires a non-empty capability array")

        return errors

    for index, raw in enumerate(capabilities_raw):
        if not isinstance(raw, dict):
            continue

        capability_id = raw.get("id", f"capability[{index}]")

        if raw.get("status") == "not-started":
            errors.append(
                f"{LEDGER_PATH} {capability_id}: closure cannot include not-started capabilities"
            )

    return errors


def main(argv: list[str] | None = None) -> int:
    """Run the parity checker against a repository root."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--root",
        type=Path,
        default=Path.cwd(),
        help="repository root containing parity/ledger.toml",
    )
    parser.add_argument(
        "--closure",
        action="store_true",
        help="also require every seeded capability to be provisional or confirmed",
    )
    args = parser.parse_args(argv)
    errors = check_repository(args.root)

    if args.closure:
        errors.extend(closure_errors(args.root))

    if errors:
        for error in errors:
            print(error, file=sys.stderr)

        return 1

    if args.closure:
        print("parity closure: ok")
    else:
        print("parity: ok")

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
