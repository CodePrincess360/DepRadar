---
name: Contract issue
about: Report a bug or request a change in the Soroban contracts
title: "[contract] "
labels: contract
---

## What happened

<!-- A clear and concise description of the bug or the change you want. -->

## Expected behavior

<!-- What should happen instead? -->

## Steps to reproduce

1.
2.
3.

## Affected contract

<!-- Which contract(s) does this touch? -->

- [ ] `contracts/deprader_router`
- [ ] Other (please specify):

## Environment

- Commit / branch:
- `rustc --version`:
- wasm target (`rustup target list --installed`):

## Definition of Done

- [ ] Fix or change implemented
- [ ] `cargo test -p deprader-router` passes
- [ ] `cargo build -p deprader-router --target wasm32v1-none --release` succeeds
- [ ] `PROGRESS.md` entry added
- [ ] Checked against [CONTRIBUTING.md](../../CONTRIBUTING.md) and [SECURITY.md](../../SECURITY.md)