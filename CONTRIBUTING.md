# Contributing

Thank you for looking at Billwright.

## Never post real documents

Invoices, statements, receipts, backups and logbooks contain other people's data. **Do not attach them to an issue or a pull request, not even a screenshot.** Replace names, numbers and amounts with invented ones first. Tax numbers in the repository are chosen so that they cannot belong to anyone, for example `DE999000001`.

## Reporting a problem

Use the [bug form](https://github.com/fabwaseem/billwright/issues/new/choose). Say what you did, what you expected and what happened. Security problems go through [SECURITY.md](SECURITY.md) instead.

If a statement is read wrongly, the most helpful thing is the header line and two invented rows in the same layout.

## Suggesting something

Open an idea first when the change is larger than a fix, so that nobody works for nothing. Two things will not be added: telemetry, and a cloud that the app needs in order to work.

For tax rules, please link the law or the official form. "My other program does it this way" is not enough.

## Code

1. Follow [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) to build and test.
2. Keep a change small and add a test that fails without it.
3. Amounts are decimals from Rust. Never calculate money in TypeScript or with floating point numbers.
4. Run the checks listed in DEVELOPMENT.md before you open the pull request.
5. New source files start with the licence notice: `node scripts/check-headers.mjs --fix`.

By contributing you agree that your work is published under AGPL-3.0-only.

Everyone here follows the [code of conduct](CODE_OF_CONDUCT.md).
