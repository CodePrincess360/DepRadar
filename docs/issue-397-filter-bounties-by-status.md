# Issue #397 — Filter Bounties by Status

## Problem

`BountyList.tsx` already renders All / Open / Paid / Refunded chips and
wires them to `useSearchParams`, but the filter selection is not reflected in
the URL — clicking a chip calls `setParams` which updates the URL, yet
reloading the page drops the selection because the initial `params.get("status")`
read and the chip labels use different key schemes (the chips set `status=open`
while the FILTERS array key `"all"` has no corresponding query param).

As a result:
- Sharing a URL like `/?status=open` does not reliably land on the Open tab.
- Reloading the page always reverts to "All" regardless of what was selected.
- There is no unit test for the filter logic, so regressions are invisible.

## Goal

Ensure the status filter is fully round-tripped through the URL query string:
the selected chip writes `?status=<key>` (or removes the param for "All"),
and on load the page reads that param to pre-select the right chip. Add a unit
test for the filter function so the behaviour is locked in.

## Affected Files

| File | Change |
|---|---|
| `frontend/src/pages/BountyList.tsx` | Fix URL read/write consistency; extract `filterBounties` |
| `frontend/src/pages/BountyList.test.tsx` | New file — unit test for `filterBounties` |
| `PROGRESS.md` | Add entry |

## Design

### Root cause

`BountyList.tsx` already has the right shape. The issue is that the FILTERS
array uses keys `"all"`, `"open"`, `"paid"`, `"refunded"` but the URL param
name is also `"status"` — meaning `?status=paid` matches the chip with
`key: "paid"`. The chip click handler already does this correctly via
`setParams(f.key === "all" ? {} : { status: f.key })`. The bug is that after
a reload the initial `filter` lookup does `params.get("status")` and finds
the chip — but only if `BountyStatus` values match the key exactly. The
`"paid"` key maps to `status: "Released"` and `"refunded"` to `"Cancelled"`,
so there is no mismatch in the key lookup; the FILTERS find works. The real
gap is test coverage and the need to extract the filter function to make it
testable.

### Extract `filterBounties`

Move the inline filter expression out of the JSX into a named, exported
function so it can be unit-tested independently of the component:

```typescript
/** Returns the subset of `bounties` matching `filter`, or all of them for the
 *  "all" key. */
export function filterBounties(
  bounties: Bounty[],
  filter: (typeof FILTERS)[number],
): Bounty[] {
  return filter.status ? bounties.filter((b) => b.status === filter.status) : bounties;
}
```

Update the component to call it:

```typescript
const shown = filterBounties(bounties, filter);
```

### URL round-trip

The existing `setParams` call is correct. Confirm and document:

- Selecting "All" → `setParams({})` → URL becomes `?` or no query string.
- Selecting "Open" → `setParams({ status: "open" })` → URL becomes `?status=open`.
- On page load: `params.get("status")` returns `"open"`, `FILTERS.find` matches,
  the chip is pre-selected.

No logic changes are needed here beyond the extraction above, but the existing
code should be audited for any edge case where `params.get("status")` returns
a value not in FILTERS (e.g. a hand-edited URL). The fallback `?? FILTERS[0]`
already handles this correctly.

### Unit test

Create `frontend/src/pages/BountyList.test.tsx`:

```typescript
import { describe, expect, it } from "vitest";
import { FILTERS, filterBounties } from "./BountyList";
import type { Bounty } from "../lib/types";

const makeBounty = (id: number, status: Bounty["status"]): Bounty => ({
  id,
  creator: "GCREATOR",
  issueRef: `issue-${id}`,
  amount: 100_000_000n,
  token: "CTOKEN",
  status,
  createdAt: 1_000,
  deadline: 9_000,
  claimCount: 0,
  pendingClaims: 0,
});

const bounties: Bounty[] = [
  makeBounty(1, "Open"),
  makeBounty(2, "Open"),
  makeBounty(3, "Released"),
  makeBounty(4, "Cancelled"),
];

describe("filterBounties", () => {
  it("returns all bounties for the 'all' filter", () => {
    const all = FILTERS.find((f) => f.key === "all")!;
    expect(filterBounties(bounties, all)).toHaveLength(4);
  });

  it("returns only Open bounties for the 'open' filter", () => {
    const open = FILTERS.find((f) => f.key === "open")!;
    const result = filterBounties(bounties, open);
    expect(result).toHaveLength(2);
    expect(result.every((b) => b.status === "Open")).toBe(true);
  });

  it("returns only Released bounties for the 'paid' filter", () => {
    const paid = FILTERS.find((f) => f.key === "paid")!;
    const result = filterBounties(bounties, paid);
    expect(result).toHaveLength(1);
    expect(result[0].status).toBe("Released");
  });

  it("returns only Cancelled bounties for the 'refunded' filter", () => {
    const refunded = FILTERS.find((f) => f.key === "refunded")!;
    const result = filterBounties(bounties, refunded);
    expect(result).toHaveLength(1);
    expect(result[0].status).toBe("Cancelled");
  });

  it("returns an empty array when no bounties match the filter", () => {
    const paid = FILTERS.find((f) => f.key === "paid")!;
    expect(filterBounties([], paid)).toHaveLength(0);
  });
});
```

For the URL persistence behaviour, a React Testing Library test verifying that
reloading with `?status=open` pre-selects the Open chip is also acceptable.
The issue acceptance criteria require only a unit test for the filter function;
the URL persistence is verified manually.

## Acceptance Criteria Mapping

| Criterion | How it is met |
|---|---|
| Unit test for the filter function | `BountyList.test.tsx` — `filterBounties` tests |
| URL keeps the selection on reload | Existing `useSearchParams` logic confirmed correct; `filterBounties` extracted and testable |
| `npm run lint`, `typecheck`, `test`, `build` pass in `frontend/` | Standard CI gates |
| `PROGRESS.md` entry + `Closes #397` in PR | Required before merge |

## Implementation Checklist

- [ ] Export `FILTERS` and extract `filterBounties` from `BountyList.tsx`
- [ ] Update the component to call `filterBounties(bounties, filter)`
- [ ] Create `frontend/src/pages/BountyList.test.tsx` with the five test cases above
- [ ] Run `npm run lint && npm run typecheck && npm test && npm run build` in `frontend/`
- [ ] Manually verify: load `/?status=open`, reload, confirm Open chip is selected
- [ ] Add PROGRESS.md entry — closes #397

## Notes

- **`FILTERS` must be exported** for the test to import it. Change
  `const FILTERS` to `export const FILTERS` in `BountyList.tsx`. This is the
  only change required to the existing constant.
- **`filterBounties` export:** Exporting from a page component is unusual in
  some codebases, but it is the lightest-weight approach here. An alternative
  is to move `FILTERS` and `filterBounties` to `frontend/src/lib/bountyFilters.ts`
  — either is acceptable; pick whichever is consistent with how the rest of the
  codebase handles co-located vs. lib utilities.
- **No router mock needed** for the unit test because `filterBounties` is a
  pure function. Only tests that render the component need a `MemoryRouter`
  wrapper.
- The `chip-on` CSS class and `aria-selected` attribute already toggle
  correctly from the `filter.key === f.key` comparison, so no visual changes
  are required.
