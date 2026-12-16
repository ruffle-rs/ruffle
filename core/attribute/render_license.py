#!/usr/bin/env python3
"""Render the root LICENSE.md from cargo-attribution's metadata."""

from __future__ import annotations

import argparse
import tempfile
import tomllib
from pathlib import Path

THIRD_PARTY_HEADING = "# Third-Party Libraries"
SPDX_OPERATORS = {"AND", "OR", "WITH"}
FENCE = chr(96) * 3


def markdown_cell(value: str) -> str:
    return " ".join(value.split()).replace("|", chr(92) + "|")


def license_anchor(identifier: str) -> str:
    return "".join(char for char in identifier if char.isalnum() or char in "_-")


def format_license(expression: str | None) -> str:
    if not expression:
        return ""
    expression = expression.strip()
    if "/" in expression:
        expression = " OR ".join(part.strip() for part in expression.split("/"))
    tokens = expression.replace("(", " ( ").replace(")", " ) ").split()
    return " ".join(
        token
        if token in SPDX_OPERATORS or token in {"(", ")"}
        else f"[{token}](#{license_anchor(token)})"
        for token in tokens
    )


def dependency_rows(metadata: dict) -> list[str]:
    rows: dict[str, str] = {}
    dependencies = metadata.get("dependencies", [])
    dependencies = sorted(
        dependencies,
        key=lambda item: (
            str(item.get("name", "")).casefold(),
            str(item.get("name", "")),
            str(item.get("version", "")),
        ),
    )

    for dependency in dependencies:
        name = str(dependency.get("name", ""))
        repository = dependency.get("repository")
        if not name or name.lower().startswith(("ruffle", "h263-rs")):
            continue

        notices = dependency.get("notices") or dependency.get("authors") or []
        notes = "; ".join(str(note) for note in notices)
        license_markdown = format_license(dependency.get("license"))

        if name == "nihav_core":
            name = "nihav-vp6"
            repository = "https://github.com/ruffle-rs/nihav-vp6"
            license_markdown = format_license("MIT")
        elif repository and repository.rstrip("/") == "https://github.com/ruffle-rs/ruffle":
            continue

        library = f"[{markdown_cell(name)}]({repository})" if repository else markdown_cell(name)
        rows.setdefault(
            name,
            f"| {library} | {markdown_cell(license_markdown)} | {markdown_cell(notes)} |",
        )

    return [rows[name] for name in sorted(rows, key=lambda item: (item.casefold(), item))]


def append_license_files(lines: list[str], directory: Path, *, required: bool = True) -> None:
    if not directory.is_dir():
        if required:
            raise FileNotFoundError(f"Missing generated license directory: {directory}")
        return

    for license_file in sorted(directory.iterdir(), key=lambda path: path.name.casefold()):
        if license_file.is_file():
            lines.extend(
                [
                    f"## {license_file.name}",
                    "",
                    FENCE,
                    license_file.read_text(encoding="utf-8").rstrip(chr(10)),
                    FENCE,
                    "",
                ]
            )


def render(template_path: Path, metadata_path: Path, licenses_path: Path) -> str:
    template = template_path.read_text(encoding="utf-8")
    if THIRD_PARTY_HEADING not in template:
        raise ValueError(f"{template_path} does not contain {THIRD_PARTY_HEADING!r}")

    header = template.split(THIRD_PARTY_HEADING, maxsplit=1)[0].rstrip(chr(10))
    with metadata_path.open("rb") as metadata_file:
        metadata = tomllib.load(metadata_file)

    lines = [
        header,
        "",
        THIRD_PARTY_HEADING,
        "",
        "Ruffle depends on third-party libraries with compatible licenses.",
        "",
        "| Library Name | License | Authors/Notes |",
        "|-|-|-|",
        *dependency_rows(metadata),
        "",
        "# Licenses of Third-Party Libraries",
        "",
    ]
    append_license_files(lines, licenses_path)
    append_license_files(lines, licenses_path / "exceptions", required=False)
    return chr(10).join(lines).rstrip(chr(10)) + chr(10)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("template", type=Path, help="Existing LICENSE.md project license header")
    parser.add_argument("metadata", type=Path, help="cargo-attribution dependencies.toml")
    parser.add_argument("licenses", type=Path, help="cargo-attribution licenses directory")
    args = parser.parse_args()

    generated = render(args.template, args.metadata, args.licenses)
    original_mode = args.template.stat().st_mode & 0o777
    temporary_path: Path | None = None
    try:
        with tempfile.NamedTemporaryFile(
            mode="w",
            encoding="utf-8",
            newline=chr(10),
            dir=args.template.parent,
            delete=False,
        ) as temporary:
            temporary.write(generated)
            temporary_path = Path(temporary.name)
        temporary_path.chmod(original_mode)
        temporary_path.replace(args.template)
    finally:
        if temporary_path is not None and temporary_path.exists():
            temporary_path.unlink()


if __name__ == "__main__":
    main()
