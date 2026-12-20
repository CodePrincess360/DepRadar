/**
 * Client-side typosquat detection.
 *
 * The Rust/wasm module is loaded lazily on first use. Until the real wasm
 * build is wired in, this module provides a pure-TypeScript fallback that
 * implements the same edit-distance + homoglyph logic so the UI works
 * end-to-end without the wasm binary.
 */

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
  "\u0445": "x", "\u0440": "r", "\u0456": "i", "\u0458": "j",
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
