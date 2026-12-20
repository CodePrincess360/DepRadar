# Issue #394 — Test Storage TTL Extension

## Problem

The contract's `set_persistent` and `get_persistent` helpers always call
`extend_ttl` to bump entries whenever they are written or read during a
state-changing call. `bump_instance` does the same for the instance store.
Both are real on-chain safety nets: Stellar archives ledger entries whose TTL
reaches zero, so an entry that is never re-touched could silently disappear.

Nothing in the existing test suite exercises this behaviour. No test advances
the ledger past the TTL threshold and then verifies that an entry is still
readable. This means a future refactor that accidentally drops a `extend_ttl`
call would go unnoticed until production data disappeared on a live network.

## Goal

Add tests that advance the ledger sequence number past the TTL threshold for
both instance and persistent entries, and confirm those entries survive because
the contract's touch-on-access path extended them.

## Affected Files

| File | Change |
|---|---|
| `contracts/deprader_router/src/test.rs` | Add TTL extension tests |
| `contracts/deprader_router/test_snapshots/test/` | Commit updated snapshots |
| `PROGRESS.md` | Add entry |

## Background — How Soroban TTL Works in Tests

Soroban ledger entries carry a Time To Live measured in **ledger sequence
numbers**, not wall-clock time. The `Env` test harness exposes:

```rust
env.ledger().set(LedgerInfo {
    sequence_number: N,
    ..
});
```

An entry archived when its `live_until_ledger` falls below the current
`sequence_number`. After a contract call that touches the entry the
`live_until_ledger` is bumped to `sequence_number + extend_to`.

The constants in `lib.rs` to work with:

```rust
const INSTANCE_TTL_THRESHOLD: u32 = 29 * DAY_IN_LEDGERS;  // 29 × 17280
const INSTANCE_TTL_EXTEND_TO:  u32 = 30 * DAY_IN_LEDGERS;  // 30 × 17280

const PERSISTENT_TTL_THRESHOLD: u32 = 60 * DAY_IN_LEDGERS;  // 60 × 17280
const PERSISTENT_TTL_EXTEND_TO: u32 = 90 * DAY_IN_LEDGERS;  // 90 × 17280
```

The thresholds and extend-to values are `pub(crate)` today. If the tests need
to reference them directly, re-export them from `lib.rs` or import them with
`super::`.

## Design

### Instance entry test

The admin address lives in instance storage. `initialize` calls `bump_instance`
which extends the instance TTL by `INSTANCE_TTL_EXTEND_TO` ledgers. Any
subsequent admin-requiring call (e.g. `release`) calls `require_admin` →
`bump_instance` again.

The test:

1. Creates a bounty and a claim with the standard `setup()`.
2. Advances the ledger sequence number to `START_SEQUENCE + INSTANCE_TTL_EXTEND_TO - 1`
   — one ledger before the entry would expire.
3. Calls `release`, which internally calls `require_admin` → `bump_instance`.
4. Advances past the original extend-to boundary:
   `START_SEQUENCE + INSTANCE_TTL_EXTEND_TO + 1`.
5. Calls `get_admin()` and asserts the admin is still returned. If the
   `extend_ttl` on step 3 didn't fire, the instance entry would have expired
   and `get_admin()` would return `None`.

```rust
#[test]
fn test_instance_ttl_is_extended_on_access() {
    let t = setup();
    let bounty_id = t.create();
    let (_, claim_id) = t.claim(bounty_id);

    // Advance to just before the initial extend-to boundary.
    let near_expiry = START_SEQUENCE + INSTANCE_TTL_EXTEND_TO - 1;
    t.env.ledger().set(soroban_sdk::testutils::LedgerInfo {
        sequence_number: near_expiry,
        timestamp: START + 60,
        ..t.env.ledger().get()
    });

    // Calling `release` triggers `require_admin` → `bump_instance`,
    // pushing the live_until_ledger forward.
    t.client.release(&bounty_id, &claim_id);

    // Now advance past the original boundary.
    t.env.ledger().set(soroban_sdk::testutils::LedgerInfo {
        sequence_number: START_SEQUENCE + INSTANCE_TTL_EXTEND_TO + 1,
        timestamp: START + 120,
        ..t.env.ledger().get()
    });

    // The admin is still there because TTL was extended.
    assert_eq!(t.client.get_admin(), Some(t.admin.clone()));
}
```

### Persistent entry test

Bounties and claims live in persistent storage. `set_persistent` always calls
`extend_ttl` after writing. `get_persistent` calls `extend_ttl` only when the
read occurs inside a state-changing call.

