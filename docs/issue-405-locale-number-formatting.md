# Issue #405 — Locale-Aware Number Formatting for Amounts

**GitHub:** https://github.com/DepRadarOrg/DepRadar/issues/405  
**Labels:** enhancement · good first issue · frontend · Stellar Wave  
**Status:** Open

---

## Problem

Token amounts are displayed as raw integers with no thousands separators and no locale adaptation. `9007199254740993` is hard to read; `9,007,199,254,740,993` is not.

## Goal

Format all token amounts using `Intl.NumberFormat` so they respect the user's locale (e.g. `1,234.56` in `en`, `1.234,56` in `de`) and display the correct number of decimal places after dividing by the token's decimals.

---

## Context

Formatting logic belongs in **`frontend/src/lib/format.ts`**. Amounts on-chain are stored as `bigint` with a fixed number of decimal places (7 for XLM / Soroban native assets). `Number` cannot represent all `bigint` values exactly, so the decimal split must be done with bigint arithmetic before converting to a `number` for `Intl.NumberFormat`.

The active locale is managed by `i18next` (`frontend/src/i18n.ts`). Pass the locale explicitly as a parameter so the function is pure and testable.

---

## Task

Add a `formatAmount` function to `frontend/src/lib/format.ts`.

**Function signature:**

```ts
/**
 * Formats a raw on-chain amount as a human-readable string.
 *
 * @param raw      - On-chain integer (bigint), e.g. 10_000_000n for 1 XLM
 * @param decimals - Number of decimal places the token uses (7 for XLM)
 * @param locale   - BCP 47 locale tag, e.g. "en" or "de"
 * @returns        - Formatted string, e.g. "1.0000000" or "1,234.5600000"
 */
export function formatAmount(raw: bigint, decimals: number, locale: string): string;
```

**Implementation notes:**

1. Split `raw` into integer and fractional parts using bigint arithmetic:
   ```ts
   const factor = 10n ** BigInt(decimals);
   const whole  = raw / factor;
   const frac   = raw % factor;
   ```
2. Convert both parts to `number` (safe because each part individually fits in a float after the split, assuming `decimals ≤ 18`).
3. Recombine as `whole + frac / Number(factor)` and pass to `Intl.NumberFormat`:
   ```ts
   new Intl.NumberFormat(locale, {
     minimumFractionDigits: decimals,
     maximumFractionDigits: decimals,
   }).format(whole + frac / Number(factor));
   ```

Use this function wherever bounty reward amounts are rendered (replace any existing raw `amount.toString()` calls).

---

## Acceptance Criteria

- [ ] Unit tests for `en` and `de` locales covering at minimum: zero, a whole number, a fractional number, and a value large enough to require thousands separators.
- [ ] All CI checks pass in `frontend/`: `npm run lint`, `npm run typecheck`, `npm run test`, `npm run build`.
- [ ] A `PROGRESS.md` entry is added.
- [ ] The PR description contains `Closes #405`.

---

## Testing Guidance

```ts
import { describe, expect, it } from "vitest";
import { formatAmount } from "./format";

describe("formatAmount", () => {
  it("formats 1 XLM in en locale", () => {
    expect(formatAmount(10_000_000n, 7, "en")).toBe("1.0000000");
  });

  it("formats 1 XLM in de locale with comma decimal", () => {
    expect(formatAmount(10_000_000n, 7, "de")).toBe("1,0000000");
  });

  it("adds thousands separators in en", () => {
    // 1234 XLM
    expect(formatAmount(12_340_000_000n, 7, "en")).toBe("1,234.0000000");
  });

  it("formats zero", () => {
    expect(formatAmount(0n, 7, "en")).toBe("0.0000000");
  });
});
```

> **Note:** `Intl.NumberFormat` output can vary slightly across Node versions and OS ICU data. If a test is brittle, assert with `.toContain("1")` and `.toContain("234")` rather than an exact string, or pin the Node version in CI.
