# Issue #395 — Fail CI if the Contract WASM Grows Past a Size Budget

## Problem

The `contract-wasm` CI job builds `deprader_router` for `wasm32v1-none` and
exits successfully as long as the build compiles. It never checks the size of
the produced binary. Soroban has a hard on-chain upload limit (currently
65,536 bytes for optimised WASM) and an effective performance cliff well before
that. Nothing stops a PR from accidentally pulling in a dependency or enabling
a feature that inflates the binary past a safe threshold — the merge would go
green and the problem would only surface at deploy time.

## Goal

Add a size-check step to the existing `contract-wasm` CI job that reads the
size of the compiled WASM, compares it against a budget constant, and fails
the job with a clear message if the binary exceeds it. The check must require
no new tooling beyond what already runs in CI.

## Affected Files

| File | Change |
|---|---|
| `.github/workflows/ci.yml` | Add size-check step to `contract-wasm` job |
| `contracts/deprader_router/wasm-size-budget` | New file containing the budget in bytes |
| `PROGRESS.md` | Add entry |

## Design

### Where the WASM lands

The release build output path is:

```
target/wasm32v1-none/release/deprader_router.wasm
```

This is the file that matters for deployment. The unoptimised debug build is
irrelevant for size tracking.

### Budget file

Store the budget as a plain integer in a checked-in file so reviewers can see
it change in PRs and contributors know where to look:

```
contracts/deprader_router/wasm-size-budget
```

Content (a single number, bytes):

```
65536
```

Adjust this initial value to the first measured size, rounded up to the
nearest comfortable boundary. The recommended approach:

1. Run the release WASM build locally: `cargo build -p deprader-router --target wasm32v1-none --release --locked`
2. Check the size: `wc -c < target/wasm32v1-none/release/deprader_router.wasm`
3. Set the budget to that size plus a 20 % headroom, rounded up to the nearest
   512 bytes. This keeps the guard close enough to be meaningful while leaving
   room for incidental growth from future feature work.

### CI step

Add a `Check WASM size` step immediately after the existing build step in the
`contract-wasm` job:

```yaml
- name: Check WASM size
  run: |
    WASM=target/wasm32v1-none/release/deprader_router.wasm
    BUDGET=$(cat contracts/deprader_router/wasm-size-budget)
    SIZE=$(wc -c < "$WASM")
    echo "WASM size: $SIZE bytes (budget: $BUDGET bytes)"
    if [ "$SIZE" -gt "$BUDGET" ]; then
      echo "::error::deprader_router.wasm ($SIZE bytes) exceeds the size budget ($BUDGET bytes)."
      echo "::error::Reduce binary size or update contracts/deprader_router/wasm-size-budget with justification."
      exit 1
    fi
```

No new actions or packages are required. `wc` is available on all
`ubuntu-latest` runners. The `::error::` annotations appear inline in the
GitHub Actions summary.

### Full updated `contract-wasm` job

```yaml
contract-wasm:
  name: Build contract (wasm)
  runs-on: ubuntu-latest
  steps:
    - uses: actions/checkout@v4
    - uses: dtolnay/rust-toolchain@stable
      with:
        targets: wasm32v1-none
    - uses: Swatinem/rust-cache@v2
    - name: Build deprader_router
      run: cargo build -p deprader-router --target wasm32v1-none --release --locked
    - name: Check WASM size
      run: |
        WASM=target/wasm32v1-none/release/deprader_router.wasm
        BUDGET=$(cat contracts/deprader_router/wasm-size-budget)
        SIZE=$(wc -c < "$WASM")
        echo "WASM size: $SIZE bytes (budget: $BUDGET bytes)"
        if [ "$SIZE" -gt "$BUDGET" ]; then
          echo "::error::deprader_router.wasm ($SIZE bytes) exceeds the size budget ($BUDGET bytes)."
          echo "::error::Reduce binary size or update contracts/deprader_router/wasm-size-budget with justification."
          exit 1
        fi
```

## Acceptance Criteria Mapping

| Criterion | How it is met |
|---|---|
| CI fails when WASM exceeds the budget | `exit 1` branch with `::error::` annotation |
| Budget is visible and reviewable | `contracts/deprader_router/wasm-size-budget` checked-in file |
| No new tooling required | `wc` is available on `ubuntu-latest` |
| `cargo fmt`, `clippy -D warnings`, `cargo test --workspace` | Existing jobs — unchanged |
| `PROGRESS.md` entry + `Closes #395` in PR | Required before merge |

## Implementation Checklist

- [ ] Run the release WASM build locally and measure the output size
- [ ] Create `contracts/deprader_router/wasm-size-budget` with the computed budget
- [ ] Add the `Check WASM size` step to `.github/workflows/ci.yml`
- [ ] Open a draft PR, verify the new step passes on the current binary
- [ ] Add PROGRESS.md entry — closes #395

## Notes

- **Intentional increases:** When a feature genuinely requires more space,
  update `wasm-size-budget` in the same PR with a comment in the PR description
  explaining the tradeoff. This keeps the guard meaningful rather than silently
  drifting upward.
- **`stellar contract optimize`:** Soroban's CLI optimizer (which uses
  `wasm-opt`) can shrink binaries significantly. If the initial budget is tight,
  consider running the optimizer in CI and measuring the optimised size instead.
  Add that step between the build and the size check, and update the budget
  accordingly. This is optional for the initial implementation.
- **`wc -c <`:** The `< file` redirect avoids `wc` printing the filename
  alongside the count, ensuring `SIZE` captures a bare integer.
- Do not use `du` — it reports disk block usage, not file byte count, and will
  round up to the filesystem block size.
