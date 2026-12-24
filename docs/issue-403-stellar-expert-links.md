# Issue #403 — Stellar Expert Links for Addresses and Contract

**GitHub:** https://github.com/DepRadarOrg/DepRadar/issues/403  
**Labels:** enhancement · good first issue · frontend · Stellar Wave  
**Status:** In review

---

## Problem

Addresses and contract IDs in the UI are shown as plain text. Users who want to verify an address or inspect a transaction on a block explorer have to copy-paste the value manually into Stellar Expert.

## Goal

Every address (Stellar account ID) and contract ID rendered in the frontend should be a clickable link opening the correct Stellar Expert page for the configured network (testnet or mainnet).

---

## Context

`frontend/src/config.ts` already contains a fully-built `explorer` helper:

```ts
const EXPLORER = `https://stellar.expert/explorer/${ACTIVE_NETWORK.explorerNetwork}`;

export const explorer = {
  contract: (id: string) => `${EXPLORER}/contract/${id}`,
  account:  (id: string) => `${EXPLORER}/account/${id}`,
  tx:       (hash: string) => `${EXPLORER}/tx/${hash}`,
};
```

`explorerNetwork` is `"testnet"` or `"public"` depending on `ACTIVE_NETWORK`, so the links automatically target the right network without any additional logic.

---

## Task

Wire the `explorer` helper into the UI components so that every address and contract ID becomes an `<a>` element.

**Files to change:**
- `frontend/src/components/ui.tsx` — add an `ExplorerLink` (or equivalent) component that renders an anchor tag using the correct `explorer.*` URL.
- `frontend/src/config.ts` — no functional change needed; the helper is already there.

**Suggested component shape:**

```tsx
import { explorer } from "../config";

type ExplorerLinkProps = {
  type: "account" | "contract" | "tx";
  id: string;
  short?: boolean; // show truncated ID, e.g. "GCRE…YQJQ"
};

export function ExplorerLink({ type, id, short = false }: ExplorerLinkProps) {
  const url = explorer[type](id);
  const label = short ? `${id.slice(0, 4)}…${id.slice(-4)}` : id;
  return (
    <a href={url} target="_blank" rel="noopener noreferrer" className="mono explorer-link">
      {label}
    </a>
  );
}
```

Replace plain-text renders of account IDs and contract IDs in `ui.tsx` (and any other component that surfaces them) with `<ExplorerLink>`.

---

## Acceptance Criteria

- [ ] Unit test for the URL builder per network — verify that `explorer.account`, `explorer.contract`, and `explorer.tx` produce correctly-formed URLs for both `testnet` and `public` explorer networks.
- [ ] All CI checks pass in `frontend/`: `npm run lint`, `npm run typecheck`, `npm run test`, `npm run build`.
- [ ] A `PROGRESS.md` entry is added.
- [ ] The PR description contains `Closes #403`.

---

## Testing Guidance

The URL builder is a pure function and can be tested without rendering:

```ts
import { NETWORK_PRESETS } from "../config";

it("builds a testnet account URL", () => {
  // construct the helper directly for testnet
  const base = `https://stellar.expert/explorer/testnet`;
  expect(`${base}/account/GABC`).toBe("https://stellar.expert/explorer/testnet/account/GABC");
});
```

For the component, a render test asserting `href` attribute is sufficient:

```tsx
render(<ExplorerLink type="account" id="GABC" />);
expect(screen.getByRole("link")).toHaveAttribute("href", expect.stringContaining("/account/GABC"));
```
