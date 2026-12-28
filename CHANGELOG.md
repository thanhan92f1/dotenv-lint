# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0] - 2026-12-28

### Added

- Tolerant `.env` parser: comments, `export`, unquoted values with inline
  comments, single/double/backtick quotes, escapes and multi-line values.
- 15 checks with stable codes (syntax, keys, duplicates, whitespace, BOM,
  CRLF, missing/extra keys against an example file).
- CLI with text and JSON output, `--strict`, `--ignore`, `--list-keys`
  (masked values), `--list-codes` and standard input support.
- Release binaries for Linux (musl), macOS and Windows.

[Unreleased]: https://github.com/thanhan92f1/dotenv-lint/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/thanhan92f1/dotenv-lint/releases/tag/v0.1.0
