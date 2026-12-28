# Security policy

## Supported versions

Only the latest released version receives fixes.

## Reporting a vulnerability

Please do **not** open a public issue for security problems.
Report them privately through GitHub's
[private vulnerability reporting](https://github.com/thanhan92f1/dotenv-lint/security/advisories/new)
("Security" tab, "Report a vulnerability").

dotenv-lint reads files that usually contain secrets. Any way to make it print,
log or serialize a value (or part of one) is a security issue, as are crashes or
hangs on crafted input.
