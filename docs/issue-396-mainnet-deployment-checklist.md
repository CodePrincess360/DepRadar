# Issue #396 — Mainnet Deployment Checklist

## Problem

The repository documents how to build and test the contract, but nothing
describes what must be done before and after deploying to Stellar mainnet. The
steps are non-trivial: generating a fresh admin identity, funding it,
building the optimised WASM, uploading the contract code, instantiating it,
initialising it with the admin, and verifying the on-chain state. Without a
written checklist, each deployment risks missing a step (e.g. forgetting to
rotate the admin away from the deploy keypair) or using the wrong network flag.

## Goal

Add `docs/mainnet-deployment.md` — a step-by-step checklist an operator can
follow from a clean machine to a live, initialised mainnet contract. It must
cover prerequisites, the build, deploy, and verification commands, and the
post-deploy security actions (admin rotation, confirming token balances,
alerting).

## Affected Files

| File | Change |
|---|---|
| `docs/mainnet-deployment.md` | New file — the checklist |
| `PROGRESS.md` | Add entry |

## Document Structure

The checklist should be written as a GitHub-flavoured Markdown file with
checkboxes (`- [ ]`) so operators can track progress inline. Organise it into
the sections below.

---

### 1. Prerequisites

```markdown
- [ ] Rust stable toolchain installed (`rustup show`)
- [ ] `wasm32v1-none` target installed (`rustup target list --installed`)
- [ ] Stellar CLI installed and on `$PATH` (`stellar --version`)
- [ ] `wasm-opt` available if running the optimizer step (`wasm-opt --version`)
- [ ] Mainnet XLM available in the deploy account (minimum ~10 XLM for fees and
      reserve; check current fees at https://developers.stellar.org/docs/learn/fundamentals/fees-resource-limits-metering)
```

---

### 2. Generate a Fresh Admin Identity

```markdown
- [ ] Generate a new keypair — do **not** reuse an existing identity or any
      testnet key:
      `stellar keys generate deprader-admin-mainnet`
- [ ] Fund the account with at least 1 XLM base reserve + expected operation fees.
- [ ] Record the public key: `stellar keys address deprader-admin-mainnet`
- [ ] Store the secret key in a hardware wallet or secrets manager. Do not
      write it to disk in plaintext.
```

---

### 3. Build the Optimised WASM

```markdown
- [ ] Clean previous build artefacts:
      `cargo clean -p deprader-router`
- [ ] Build the release WASM:
      `cargo build -p deprader-router --target wasm32v1-none --release --locked`
- [ ] (Optional but recommended) Run the Soroban optimizer:
      `stellar contract optimize --wasm target/wasm32v1-none/release/deprader_router.wasm`
      This writes `deprader_router.optimized.wasm` alongside the original.
- [ ] Record the binary size and confirm it is within the budget in
      `contracts/deprader_router/wasm-size-budget`.
- [ ] Compute and record the SHA-256 hash for audit:
      `sha256sum target/wasm32v1-none/release/deprader_router.wasm`
```

---

### 4. Upload the Contract Code

```markdown
- [ ] Upload the WASM to mainnet (this stores the code; it does not create an
      instance):
      ```
      stellar contract upload \
        --wasm target/wasm32v1-none/release/deprader_router.wasm \
        --source deprader-admin-mainnet \
        --network mainnet
      ```
- [ ] Record the returned WASM hash — you will need it for the next step.
```

---

### 5. Deploy (Instantiate) the Contract

```markdown
- [ ] Deploy a new contract instance using the uploaded WASM hash:
      ```
      stellar contract deploy \
        --wasm-hash <WASM_HASH_FROM_STEP_4> \
        --source deprader-admin-mainnet \
        --network mainnet
      ```
- [ ] Record the returned contract ID (a `C…` address).
- [ ] Update `client/src/index.ts` and `frontend/src/config.ts` with the new
      contract ID and set `NETWORK=mainnet`.
```

---

### 6. Initialize the Contract

```markdown
- [ ] Call `initialize` with the admin address:
      ```
      stellar contract invoke \
        --id <CONTRACT_ID> \
        --source deprader-admin-mainnet \
        --network mainnet \
        -- initialize \
        --admin $(stellar keys address deprader-admin-mainnet)
      ```
- [ ] Confirm `get_admin` returns the expected address:
      ```
      stellar contract invoke \
        --id <CONTRACT_ID> \
        --network mainnet \
        -- get_admin
      ```
```

---

### 7. Post-Deploy Security Actions

```markdown
- [ ] If the deploy keypair should not be the long-term admin, rotate it
      immediately using the two-step process:
      1. Propose the permanent admin:
         `stellar contract invoke … -- propose_admin --new_admin <PERMANENT_ADMIN>`
      2. Accept from the permanent admin:
         `stellar contract invoke … --source <PERMANENT_ADMIN> -- accept_admin`
      3. Verify: `get_admin` returns the permanent admin and `get_pending_admin`
         returns `None`.
- [ ] Revoke or secure the deploy keypair. Do not leave it funded and
      accessible indefinitely.
- [ ] Verify `bounty_count` returns `0` — no bounties should exist yet.
- [ ] Announce the contract ID and WASM hash in the project's public channels
      so the community can verify source-code reproducibility.
```

---

### 8. Smoke Test on Mainnet

```markdown
- [ ] Create one test bounty with a minimal amount using a funded creator account.
- [ ] Submit a test claim from a separate account.
- [ ] Release the bounty to the claim and confirm the token transfer appears in
      the Stellar explorer (e.g. https://stellar.expert).
- [ ] Verify the event log on the explorer shows `created`, `claimed`, and
      `released` topics.
- [ ] Cancel no-longer-needed test bounties to recover the locked funds.
```

---

## Acceptance Criteria Mapping

| Criterion | How it is met |
|---|---|
| Step-by-step checklist from clean machine to live contract | All eight sections above |
| Admin rotation covered | Section 7 — two-step rotation with example commands |
| Build, upload, instantiate, initialize commands included | Sections 3–6 |
| Verification steps included | Sections 6, 7, 8 |
| `PROGRESS.md` entry + `Closes #396` in PR | Required before merge |

## Implementation Checklist

- [ ] Create `docs/mainnet-deployment.md` using the structure above
- [ ] Fill in any project-specific values (network passphrase, Stellar CLI
      version requirement, XLM reserve amounts current as of the PR date)
- [ ] Confirm all `stellar contract invoke` command flags match the installed
      CLI version (`stellar --version`) — flag names have changed across releases
- [ ] Add PROGRESS.md entry — closes #396

## Notes

- **Testnet parity:** The commands here use `--network mainnet`. To dry-run
  them, substitute `--network testnet` and a funded testnet account
  (`stellar keys generate … --network testnet --fund`). The contract
  behaviour is identical; only fees and the network passphrase differ.
- **Never commit secret keys.** `.gitignore` already excludes `.stellar/`,
  `.soroban/`, and `**/identity/*.toml`. The checklist should reiterate this
  prominently.
- **WASM reproducibility:** The `--locked` flag in the build command pins
  all Cargo dependencies to `Cargo.lock`. Anyone can reproduce the same binary
  from the same commit with the same Rust toolchain version.
- **Fee estimation:** Soroban fees depend on resource usage (CPU instructions,
  memory, ledger I/O). `stellar contract invoke --fee` can set a maximum;
  the CLI will simulate and report the actual fee before submitting.
