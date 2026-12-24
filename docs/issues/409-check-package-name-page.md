# Issue #409 — "Check a Package Name" Page

**Label:** `frontend` · `enhancement`  
**GitHub:** https://github.com/DepRadarOrg/DepRadar/issues/409  
**Status:** Todo  
**Assignee:** @joshfatoye0011-bit

---

## Goal

The typosquat detection logic (backed by a wasm module) is currently only reachable from inside bounty pages. This issue exposes it as a standalone `/check` page so anyone can type a package name and immediately see whether it looks like a typosquat.

---

## Where to work

| File | Role |
|---|---|
| `frontend/src/pages/Check.tsx` *(new)* | The `/check` page component |
| `frontend/src/lib/typosquat.ts` | Existing wasm wrapper — the page calls into this |
| `frontend/src/pages/` | Register the route in whichever router config lives here |

---

## Implementation notes

### Page structure

The page needs two elements:

1. **Input.** A text field where the user types a package name. Debounce the wasm call slightly (e.g. 300 ms) so it doesn't fire on every keystroke.

2. **Result card.** Show the score and any similar known-good names returned by `typosquat.ts`. Possible states:
   - Idle (no input yet)
   - Loading (wasm initialising or running)
   - Clean (score below threshold)
   - Suspicious (score above threshold) — highlight clearly, show the nearest matches

### Wasm loading

The wasm module may need to be initialised asynchronously before the first call. Check `lib/typosquat.ts` for an `init()` or similar export and call it once on mount (`useEffect` with an empty dependency array). Handle the loading and error states using the shared `useAsync` hook or the `ErrorState`/`Empty` components from `components/ui.tsx`.

### Routing

Look at how `BountyList` and `BountyDetail` are registered (likely in `main.tsx` or a router file) and add `/check` the same way. Add a nav link to `Layout.tsx` if appropriate.

### Conventions

Follow the frontend conventions in `frontend/README.md`:
- CSS tokens only, no hard-coded colors
- All three async states handled (loading, error, empty/idle)
- Text strings through `t()` (see issue #408)
- Test sits next to the component as `Check.test.tsx`

---

## Testing

Write a component test that mocks the wasm module:

```ts
vi.mock('../lib/typosquat', () => ({
  checkName: vi.fn().mockResolvedValue({ score: 0.9, nearest: ['express'] }),
}));
```

Then assert that typing a name and waiting for the debounce renders the result card with the expected content.

---

## Acceptance criteria

- [ ] `/check` page exists with a text input and a result card
- [ ] Component test with a mocked wasm module
- [ ] `npm run lint`, `npm run typecheck`, `npm test`, and `npm run build` all pass inside `frontend/`
- [ ] A `PROGRESS.md` entry is added
- [ ] PR description includes `Closes #409`

---

## Running the frontend

```bash
cd frontend
npm ci
npm run dev      # http://localhost:5173 — navigate to /check
npm run lint && npm run typecheck && npm test && npm run build
```

See [`CONTRIBUTING.md`](../../CONTRIBUTING.md) and [`frontend/README.md`](../../frontend/README.md) for full setup and conventions.
