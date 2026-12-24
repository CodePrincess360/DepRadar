# Issue #407 — Language Switcher

**Label:** `frontend` · `enhancement` · `good first issue`  
**GitHub:** https://github.com/DepRadarOrg/DepRadar/issues/407  
**Status:** In review  
**Assignee:** @joshfatoye0011-bit

---

## Goal

Let users pick a UI language manually and have the choice survive page reloads.

Currently the app renders in a single language with no way for the user to switch. This issue adds a language selector to the shared `Layout` component and persists the selection in `localStorage`.

---

## Where to work

| File | Role |
|---|---|
| `frontend/src/components/Layout.tsx` | Shell component wrapping every page — the selector lives here |
| `frontend/src/lib/` | Add a locale helper if one doesn't exist |

`Layout.tsx` currently renders a topbar, a `<main>` with `<Outlet />`, and a footer. The selector should sit in the `topbar-inner` nav alongside the existing network badge and GitHub link.

---

## Implementation notes

1. **Locale state.** Hold the current locale in a `useState` initialised from `localStorage.getItem('locale') ?? 'en'`. On change, write back to `localStorage` and update the state.

2. **Selector UI.** A `<select>` or a set of `<button>` chips in `topbar-inner` works. Use existing CSS tokens — no hard-coded colors. Keep the element accessible (visible label or `aria-label`).

3. **Applying the locale.** Wire the selected value into whichever i18n mechanism the codebase uses (check `frontend/src/` for an existing `t()` helper, context, or i18n library). If none exists yet, the simplest starting point is a `React.createContext` that provides `t(key: string): string` backed by a locale object.

4. **Reduced motion.** No animations needed; the switcher is a static control.

---

## Acceptance criteria

- [ ] Component test for switching locale and confirming `localStorage` is updated
- [ ] Component test for persistence: initialising the component with a pre-set `localStorage` value renders with the correct locale active
- [ ] `npm run lint`, `npm run typecheck`, `npm test`, and `npm run build` all pass inside `frontend/`
- [ ] A `PROGRESS.md` entry is added
- [ ] PR description includes `Closes #407`

---

## Running the frontend

```bash
cd frontend
npm ci
npm run dev      # http://localhost:5173
npm run lint && npm run typecheck && npm test && npm run build
```

See [`CONTRIBUTING.md`](../../CONTRIBUTING.md) and [`frontend/README.md`](../../frontend/README.md) for full setup and conventions.
