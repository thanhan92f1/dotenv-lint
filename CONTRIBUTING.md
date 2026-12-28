# Contributing

Thanks for your interest in improving dotenv-lint!

## Ground rules

* Open an issue first for larger changes so the approach can be discussed.
* Diagnostic codes are part of the interface; do not rename them.
* No message, JSON field or listing may ever contain a value from the file.
  The test `messages_never_contain_values` guards this; extend it for new checks.
* Every behaviour change needs a test.

## Development

```sh
cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo test
```

## Commit style

Write descriptive commit messages in the imperative mood and add an entry to
`CHANGELOG.md` under `[Unreleased]`.
