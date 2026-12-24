# Issue #400 — Event timeline on the bounty page

**GitHub:** https://github.com/DepRadarOrg/DepRadar/issues/400  
**Labels:** enhancement · frontend · Stellar Wave  
**Status:** Todo  
**File:** `frontend/src/pages/BountyDetail.tsx`

---

## Problem

A bounty's history — when it was funded, when claims were submitted, and when it was paid or refunded — is scattered across individual fields. There is no single view that shows the sequence of events in order.

---

## What to build

Render a vertical timeline in `BountyDetail` from the bounty and claim data already fetched on the page. The timeline logic already exists in `frontend/src/lib/insights.ts → bountyTimeline`; this issue is about surfacing it in the UI.

### Data already available

`bountyTimeline(bounty, claims)` returns a `TimelineEvent[]` in chronological order. Each event has:

```ts
interface TimelineEvent {
  kind: "created" | "claim" | "deadline" | "paid" | "refunded";
  at?: number;        // Unix seconds; absent for outcome events (paid/refunded)
  title: string;
  claim?: Claim;      // present on "claim" and "paid" events
  upcoming?: boolean; // true when the deadline is in the future
}
```

The function already handles sorting by `at`, marking a future deadline as upcoming, and appending the final outcome (paid/refunded) without a timestamp.

### Existing partial implementation

`BountyDetail.tsx` already imports `bountyTimeline` and `TimelineItem`, and renders the list:

```tsx
<h2>{t("bounty.timeline")}</h2>
<ol className="timeline">
  {timeline.map((e, i) => (
    <TimelineItem key={i} event={e} />
  ))}
</ol>
```

`TimelineItem` is already defined at the bottom of the file and handles all event kinds including claim boxes and paid-to links.

**The timeline is already wired up.** The issue is to verify it renders correctly, write a component test with a fixture bounty, and ensure it passes CI.

---

## What actually needs doing

1. **Inspect the rendered output** — load a bounty with at least one claim and confirm all expected events appear in order.
2. **Check for edge cases** in `TimelineItem`:
   - An event with no `at` (paid/refunded) should not render a timestamp line.
   - An upcoming deadline should render with the `tl-upcoming` CSS class.
   - A `claim` event shows the claimant identicon, address, and proof ref.
3. **Write a component test** using a fixture `Bounty` and `Claim[]` that covers:
   - A funded-only bounty (single "created" event).
   - A bounty with one pending claim.
   - A released bounty (created → claim → paid sequence).
   - A future deadline rendered as upcoming.

### Fixture shape

```ts
import type { Bounty, Claim } from "../lib/types";

const fixtureBounty: Bounty = {
  id: 1,
  creator: "GCREATOR...",
  issueRef: "npm/lodash#42",
  amount: 10_000_000n,  // 1 XLM in stroops
  token: NATIVE_XLM_SAC,
  status: "Open",
  createdAt: 1_700_000_000,
  deadline: 1_700_100_000,
  claimCount: 1,
  pendingClaims: 1,
};

const fixtureClaim: Claim = {
  bountyId: 1,
  id: 0,
  claimant: "GCLAIM...",
  proofRef: "https://github.com/example/pr/1",
  submittedAt: 1_700_050_000,
  status: "Pending",
};
```

---

## Acceptance criteria

- [ ] Component test with a fixture bounty covers all event kinds (created, claim, deadline, paid/refunded).
- [ ] Timeline items appear in chronological order; the upcoming deadline carries `tl-upcoming`.
- [ ] `npm run lint`, `typecheck`, `test`, and `build` all pass inside `frontend/`.
- [ ] `PROGRESS.md` entry added; PR description includes `Closes #400`.

---

## Notes

- The timeline `<ol>` and `TimelineItem` component are both already in `BountyDetail.tsx`. No new components are required unless the reviewer requests a separate file.
- CSS classes `tl`, `tl-dot`, `tl-body`, `tl-head`, `tl-time`, `tl-upcoming`, and tone variants (`tl-created`, `tl-claim`, `tl-deadline`, `tl-paid`, `tl-refunded`, `tl-pending`, `tl-accepted`, `tl-rejected`) are expected by the existing stylesheet.
- The contract doesn't store timestamps for payout or refund events, so those timeline entries intentionally have no `at` field and render no timestamp.
