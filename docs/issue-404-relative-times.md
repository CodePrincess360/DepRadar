# Issue #404 — Relative Times ("3 days ago")

**GitHub:** https://github.com/DepRadarOrg/DepRadar/issues/404  
**Labels:** enhancement · good first issue · frontend · Stellar Wave  
**Status:** Open

---

## Problem

Timestamps in the UI are displayed as raw numbers (Unix epoch seconds) or fixed date strings. These are hard to interpret at a glance; a relative label like "3 days ago" or "in 2 hours" is significantly more readable.

## Goal

Replace raw timestamp display with locale-aware relative time labels. The full absolute date should be accessible as a tooltip so precision is not lost.

---

## Context

The active locale is managed by `i18next` (`frontend/src/i18n.ts`). The browser's built-in `Intl.RelativeTimeFormat` accepts a locale string directly, so no extra library is required.

Existing formatting logic lives in **`frontend/src/lib/format.ts`** (the file will be created or extended as part of this issue). The pattern already established by `bountySort.ts` and `bountySort.test.ts` shows the project uses Vitest for unit tests co-located with the module.

---

## Task

Add a `relativeTime` function (and optionally a React component) to `frontend/src/lib/format.ts`.

**Function signature:**

```ts
/**
 * Returns a locale-aware relative time string for `timestampSec` (Unix seconds).
 * Falls back to the absolute date string when the difference is too large.
 *
 * @param timestampSec - Unix timestamp in seconds
 * @param locale       - BCP 47 locale tag, e.g. "en" or "de"
 * @param now          - injectable for testing; defaults to Date.now()
 */
export function relativeTime(
  timestampSec: number,
  locale: string,
  now: number = Date.now(),
): string;
```

**Algorithm:**

| Elapsed | Unit | Example |
|---------|------|---------|
| < 60 s | `second` | "44 seconds ago" |
| < 60 min | `minute` | "12 minutes ago" |
| < 24 h | `hour` | "3 hours ago" |
| < 30 d | `day` | "5 days ago" |
| < 12 mo | `month` | "2 months ago" |
| ≥ 12 mo | `year` | "1 year ago" |

Use `Intl.RelativeTimeFormat` with `{ numeric: "auto" }` so the formatter emits "yesterday" and "tomorrow" where appropriate.

**Tooltip pattern (React):**

```tsx
import { relativeTime } from "../lib/format";
import { useTranslation } from "react-i18next";

export function RelativeTime({ timestampSec }: { timestampSec: number }) {
  const { i18n } = useTranslation();
  const absolute = new Date(timestampSec * 1000).toLocaleString(i18n.resolvedLanguage);
  return (
    <time dateTime={new Date(timestampSec * 1000).toISOString()} title={absolute}>
      {relativeTime(timestampSec, i18n.resolvedLanguage ?? "en")}
    </time>
  );
}
```

---

## Acceptance Criteria

- [ ] Unit tests covering seconds, days, and months (at minimum), for at least one non-English locale to confirm the locale argument is passed through correctly.
- [ ] All CI checks pass in `frontend/`: `npm run lint`, `npm run typecheck`, `npm run test`, `npm run build`.
- [ ] A `PROGRESS.md` entry is added.
- [ ] The PR description contains `Closes #404`.

---

## Testing Guidance

Use the injectable `now` parameter to keep tests deterministic:

```ts
import { describe, expect, it } from "vitest";
import { relativeTime } from "./format";

const SEC = 1_700_000_000;

describe("relativeTime", () => {
  it("shows seconds for a very recent timestamp", () => {
    expect(relativeTime(SEC, "en", (SEC + 30) * 1000)).toBe("30 seconds ago");
  });

  it("shows days for a timestamp 5 days old", () => {
    expect(relativeTime(SEC, "en", (SEC + 5 * 86_400) * 1000)).toBe("5 days ago");
  });

  it("shows months for a timestamp 2 months old", () => {
    expect(relativeTime(SEC, "en", (SEC + 60 * 86_400) * 1000)).toBe("2 months ago");
  });

  it("respects the locale argument", () => {
    // German: "vor 5 Tagen"
    const result = relativeTime(SEC, "de", (SEC + 5 * 86_400) * 1000);
    expect(result).toMatch(/Tagen/);
  });
});
```
