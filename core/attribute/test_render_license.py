"""Regression tests for the third-party license Markdown renderer."""

from __future__ import annotations

import tempfile
import unittest
from pathlib import Path

from render_license import dependency_rows, format_license, render


class FormatLicenseTests(unittest.TestCase):
    def test_formats_spdx_operators_and_parentheses(self) -> None:
        self.assertEqual(
            format_license("(Apache-2.0 OR MIT) AND BSD-3-Clause"),
            "( [Apache-2.0](#Apache-20) OR [MIT](#MIT) ) AND [BSD-3-Clause](#BSD-3-Clause)",
        )

    def test_formats_license_exceptions(self) -> None:
        self.assertEqual(
            format_license("MIT WITH LLVM-exception"),
            "[MIT](#MIT) WITH [LLVM-exception](#LLVM-exception)",
        )

    def test_accepts_legacy_slash_separated_licenses(self) -> None:
        self.assertEqual(
            format_license("MIT/Apache-2.0"),
            "[MIT](#MIT) OR [Apache-2.0](#Apache-20)",
        )


class DependencyRowsTests(unittest.TestCase):
    def test_keeps_dependencies_without_repositories_and_maps_nihav(self) -> None:
        rows = dependency_rows(
            {
                "dependencies": [
                    {
                        "name": "no_repository",
                        "version": "1.0.0",
                        "license": "MIT",
                        "authors": ["Example author"],
                    },
                    {
                        "name": "nihav_core",
                        "version": "0.1.0",
                        "license": "MPL-2.0",
                        "repository": "https://github.com/ruffle-rs/ruffle",
                    },
                    {
                        "name": "ruffle_internal",
                        "version": "0.1.0",
                        "license": "MIT",
                        "repository": "https://github.com/ruffle-rs/ruffle",
                    },
                    {
                        "name": "internal_helper",
                        "version": "0.1.0",
                        "license": "MIT",
                        "repository": "https://github.com/ruffle-rs/ruffle",
                    },
                ]
            }
        )

        self.assertEqual(len(rows), 2)
        self.assertIn("| no_repository | [MIT](#MIT) | Example author |", rows)
        self.assertIn(
            "[nihav-vp6](https://github.com/ruffle-rs/nihav-vp6)", rows[0]
        )
        self.assertNotIn("ruffle_internal", "\n".join(rows))
        self.assertNotIn("internal_helper", "\n".join(rows))

    def test_lists_each_crate_name_only_once(self) -> None:
        rows = dependency_rows(
            {
                "dependencies": [
                    {
                        "name": "duplicate",
                        "version": "2.0.0",
                        "license": "MIT",
                        "repository": "https://example.com/duplicate",
                    },
                    {
                        "name": "duplicate",
                        "version": "1.0.0",
                        "license": "MIT",
                        "repository": "https://example.com/duplicate",
                    },
                ]
            }
        )

        self.assertEqual(len(rows), 1)


class RenderTests(unittest.TestCase):
    def test_renders_license_files_without_an_exceptions_directory(self) -> None:
        with tempfile.TemporaryDirectory() as temporary_directory:
            root = Path(temporary_directory)
            template = root / "LICENSE.md"
            metadata = root / "dependencies.toml"
            licenses = root / "licenses"
            licenses.mkdir()
            (licenses / "MIT").write_text("MIT license text\n", encoding="utf-8")
            template.write_text(
                "Project license text\n\n# Third-Party Libraries\nOld table\n",
                encoding="utf-8",
            )
            metadata.write_text(
                '[[dependencies]]\nname = "example"\nversion = "1.0.0"\nlicense = "MIT"\n',
                encoding="utf-8",
            )

            output = render(template, metadata, licenses)

        self.assertTrue(output.startswith("Project license text\n"))
        self.assertIn("| example |", output)
        self.assertIn("## MIT", output)
        self.assertIn("MIT license text", output)
        self.assertTrue(output.endswith("\n"))

    def test_rejects_templates_without_the_expected_heading(self) -> None:
        with tempfile.TemporaryDirectory() as temporary_directory:
            root = Path(temporary_directory)
            template = root / "LICENSE.md"
            metadata = root / "dependencies.toml"
            licenses = root / "licenses"
            template.write_text("No attribution heading\n", encoding="utf-8")
            metadata.write_text("", encoding="utf-8")

            with self.assertRaises(ValueError):
                render(template, metadata, licenses)


if __name__ == "__main__":
    unittest.main()
