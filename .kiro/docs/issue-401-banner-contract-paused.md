# Issue #401 — Banner when the contract is paused

**GitHub:** https://github.com/DepRadarOrg/DepRadar/issues/401  
**Labels:** enhancement · good first issue · frontend · Stellar Wave  
**Status:** In review  
**Files:** `frontend/src/components/Layout.tsx`, `frontend/src/lib/contract.ts`

---

## Problem

When the router contract is paused, `cancel_bounty` rejects non-admin callers. Users who try to interact with the app see opaque errors with no explanation. There is currently no UI signal that the contract is in a restricted state.

---

## What to build

Read the `is_paused` flag from the contract and show a persistent warning banner inside `Layout` when it is `true`. The banner should sit between the topbar and the main content so it is visible on every page while the contract is paused.

### Contract function already available

`frontend/src/lib/contract.ts` already exports:

```ts
/** Whether the contract is paused. `cancel_bounty` refuses non-admin callers while it is. */
export async function isPaused(): Promise<boolean> {
  return Boolean(await query("is_paused"));
}
```

No changes to `contract.ts` are needed.

### Where to add it in `Layout.tsx`

`Layout` renders the full shell: topbar → `<main>` → footer. Place the banner between the topbar `<header>` and the `<main>`:

```tsx
export function Layout() {
  const { t } = useTranslation();
  const { pathname } = useLocation();
  const paused = useAsync(isPaused, "isPaused");

  useEffect(() => { window.scrollTo(0, 0); }, [pathname]);

  return (
    <div className="app">
      <div className="bg-grid" aria-hidden />
      <header className="topbar">…</header>

      {paused.status === "success" && paused.data && (
        <div className="pause-banner" role="alert">
          {t("banner.paused")}
        </div>
      )}

      <main className="content">
        <Outlet />
      </main>
      <footer className="footer">…</footer>
    </div>
  );
}
```

`useAsync` is already imported in other files (`BountyList`, `BountyDetail`). Import it in `Layout.tsx`:

```ts
import { useAsync } from "../lib/useAsync";
```

### Banner copy

Add the i18n key to the English locale file (usually `frontend/src/locales/en.json` or similar):

```json
"banner": {
  "paused": "The contract is currently paused. New claims and cancellations are disabled."
}
```

---

## Acceptance criteria

- [ ] Component test for both states: paused banner visible when `isPaused` resolves `true`, banner absent when it resolves `false`.
- [ ] The banner uses `role="alert"` so screen readers announce it.
- [ ] No banner flicker while the `isPaused` call is in flight (the loading state renders nothing).
- [ ] `npm run lint`, `typecheck`, `test`, and `build` all pass inside `frontend/`.
- [ ] `PROGRESS.md` entry added; PR description includes `Closes #401`.

---

## Notes

- **Don't block render** while `isPaused` loads. Show nothing (or a hidden element) during the loading state; only show the banner once the value is confirmed `true`.
- If `isPaused` rejects (RPC error), swallow it and show no banner rather than breaking the layout. `useAsync` already surfaces error state separately; just don't render the banner in that case.
- The `isPaused` call is a cheap simulated query (no signing, no fee). Re-fetching on every route change is fine, but a single fetch on mount is also acceptable.
- Keep the CSS class `pause-banner` consistent with how other banners/notices are named in the codebase (e.g. `className="notice"` used in `BountyDetail`).
