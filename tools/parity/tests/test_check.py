"""Tests for the offline parity ledger checker."""

from __future__ import annotations

import io
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path

from tools.parity.check import check_repository, closure_errors, main

BASIC_CAPABILITY = """\
schema = 1

[[capability]]
id = "formats.test.reader"
title = "Test reader"
area = "formats"
status = "not-started"
summary = "Reads synthetic test data."
source_refs = ["research:4"]
"""

PROVISIONAL_CAPABILITY = """\
schema = 1

[[capability]]
id = "formats.test.reader"
title = "Test reader"
area = "formats"
status = "provisional"
summary = "Reads synthetic test data."
source_refs = ["research:4"]
implementation = ["src/lib.rs"]
tests = [{ tier = "unit", reference = "src/lib.rs::reader_reads_header" }]
provisional_notes = ["Maintainer playtest pending."]
"""

CONFIRMED_CAPABILITY = """\
schema = 1

[[capability]]
id = "formats.test.reader"
title = "Test reader"
area = "formats"
status = "confirmed"
summary = "Reads synthetic test data."
source_refs = ["research:4"]
implementation = ["src/lib.rs"]
tests = [{ tier = "unit", reference = "src/lib.rs::reader_reads_header" }]
confirmation = "confirmation-one"
"""

CONFIRMATION = """\
schema = 1

[[confirmation]]
id = "confirmation-one"
capability = "formats.test.reader"
by = "maintainer"
date = "2026-12-18"
evidence = "https://github.com/harzowl/igix/issues/1#issuecomment-1"
note = "Maintainer playtest passed."
"""


class ParityCheckerTests(unittest.TestCase):
    """Exercise valid records and malformed ledger cases."""

    def make_repo(
        self, ledger: str, confirmation: str = "schema = 1\n", source: str | None = None
    ) -> tuple[tempfile.TemporaryDirectory[str], Path]:
        directory = tempfile.TemporaryDirectory()
        root = Path(directory.name)
        (root / "parity").mkdir()
        (root / "parity" / "ledger.toml").write_text(ledger, encoding="utf-8")
        (root / "parity" / "confirmations.toml").write_text(
            confirmation, encoding="utf-8"
        )

        if source is not None:
            (root / "src").mkdir()
            (root / "src" / "lib.rs").write_text(source, encoding="utf-8")

        return directory, root

    def test_not_started_seed_is_valid(self) -> None:
        directory, root = self.make_repo(BASIC_CAPABILITY)

        with directory:
            self.assertEqual(check_repository(root), [])

    def test_provisional_requires_existing_implementation_and_test(self) -> None:
        directory, root = self.make_repo(
            PROVISIONAL_CAPABILITY, source="fn reader_reads_header() {}\n"
        )

        with directory:
            self.assertEqual(check_repository(root), [])

    def test_provisional_missing_evidence_is_rejected(self) -> None:
        directory, root = self.make_repo(PROVISIONAL_CAPABILITY)

        with directory:
            errors = check_repository(root)

        self.assertTrue(any("implementation path" in error for error in errors))
        self.assertTrue(any("test source" in error for error in errors))

    def test_confirmed_requires_matching_confirmation(self) -> None:
        directory, root = self.make_repo(
            CONFIRMED_CAPABILITY,
            CONFIRMATION,
            source="fn reader_reads_header() {}\n",
        )

        with directory:
            self.assertEqual(check_repository(root), [])

    def test_confirmed_without_confirmation_is_rejected(self) -> None:
        directory, root = self.make_repo(
            CONFIRMED_CAPABILITY, source="fn reader_reads_header() {}\n"
        )

        with directory:
            errors = check_repository(root)

        self.assertTrue(any("confirmation" in error for error in errors))

    def test_orphan_confirmation_is_rejected(self) -> None:
        directory, root = self.make_repo(BASIC_CAPABILITY, CONFIRMATION)

        with directory:
            errors = check_repository(root)

        self.assertTrue(any("is not confirmed" in error for error in errors))

    def test_duplicate_and_unknown_fields_are_rejected(self) -> None:
        ledger = (
            BASIC_CAPABILITY
            + """

extra = "bad"

[[capability]]
id = "formats.test.reader"
title = "Duplicate"
area = "formats"
status = "not-started"
summary = "Duplicate capability."
source_refs = ["research:4"]
"""
        )
        directory, root = self.make_repo(ledger)

        with directory:
            errors = check_repository(root)

        self.assertTrue(any("unknown field 'extra'" in error for error in errors))
        self.assertTrue(any("duplicate capability id" in error for error in errors))

    def test_bad_test_symbol_and_path_are_rejected(self) -> None:
        ledger = PROVISIONAL_CAPABILITY.replace(
            "src/lib.rs::reader_reads_header", "src/lib.rs::missing_test"
        )
        directory, root = self.make_repo(ledger, source="fn reader_reads_header() {}\n")

        with directory:
            errors = check_repository(root)

        self.assertTrue(any("was not found" in error for error in errors))

    def test_closure_rejects_not_started_capability(self) -> None:
        directory, root = self.make_repo(BASIC_CAPABILITY)

        with directory:
            errors = closure_errors(root)

        self.assertEqual(
            errors,
            [
                "parity/ledger.toml formats.test.reader: closure cannot include not-started capabilities"
            ],
        )

    def test_closure_accepts_provisional_capability(self) -> None:
        directory, root = self.make_repo(
            PROVISIONAL_CAPABILITY, source="fn reader_reads_header() {}\n"
        )

        with directory:
            self.assertEqual(closure_errors(root), [])

            stdout = io.StringIO()
            stderr = io.StringIO()

            with redirect_stdout(stdout), redirect_stderr(stderr):
                self.assertEqual(main(["--root", str(root), "--closure"]), 0)

            self.assertEqual(stdout.getvalue().strip(), "parity closure: ok")
            self.assertEqual(stderr.getvalue(), "")

    def test_cli_reports_success_and_failure(self) -> None:
        directory, root = self.make_repo(BASIC_CAPABILITY)

        with directory:
            stdout = io.StringIO()
            stderr = io.StringIO()

            with redirect_stdout(stdout), redirect_stderr(stderr):
                self.assertEqual(main(["--root", str(root)]), 0)

            self.assertEqual(stdout.getvalue().strip(), "parity: ok")
            self.assertEqual(stderr.getvalue(), "")

            (root / "parity" / "ledger.toml").write_text(
                "schema = 2\n", encoding="utf-8"
            )
            stdout = io.StringIO()
            stderr = io.StringIO()

            with redirect_stdout(stdout), redirect_stderr(stderr):
                self.assertEqual(main(["--root", str(root)]), 1)

            self.assertIn("schema must be 1", stderr.getvalue())


if __name__ == "__main__":
    unittest.main()