The test:

1. Creates a bounty and a claim.
2. Advances the ledger sequence number to `START_SEQUENCE + PERSISTENT_TTL_EXTEND_TO - 1`.
3. Calls `submit_claim` (a state-changing call that reads the bounty via
   `get_persistent` and writes back), which extends the persistent TTL.
4. Advances past the original boundary.
5. Reads `get_bounty` and `get_claim` — the read-only getters — and verifies
   both entries are still present.

```rust
#[test]
fn test_persistent_ttl_is_extended_on_access() {
    let t = setup();
    let bounty_id = t.create();
    let (_, claim_id) = t.claim(bounty_id);

    // Advance to just before the initial extend-to boundary.
    let near_expiry = START_SEQUENCE + PERSISTENT_TTL_EXTEND_TO - 1;
    t.env.ledger().set(soroban_sdk::testutils::LedgerInfo {
        sequence_number: near_expiry,
        timestamp: START + 60,
        ..t.env.ledger().get()
    });

    // submit_claim reads the bounty via get_persistent (extends TTL) and
    // then writes back via set_persistent (extends again).
    let (second_claimant, second_claim_id) = t.claim(bounty_id);

    // Advance past the original boundary.
    t.env.ledger().set(soroban_sdk::testutils::LedgerInfo {
        sequence_number: START_SEQUENCE + PERSISTENT_TTL_EXTEND_TO + 1,
        timestamp: START + 120,
        ..t.env.ledger().get()
    });

    // Both entries are still alive because TTL was extended.
    assert!(t.client.get_bounty(&bounty_id).is_some());
    assert!(t.client.get_claim(&bounty_id, &claim_id).is_some());
    assert!(t.client.get_claim(&bounty_id, &second_claim_id).is_some());
}
```

### Starting sequence number

The `setup()` helper only sets `ledger().set_timestamp(START)`. Soroban's
`Env::default()` starts with `sequence_number = 0`. Add a constant and
update `setup()` (or inline it in the new tests):

```rust
/// Starting ledger sequence number, chosen to leave headroom for arithmetic.
const START_SEQUENCE: u32 = 100;
```

In `setup()`:

```rust
env.ledger().set(LedgerInfo {
    sequence_number: START_SEQUENCE,
    timestamp: START,
    ..env.ledger().get()
});
```

Existing tests are unaffected because they never read `sequence_number`.

## Acceptance Criteria Mapping

| Criterion | How it is met |
|---|---|
| Test for instance entries | `test_instance_ttl_is_extended_on_access` |
| Test for persistent entries | `test_persistent_ttl_is_extended_on_access` |
| `cargo fmt`, `clippy -D warnings`, `cargo test --workspace` | Standard CI gates |
| Contract snapshots updated | Committed alongside the test changes |
| `PROGRESS.md` entry + `Closes #394` in PR | Required before merge |

## Implementation Checklist

- [ ] Add `START_SEQUENCE: u32 = 100` constant to `test.rs`
- [ ] Update `setup()` to initialise `sequence_number` via `env.ledger().set(LedgerInfo { .. })`
- [ ] Add `test_instance_ttl_is_extended_on_access`
- [ ] Add `test_persistent_ttl_is_extended_on_access`
- [ ] Run `cargo test -p deprader-router` and commit regenerated snapshots
- [ ] Add PROGRESS.md entry — closes #394

## Notes

- `LedgerInfo` is in `soroban_sdk::testutils`. It may already be in scope
  via the existing `use soroban_sdk::testutils::{Address as _, Events, Ledger}` —
  add `LedgerInfo` to that import list.
- The read-only getters (`get_bounty`, `get_claim`) deliberately do **not**
  call `extend_ttl`, so they are not sufficient to exercise the extension path.
  Use a state-changing call (`submit_claim`, `release`) to trigger `get_persistent`.
- Do not test that an *un-touched* entry disappears. Simulating true expiry
  requires `env.ledger().set` to put `sequence_number` past `live_until_ledger`,
  which the Soroban test harness supports but which is brittle against TTL
  constant changes. The goal here is confirming the touch path extends TTL, not
  confirming the archive path removes data.
- Both constants (`INSTANCE_TTL_EXTEND_TO`, `PERSISTENT_TTL_EXTEND_TO`) are
  already declared in `lib.rs` with `pub` visibility at the crate root, so the
  tests can reference them as `super::PERSISTENT_TTL_EXTEND_TO` without any
  additional re-export.
