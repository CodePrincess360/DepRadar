# Issue #408 — Move Remaining Hard-Coded Strings into i18n

**Label:** `frontend` · `enhancement` · `good first issue`  
**GitHub:** https://github.com/DepRadarOrg/DepRadar/issues/408  
**Status:** In review  
**Assignee:** @joshfatoye0011-bit

---

## Goal

Every user-facing string in the frontend should go through the i18n `t()` function. Currently some UI text is still written as bare string literals in components and pages, bypassing localisation entirely.

---

## Where to work

The scope is the whole `frontend/src/` tree — components, pages, and any lib files that produce user-facing text.

| Path | Known hard-coded text to check |
|---|---|
| `frontend/src/pages/BountyList.tsx` | Filter chip labels (`"All"`, `"Open"`, `"Paid"`, `"Refunded"`), hero copy, stat labels, empty-state messages |
| `frontend/src/components/Layout.tsx` | Footer text (`"Read-only view…"`, `"MIT · Built on Stellar Soroban"`) |
| `frontend/src/components/ui.tsx` | Generic state messages in `ErrorState`, `Empty`, etc. |
| `frontend/src/lib/insights.ts` | Label maps `BOUNTY_LABEL` and `CLAIM_LABEL`, timeline event titles |

---

## Implementation notes

1. **Audit.** Search for JSX string content and string literals passed to props or state labels:
   ```bash
   # Quick grep — tune as needed
   grep -rn '"[A-Z][a-z]' frontend/src --include='*.tsx' --include='*.ts'
   ```

2. **Locale file.** Add or extend the locale file (likely `frontend/src/lib/locales/en.ts` or similar). If it doesn't exist, create it as a typed key→string record.

3. **Replace literals.** Swap each bare string with a `t('some.key')` call and add the key to the locale file. Keep keys hierarchical and descriptive (`bountyList.filterAll`, `layout.footerLicense`, etc.).

4. **Lint rule (optional but preferred).** If the project can support it, add an eslint or oxlint rule that flags JSX text nodes not wrapped in `t()`. Even a simple `no-literal-string` rule reduces future regressions. Document the rule in `frontend/README.md` if added.

5. **`insights.ts` label maps.** `BOUNTY_LABEL` and `CLAIM_LABEL` return plain strings used directly in the UI. Either make them functions that accept a `t` argument, or move their values into the locale file and look them up at render time.

---

## Acceptance criteria

- [ ] No user-facing string literals remain outside the locale file (or a lint/test rule enforces this going forward)
- [ ] `npm run lint`, `npm run typecheck`, `npm test`, and `npm run build` all pass inside `frontend/`
- [ ] A `PROGRESS.md` entry is added
- [ ] PR description includes `Closes #408`

---

## Running the frontend

```bash
cd frontend
npm ci
npm run dev      # http://localhost:5173
npm run lint && npm run typecheck && npm test && npm run build
```

See [`CONTRIBUTING.md`](../../CONTRIBUTING.md) and [`frontend/README.md`](../../frontend/README.md) for full setup and conventions.
