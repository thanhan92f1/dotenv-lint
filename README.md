# dotenv-lint

[![CI](https://github.com/thanhan92f1/dotenv-lint/actions/workflows/ci.yml/badge.svg)](https://github.com/thanhan92f1/dotenv-lint/actions/workflows/ci.yml)

Lint `.env` files before they break a deploy: syntax errors, duplicate and
invalid keys, quoting mistakes, whitespace traps and drift against
`.env.example`. **Values are never printed** — not in messages, not in JSON,
not with `--list-keys` — so the output is safe to paste into CI logs and
tickets.

```console
$ dotenv-lint .env --example .env.example
.env:0: error[missing-key]: DATABASE_URL is defined in the example file (line 2) but missing here
.env:2: warning[space-around-equals]: whitespace around '=' for API_TOKEN; shells and some loaders reject it
.env:3: warning[duplicate-key]: API_TOKEN is already defined on line 2; loaders disagree on which one wins
.env:4: warning[lowercase-key]: db_host contains lowercase letters; environment variables are conventionally upper case
.env:5: warning[unquoted-whitespace]: value of MOTD contains whitespace but is not quoted
.env:6: error[invalid-line]: expected KEY=VALUE, a comment or a blank line
1 file(s) checked: 2 error(s), 4 warning(s)
```

## Install

Download a binary for Linux (static musl), macOS or Windows from the
[releases page](https://github.com/thanhan92f1/dotenv-lint/releases), or build
from source with Rust 1.80+:

```sh
cargo install --git https://github.com/thanhan92f1/dotenv-lint --tag v0.1.0
```

## Usage

```sh
dotenv-lint                                  # checks ./.env
dotenv-lint .env .env.production --example .env.example
cat .env | dotenv-lint -                     # standard input
dotenv-lint --format json .env               # machine-readable
dotenv-lint --strict .env                    # warnings fail the build too
dotenv-lint --ignore lowercase-key .env      # silence one check
dotenv-lint --list-keys .env                 # KEY=****** (12 chars)
dotenv-lint --list-codes                     # every check and its severity
```

Exit status: `0` no errors, `1` errors found (or warnings with `--strict`),
`2` usage or I/O error.

### In CI

```yaml
- name: Check environment template
  run: dotenv-lint deploy/.env.staging --example .env.example --strict
```

### As a pre-commit hook

```sh
#!/bin/sh
exec dotenv-lint --strict .env.example
```

## Checks

| Code | Severity | Meaning |
| --- | --- | --- |
| `invalid-line` | error | not a comment, blank line or `KEY=VALUE` |
| `invalid-key` | error | key is not `[A-Za-z_][A-Za-z0-9_]*` |
| `unterminated-quote` | error | quoted value is never closed |
| `trailing-characters` | error | text after the closing quote |
| `missing-key` | error | key from `--example` is missing |
| `duplicate-key` | warning | key defined more than once |
| `unquoted-whitespace` | warning | `A=two words` (shells split it) |
| `space-around-equals` | warning | `A = 1` |
| `trailing-whitespace` | warning | invisible spaces at the end of a line |
| `lowercase-key` | warning | `db_host=...` |
| `extra-key` | warning | key not present in `--example` |
| `byte-order-mark` | warning | UTF-8 BOM glued onto the first key |
| `crlf-line-endings` | warning | values may end with `\r` |
| `empty-value` | info | `KEY=` |
| `missing-final-newline` | info | last line has no newline |

## Supported syntax

The common dialect shared by docker compose, python-dotenv, dotenv (Node) and
godotenv: `#` comments, optional `export` prefix, unquoted values with
` # inline comments`, single quotes (literal), double quotes (with `\n`,
`\t`, `\"` escapes), backticks, and multi-line quoted values such as PEM keys.

## Library

```rust
use dotenv_lint::{lint, Severity};

let report = lint("A=1\nA=2\n", Some("A=\nB=\n"));
assert_eq!(report.max_severity(), Some(Severity::Error)); // B is missing
```

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option.
