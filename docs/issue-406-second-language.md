# Issue #406 — Add a Second Language Using the i18n Scaffolding

**GitHub:** https://github.com/DepRadarOrg/DepRadar/issues/406  
**Labels:** enhancement · good first issue · frontend · Stellar Wave  
**Status:** Open

---

## Problem

`frontend/src/i18n.ts` ships with English only. The `LanguageSelector` component (`frontend/src/components/LanguageSelector.tsx`) renders a `<select>` with a single `<option value="en">EN</option>`, so there is nothing for users to switch to.

## Goal

Add a complete translation for one additional language (Spanish or French are suggested; any widely-spoken language is fine), wire it into the existing i18n setup, and make the `LanguageSelector` automatically reflect the browser's language on first load.

---

## Context

The project uses **i18next** with the `react-i18next` adapter. All English strings are in the `resources.en.translation` object in `i18n.ts`. The `LanguageSelector` calls `i18n.changeLanguage(value)` on selection — the mechanism already works; it just has no second language to switch to.

**Existing files:**
- `frontend/src/i18n.ts` — i18next initialisation and all string resources
- `frontend/src/components/LanguageSelector.tsx` — the language switcher UI

---

## Task

### 1. Add a translation resource

Add a sibling key to `resources` in `i18n.ts`. Every key present in `en.translation` must have a corresponding entry in the new language. Missing keys will fall back to English at runtime, but the acceptance test requires full coverage.

Example for Spanish:

```ts
const resources = {
  en: { translation: { /* existing */ } },
  es: {
    translation: {
      theme: {
        label: "Tema de color",
        system: "Sistema",
        light: "Claro",
        dark: "Oscuro",
      },
      nav: {
        about: "Acerca de",
        leaderboard: "Clasificación",
        github: "GitHub",
        newBounty: "Nueva recompensa",
      },
      // … all other keys …
    },
  },
};
```

### 2. Enable browser-language detection

Change the `i18n.init` call to detect the browser language automatically on first visit. The simplest approach uses the `i18next-browser-languagedetector` package:

```ts
import LanguageDetector from "i18next-browser-languagedetector";

i18n
  .use(LanguageDetector)
  .use(initReactI18next)
  .init({
    resources,
    fallbackLng: "en",
    interpolation: { escapeValue: false },
  });
```

If you prefer not to add a dependency, set `lng` dynamically:

```ts
const browserLang = navigator.language.split("-")[0]; // "en", "es", etc.
const supportedLangs = Object.keys(resources);
const lng = supportedLangs.includes(browserLang) ? browserLang : "en";
```

### 3. Update `LanguageSelector`

Add an `<option>` for the new language and optionally derive the list from the keys in `resources` to avoid keeping them in sync manually:

```tsx
<option value="en">EN</option>
<option value="es">ES</option>
```

---

## Acceptance Criteria

- [ ] At least one additional language is fully translated (all keys in `en.translation` covered).
- [ ] A test verifies that switching language changes rendered text (e.g. render a component that uses `useTranslation`, call `i18n.changeLanguage("es")`, assert the Spanish string appears).
- [ ] All CI checks pass in `frontend/`: `npm run lint`, `npm run typecheck`, `npm run test`, `npm run build`.
- [ ] A `PROGRESS.md` entry is added.
- [ ] The PR description contains `Closes #406`.

---

## Testing Guidance

```tsx
import { render, screen, act } from "@testing-library/react";
import { I18nextProvider } from "react-i18next";
import i18n from "../i18n";
import { NavBar } from "../components/Layout"; // or any component using t()

it("renders nav label in Spanish after language change", async () => {
  render(
    <I18nextProvider i18n={i18n}>
      <NavBar />
    </I18nextProvider>
  );

  await act(() => i18n.changeLanguage("es"));
  expect(screen.getByText("Acerca de")).toBeInTheDocument();
});
```

Replace `NavBar` with whichever component is simplest to render in isolation. The key is that `t("nav.about")` resolves to the Spanish string after `changeLanguage("es")`.
