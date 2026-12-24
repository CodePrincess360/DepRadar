import { splitIssueRef } from "./format";
import type { Bounty } from "./types";

/** One typosquat signal that fired; mirrors `Signal` in crates/typosquat-wasm. */
export interface Signal {
  kind: "distance" | "keyboard" | "homoglyph" | "digit_swap" | "scope_confusion" | "combosquat";
  detail: string;
}

/** One candidate the scanner compared against; mirrors `Match` in crates/typosquat-wasm. */
export interface Match {
  name: string;
  /** Levenshtein distance from the scanned name; 0 for an exact match. */
  distance: number;
  /** 0 (no signal) to 100. */
  confidence: number;
}

/** The scanner's verdict for a package; mirrors `Detection` in crates/typosquat-wasm. */
export interface Detection {
  candidate: string;
  flagged: boolean;
  /** 0 (no signal) to 100. */
  confidence: number;
  signals: Signal[];
  /** Top-N closest known packages, best first. */
  matches: Match[];
}

/** The wasm-bindgen exports of `crates/typosquat-wasm` (built with `--target web`). */
interface ScannerModule {
  default: () => Promise<unknown>;
  scan: (name: string) => string;
}

let scanner: Promise<ScannerModule | null> | undefined;

/**
 * Loads the typosquat scorer compiled to WebAssembly from `public/wasm/`
 * (`npm run build:wasm`). Resolves to `null` when the module wasn't built,
 * so the dashboard still works without a Rust toolchain.
 */
function loadScanner(): Promise<ScannerModule | null> {
  scanner ??= import(/* @vite-ignore */ new URL("wasm/typosquat.js", document.baseURI).href)
    .then(async (mod: ScannerModule) => {
      await mod.default();
      return mod;
    })
    .catch(() => null);
  return scanner;
}

/** Scores `name` with the typosquat scanner, or `null` if the scanner isn't available. */
export async function detectPackage(name: string): Promise<Detection | null> {
  const mod = await loadScanner();
  return mod && (JSON.parse(mod.scan(name)) as Detection);
}

export interface CheckResult {
  /** 0.0 (clean) – 1.0 (very suspicious). */
  score: number;
  /** Closest known-good package name. */
  nearest: string;
  /** Edit distance to `nearest`. */
  distance: number;
  /** True when a homoglyph substitution was detected. */
  homoglyph: boolean;
}

// ─── Levenshtein ────────────────────────────────────────────────────────────

function levenshtein(a: string, b: string): number {
  if (a === b) return 0;
  if (a.length === 0) return b.length;
  if (b.length === 0) return a.length;
  let prev = Array.from({ length: b.length + 1 }, (_, i) => i);
  for (let i = 1; i <= a.length; i++) {
    const curr = [i];
    for (let j = 1; j <= b.length; j++) {
      const cost = a[i - 1] === b[j - 1] ? 0 : 1;
      curr[j] = Math.min(curr[j - 1] + 1, prev[j] + 1, prev[j - 1] + cost);
    }
    prev = curr;
  }
  return prev[b.length];
}

// ─── Homoglyph normalisation ─────────────────────────────────────────────────

const HOMOGLYPH_MAP: Record<string, string> = {
  // Cyrillic
  "\u0430": "a", "\u0435": "e", "\u043E": "o", "\u0440": "r", "\u0441": "c",
  "\u0445": "x", "\u0456": "i", "\u0458": "j",
  // Greek
  "\u03BF": "o", "\u03B1": "a", "\u03B5": "e", "\u03BD": "v",
  // Full-width ASCII (U+FF01..U+FF5E → U+0021..U+007E)
};

function normalise(name: string): string {
  let out = "";
  for (const ch of name) {
    const cp = ch.codePointAt(0)!;
    if (cp >= 0xff01 && cp <= 0xff5e) {
      out += String.fromCodePoint(cp - 0xfee0);
    } else {
      out += HOMOGLYPH_MAP[ch] ?? ch;
    }
  }
  return out;
}

// ─── Popular package reference list (abbreviated, embedded) ─────────────────
// In production the full list comes from the wasm module.

const POPULAR: string[] = [
  "react","react-dom","lodash","express","axios","typescript","next","vue","angular",
  "webpack","babel","eslint","prettier","jest","vite","rollup","esbuild","tailwindcss",
  "postcss","sass","requests","numpy","pandas","flask","django","fastapi","scipy",
  "matplotlib","pytest","pip","setuptools","wheel","click","pydantic","sqlalchemy",
  "commander","chalk","dotenv","uuid","moment","dayjs","date-fns","ramda","rxjs",
  "mobx","redux","zustand","immer","zod","yup","joi","ajv","cors","helmet",
  "morgan","body-parser","multer","socket.io","ws","jsonwebtoken","bcrypt","crypto-js",
];

// ─── Public API ──────────────────────────────────────────────────────────────

const DISTANCE_THRESHOLD = 2;

/**
 * Pure-TypeScript fallback for the typosquat scorer, used by the `/check` and
 * `/scan` pages so they work end-to-end without the wasm binary.
 */
export async function checkName(name: string): Promise<CheckResult> {
  if (!name) return { score: 0, nearest: "", distance: Infinity, homoglyph: false };

  const normalised = normalise(name);
  const wasNormalised = normalised !== name;

  let nearest = "";
  let minDist = Infinity;

  for (const pkg of POPULAR) {
    if (pkg === name) return { score: 0, nearest: pkg, distance: 0, homoglyph: false };
    const d = levenshtein(name, pkg);
    if (d < minDist) { minDist = d; nearest = pkg; }
  }

  // Check whether the normalised form exactly matches a popular package.
  const homoglyphMatch = wasNormalised && POPULAR.includes(normalised);
  if (homoglyphMatch && nearest === "") nearest = normalised;

  const distanceHit = minDist > 0 && minDist <= DISTANCE_THRESHOLD;

  if (!distanceHit && !homoglyphMatch) {
    return { score: 0, nearest, distance: minDist, homoglyph: false };
  }

  // Score: 0.5 base + up to 0.3 for closeness + 0.2 for homoglyph.
  let score = 0.5;
  if (distanceHit) score += 0.3 * (1 - (minDist - 1) / DISTANCE_THRESHOLD);
  if (homoglyphMatch) score += 0.2;

  return { score: Math.min(score, 1), nearest, distance: minDist, homoglyph: homoglyphMatch };
}

const PACKAGE_NAME = /^(@[a-z0-9][\w.~-]*\/)?[a-z0-9][\w.~-]*/i;

/**
 * The package a bounty is about: its structured `package` field when set,
 * otherwise the first token of the issue reference after the ecosystem
 * prefix (`npm:expresss typosquat of express` → `expresss`), without any
 * `@version` suffix.
 */
export function bountyPackage(bounty: Pick<Bounty, "issueRef" | "package">): string | null {
  if (bounty.package) return bounty.package;
  const match = PACKAGE_NAME.exec(splitIssueRef(bounty.issueRef).text.trim());
  return match ? match[0] : null;
}
