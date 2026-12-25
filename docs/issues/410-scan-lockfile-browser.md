# Issue #410 — Scan a Lockfile in the Browser

**Label:** `frontend` · `enhancement`  
**GitHub:** https://github.com/DepRadarOrg/DepRadar/issues/410  
**Status:** Todo  
**Assignee:** @joshfatoye0011-bit

---

## Goal

Let users drop a `package-lock.json` onto a page and immediately see which of their dependencies look like typosquats. Everything runs client-side — no file is uploaded, no network request is made.

---

## Where to work

| File | Role |
|---|---|
| `frontend/src/pages/Scan.tsx` *(new)* | The `/scan` page component |
| `frontend/src/lib/typosquat.ts` | Wasm wrapper — called once per dependency name |
| `frontend/src/pages/` | Register the route alongside `BountyList` and `BountyDetail` |

---

## Implementation notes

### File input

Use a `<input type="file" accept=".json">` or a drag-and-drop drop zone (a `<div>` with `onDrop`/`onDragOver`). Read the file with the `FileReader` API:

```ts
const text = await file.text();
const lock = JSON.parse(text);
```

Validate that the parsed object looks like a lockfile before proceeding (check for a `dependencies` or `packages` key). Show a clear error if the file isn't a valid `package-lock.json`.

### Parsing dependency names

`package-lock.json` v2/v3 stores packages under the `packages` key (keys are `node_modules/<name>`). v1 uses `dependencies` with direct keys. Handle both:

```ts
// v2/v3
const names = Object.keys(lock.packages ?? {})
  .filter(k => k.startsWith('node_modules/'))
  .map(k => k.replace(/^node_modules\//, ''));

// v1 fallback
const names = Object.keys(lock.dependencies ?? {});
```

### Scoring

Call the wasm module once per name. Run them in parallel with `Promise.all` but consider batching if the dependency count is large (100+ packages):

```ts
const results = await Promise.all(names.map(name => checkName(name)));
```

Initialise the wasm module once on mount before scanning starts.

### Results display

Show a summary (total packages scanned, number of hits) and a list of suspicious names sorted by score descending. Each row should show the package name, the score, and the nearest known-good name. Packages that score below the threshold can be shown as a collapsed "clean" count.

### Privacy note

Include a short note in the UI confirming that the file content never leaves the browser.

### Conventions

Follow the frontend conventions in `frontend/README.md`:
- CSS tokens only, no hard-coded colors
- All three async states handled (loading, error, empty)
- Text strings through `t()` (see issue #408)
- Test sits next to the component as `Scan.test.tsx`

---

## Testing

Create a small fixture lockfile in the test (inline object is fine) and mock the wasm module:

```ts
vi.mock('../lib/typosquat', () => ({
  checkName: vi.fn().mockImplementation((name: string) =>
    Promise.resolve({ score: name === 'expresss' ? 0.95 : 0.1, nearest: ['express'] })
  ),
}));
```

Then:
1. Simulate dropping a fixture lockfile onto the input
2. Assert the results list renders the suspicious package
3. Assert the clean count is shown for packages below the threshold

---

## Acceptance criteria

- [ ] `/scan` page accepts a `package-lock.json` via file input or drag-and-drop
- [ ] Dependency names are parsed and scored entirely client-side
- [ ] Test with a small fixture lockfile
- [ ] `npm run lint`, `npm run typecheck`, `npm test`, and `npm run build` all pass inside `frontend/`
- [ ] A `PROGRESS.md` entry is added
- [ ] PR description includes `Closes #410`

---

## Running the frontend

```bash
cd frontend
npm ci
npm run dev      # http://localhost:5173 — navigate to /scan
npm run lint && npm run typecheck && npm test && npm run build
```

See [`CONTRIBUTING.md`](../../CONTRIBUTING.md) and [`frontend/README.md`](../../frontend/README.md) for full setup and conventions.
