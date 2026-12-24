# Issue #398 — Filter bounties by ecosystem

**GitHub:** https://github.com/DepRadarOrg/DepRadar/issues/398  
**Labels:** enhancement · good first issue · frontend · Stellar Wave  
**Status:** In review  
**File:** `frontend/src/pages/BountyList.tsx`

---

## Problem

Researchers typically focus on a single ecosystem (npm, PyPI, crates.io, etc.). The current bounty list has no way to narrow down by ecosystem, so users scroll through unrelated bounties.

---

## What to build

Add an ecosystem filter dropdown to `BountyList`. When a value is selected, the displayed bounties are restricted to those whose `bounty.ecosystem` field matches.

### Where the data lives

`Bounty.ecosystem` is an optional string on each bounty (e.g. `"npm"`, `"pypi"`, `"stellar"`). It is parsed from the contract in `frontend/src/lib/contract.ts → parseBounty`:

```ts
ecosystem: optionalString(raw.ecosystem),
```

It is already available on every `Bounty` object — no new contract calls are needed.

### Existing filter pattern

`BountyList` already has status filter chips and a sort dropdown that update URL search params via `setParam`. The ecosystem dropdown should follow the same pattern:

```ts
// existing example — status chip
setParam("status", f.key === "all" ? null : f.key)

// new — ecosystem select
setParam("ecosystem", value === "all" ? null : value)
```

The filtered list is built in this chain:

```ts
const byStatus = filter.status ? bounties.filter((b) => b.status === filter.status) : bounties;
// add ecosystem filter after byStatus:
const byEcosystem = ecosystemFilter ? byStatus.filter((b) => b.ecosystem === ecosystemFilter) : byStatus;
const shown = sortBounties(filterByIssueRef(byEcosystem, query), sortKey);
```

### Dropdown options

Build the option list dynamically from the loaded bounties so that only ecosystems that actually appear are offered. Add an "All ecosystems" default option.

```ts
const ecosystems = [...new Set(bounties.map((b) => b.ecosystem).filter(Boolean))].sort();
```

---

## Acceptance criteria

- [ ] Selecting an ecosystem hides bounties whose `ecosystem` field doesn't match.
- [ ] Selecting "All" (or the default) restores the full list.
- [ ] The chosen ecosystem persists in the URL (`?ecosystem=npm`) so the page is shareable.
- [ ] Unit test for the filter function (pure function, no DOM needed).
- [ ] `npm run lint`, `typecheck`, `test`, and `build` all pass inside `frontend/`.
- [ ] `PROGRESS.md` entry added; PR description includes `Closes #398`.

---

## Notes

- `bounty.ecosystem` is `undefined` for older bounties created before the field was added. The filter must treat `undefined` as "no match" when a specific ecosystem is selected, and must include those bounties when "All" is selected.
- The status chips, sort select, and search input are already in `board-head`. Put the ecosystem select in that same `div` to keep the controls together.
- Keep the option list deterministic (sorted alphabetically) so the UI doesn't jump as bounties load.
