import { createContext, useContext, useEffect, useState, type ReactNode } from "react";

export type Locale = "en" | "fr" | "es" | "de";

export const LOCALE_LABELS: Record<Locale, string> = {
  en: "English",
  fr: "Français",
  es: "Español",
  de: "Deutsch",
};

const SUPPORTED: Locale[] = ["en", "fr", "es", "de"];
const STORAGE_KEY = "locale";
const DEFAULT_LOCALE: Locale = "en";

function isLocale(v: string | null): v is Locale {
  return SUPPORTED.includes(v as Locale);
}

function readStored(): Locale {
  try {
    const v = localStorage.getItem(STORAGE_KEY);
    return isLocale(v) ? v : DEFAULT_LOCALE;
  } catch {
    return DEFAULT_LOCALE;
  }
}

type Translations = typeof EN;

const EN = {
  "nav.check": "Check a package",
  "nav.scan": "Scan lockfile",
  "nav.github": "GitHub",
  "layout.footer.description":
    "Read-only view of the deprader_router contract — nothing here signs or submits transactions.",
  "layout.footer.license": "MIT · Built on Stellar Soroban",
  "hero.eyebrow": "Live on Stellar testnet",
  "hero.heading.prefix": "Funded bounties,",
  "hero.heading.accent": "not empty advisories.",
  "hero.lede":
    "DepRadar watches open-source registries for typosquats, malicious packages and known CVEs — and pays whoever catches them first, on-chain, with every step verifiable.",
  "hero.stat.paidXlm": "XLM paid to researchers",
  "hero.stat.lockedXlm": "XLM locked in open bounties",
  "hero.stat.total": "Bounties funded",
  "hero.stat.claims": "Claims submitted",
  "board.heading": "Bounty board",
  "board.filter.all": "All",
  "board.filter.open": "Open",
  "board.filter.paid": "Paid",
  "board.filter.refunded": "Refunded",
  "board.empty.none": "No bounties yet — the radar is quiet.",
  "board.empty.filtered": "No {status} bounties right now.",
  "status.Open": "Open",
  "status.Released": "Paid",
  "status.Cancelled": "Refunded",
  "status.Pending": "Under review",
  "status.Accepted": "Accepted",
  "status.Rejected": "Rejected",
  "ui.error.heading": "Couldn't read the contract.",
  "ui.error.retry": "Retry",
  "ui.loading": "Scanning testnet…",
  "ui.copied": "Copied",
  "ui.copy": "Copy",
  "detail.back": "← Bounty board",
  "detail.reward": "Reward",
  "detail.timeline": "Timeline",
  "detail.details": "Details",
  "detail.status": "Status",
  "detail.claims": "Claims",
  "detail.claimsSummary": "{total} total · {pending} under review",
  "detail.claimsClose": "Claims close",
  "detail.token": "Token",
  "detail.tokenNative": "native",
  "detail.findingRef": "Finding reference",
  "detail.notFound": "Bounty #{id} doesn't exist.",
  "bounty.timeline.funded": "Bounty funded",
  "bounty.timeline.claimSubmitted": "Claim #{id} submitted",
  "bounty.timeline.claimsClosed": "Claims closed",
  "bounty.timeline.claimsClose": "Claims close",
  "bounty.timeline.paidTo": "Paid to claim #{id}",
  "bounty.timeline.paidOut": "Paid out",
  "bounty.timeline.refunded": "Refunded to creator",
  "check.heading": "Check a package name",
  "check.description":
    "Type any npm or PyPI package name to see whether it looks like a typosquat. Nothing leaves your browser.",
  "check.inputLabel": "Package name",
  "check.inputPlaceholder": "e.g. expresss",
  "check.idle": "Enter a package name above.",
  "check.clean": "No typosquat signals detected.",
  "check.nearestLabel": "Nearest match",
  "check.distanceLabel": "Edit distance",
  "check.homoglyphLabel": "Homoglyph match",
  "check.suspicious": "Looks suspicious",
  "check.scoreLabel": "Risk score",
  "scan.heading": "Scan a lockfile",
  "scan.description":
    "Drop a package-lock.json to check every dependency for typosquats. The file never leaves your browser.",
  "scan.dropLabel": "Drop package-lock.json here, or click to choose",
  "scan.privacy": "Your file is processed entirely in-browser. Nothing is uploaded.",
  "scan.invalidFile": "That doesn't look like a package-lock.json (no dependencies or packages key).",
  "scan.results.total": "{total} packages scanned",
  "scan.results.hits": "{count} suspicious",
  "scan.results.clean": "{count} packages look clean",
  "scan.results.empty": "All {total} packages look clean.",
  "scan.col.package": "Package",
  "scan.col.score": "Score",
  "scan.col.nearest": "Nearest match",
};

const FR: Partial<Translations> = {
  "nav.check": "Vérifier un paquet",
  "nav.scan": "Scanner un lockfile",
  "nav.github": "GitHub",
  "layout.footer.description":
    "Vue en lecture seule du contrat deprader_router — rien ici ne signe ni ne soumet de transactions.",
  "layout.footer.license": "MIT · Construit sur Stellar Soroban",
  "hero.eyebrow": "En direct sur le testnet Stellar",
  "hero.heading.prefix": "Primes financées,",
  "hero.heading.accent": "pas de simples avis.",
  "board.heading": "Tableau des primes",
  "board.filter.all": "Tout",
  "board.filter.open": "Ouvertes",
  "board.filter.paid": "Payées",
  "board.filter.refunded": "Remboursées",
  "board.empty.none": "Aucune prime pour l'instant — le radar est silencieux.",
  "status.Open": "Ouverte",
  "status.Released": "Payée",
  "status.Cancelled": "Remboursée",
  "status.Pending": "En cours d'examen",
  "status.Accepted": "Acceptée",
  "status.Rejected": "Rejetée",
  "check.heading": "Vérifier un nom de paquet",
  "check.inputPlaceholder": "ex. expresss",
  "scan.heading": "Scanner un lockfile",
};

const ES: Partial<Translations> = {
  "nav.check": "Verificar paquete",
  "nav.scan": "Escanear lockfile",
  "nav.github": "GitHub",
  "layout.footer.license": "MIT · Construido en Stellar Soroban",
  "hero.eyebrow": "En vivo en Stellar testnet",
  "hero.heading.prefix": "Recompensas financiadas,",
  "hero.heading.accent": "no avisos vacíos.",
  "board.heading": "Tablero de recompensas",
  "board.filter.all": "Todas",
  "board.filter.open": "Abiertas",
  "board.filter.paid": "Pagadas",
  "board.filter.refunded": "Reembolsadas",
  "status.Open": "Abierta",
  "status.Released": "Pagada",
  "status.Cancelled": "Reembolsada",
  "status.Pending": "En revisión",
  "status.Accepted": "Aceptada",
  "status.Rejected": "Rechazada",
  "check.heading": "Verificar nombre de paquete",
  "scan.heading": "Escanear un lockfile",
};

const DE: Partial<Translations> = {
  "nav.check": "Paket prüfen",
  "nav.scan": "Lockfile scannen",
  "nav.github": "GitHub",
  "layout.footer.license": "MIT · Gebaut auf Stellar Soroban",
  "hero.eyebrow": "Live auf Stellar Testnet",
  "hero.heading.prefix": "Finanzierte Prämien,",
  "hero.heading.accent": "keine leeren Advisories.",
  "board.heading": "Prämien-Übersicht",
  "board.filter.all": "Alle",
  "board.filter.open": "Offen",
  "board.filter.paid": "Bezahlt",
  "board.filter.refunded": "Erstattet",
  "status.Open": "Offen",
  "status.Released": "Bezahlt",
  "status.Cancelled": "Erstattet",
  "status.Pending": "In Prüfung",
  "status.Accepted": "Akzeptiert",
  "status.Rejected": "Abgelehnt",
  "check.heading": "Paketnamen prüfen",
  "scan.heading": "Lockfile scannen",
};

const TRANSLATIONS: Record<Locale, Partial<Translations>> = { en: EN, fr: FR, es: ES, de: DE };

function lookup(locale: Locale, key: keyof Translations): string {
  return (TRANSLATIONS[locale][key] ?? EN[key]) as string;
}

interface I18nContext {
  locale: Locale;
  setLocale: (l: Locale) => void;
  t: (key: keyof Translations, vars?: Record<string, string | number>) => string;
}

const Ctx = createContext<I18nContext | null>(null);

export function I18nProvider({ children }: { children: ReactNode }) {
  const [locale, setLocaleState] = useState<Locale>(readStored);

  const setLocale = (l: Locale) => {
    try {
      localStorage.setItem(STORAGE_KEY, l);
    } catch {
      // storage unavailable — still update state
    }
    setLocaleState(l);
  };

  useEffect(() => {
    document.documentElement.lang = locale;
  }, [locale]);

  const t = (key: keyof Translations, vars?: Record<string, string | number>): string => {
    let str = lookup(locale, key);
    if (vars) {
      for (const [k, v] of Object.entries(vars)) {
        str = str.replace(`{${k}}`, String(v));
      }
    }
    return str;
  };

  return <Ctx.Provider value={{ locale, setLocale, t }}>{children}</Ctx.Provider>;
}

export function useI18n(): I18nContext {
  const ctx = useContext(Ctx);
  if (!ctx) throw new Error("useI18n must be used inside I18nProvider");
  return ctx;
}
