import { useRef, useState } from "react";
import { checkName, type CheckResult } from "../lib/typosquat";
import { useI18n } from "../lib/i18n";
import { Empty, ErrorState } from "../components/ui";

interface ScanRow {
  name: string;
  result: CheckResult;
}

type State =
  | { status: "idle" }
  | { status: "scanning"; total: number; done: number }
  | { status: "error"; error: Error }
  | { status: "done"; rows: ScanRow[]; total: number };

const SUSPICIOUS_THRESHOLD = 0.5;

function parseLockfile(text: string): string[] | null {
  let lock: Record<string, unknown>;
  try {
    lock = JSON.parse(text) as Record<string, unknown>;
  } catch {
    return null;
  }

  // v2/v3: packages key
  if (lock.packages && typeof lock.packages === "object") {
    return Object.keys(lock.packages as Record<string, unknown>)
      .filter((k) => k.startsWith("node_modules/"))
      .map((k) => k.replace(/^node_modules\//, "").replace(/\/node_modules\/.+/, ""))
      .filter(Boolean);
  }

  // v1: dependencies key
  if (lock.dependencies && typeof lock.dependencies === "object") {
    return Object.keys(lock.dependencies as Record<string, unknown>);
  }

  return null;
}

const BATCH = 20;

async function scanNames(
  names: string[],
  onProgress: (done: number) => void,
): Promise<ScanRow[]> {
  const rows: ScanRow[] = [];
  for (let i = 0; i < names.length; i += BATCH) {
    const batch = names.slice(i, i + BATCH);
    const results = await Promise.all(batch.map((n) => checkName(n)));
    for (let j = 0; j < batch.length; j++) {
      rows.push({ name: batch[j], result: results[j] });
    }
    onProgress(Math.min(i + BATCH, names.length));
  }
  return rows;
}

export function Scan() {
  const { t } = useI18n();
  const [state, setState] = useState<State>({ status: "idle" });
  const [invalidFile, setInvalidFile] = useState(false);
  const inputRef = useRef<HTMLInputElement>(null);

  async function handleFile(file: File) {
    setInvalidFile(false);
    const text = await file.text();
    const names = parseLockfile(text);
    if (!names || names.length === 0) {
      setInvalidFile(true);
      return;
    }

    const unique = [...new Set(names)];
    setState({ status: "scanning", total: unique.length, done: 0 });

    try {
      const rows = await scanNames(unique, (done) =>
        setState({ status: "scanning", total: unique.length, done }),
      );
      setState({ status: "done", rows, total: unique.length });
    } catch (err: unknown) {
      setState({
        status: "error",
        error: err instanceof Error ? err : new Error(String(err)),
      });
    }
  }

  function onInputChange(e: React.ChangeEvent<HTMLInputElement>) {
    const file = e.target.files?.[0];
    if (file) handleFile(file);
  }

  function onDrop(e: React.DragEvent) {
    e.preventDefault();
    const file = e.dataTransfer.files[0];
    if (file) handleFile(file);
  }

  return (
    <div className="scan-page">
      <div className="page-hero">
        <h1>{t("scan.heading")}</h1>
        <p className="lede">{t("scan.description")}</p>
      </div>

      <div
        className="dropzone"
        role="button"
        tabIndex={0}
        aria-label={t("scan.dropLabel")}
        onClick={() => inputRef.current?.click()}
        onKeyDown={(e) => e.key === "Enter" && inputRef.current?.click()}
        onDrop={onDrop}
        onDragOver={(e) => e.preventDefault()}
      >
        <span className="dropzone-label">{t("scan.dropLabel")}</span>
        <span className="dropzone-privacy muted">{t("scan.privacy")}</span>
        <input
          ref={inputRef}
          type="file"
          accept=".json,application/json"
          className="sr-only"
          onChange={onInputChange}
          aria-hidden
        />
      </div>

      {invalidFile && (
        <p className="scan-error" role="alert">
          {t("scan.invalidFile")}
        </p>
      )}

      <div aria-live="polite">
        {state.status === "idle" && null}
        {state.status === "scanning" && (
          <div className="state" role="status">
            <span className="spinner" aria-hidden />
            {state.done}/{state.total}
          </div>
        )}
        {state.status === "error" && <ErrorState error={state.error} />}
        {state.status === "done" && <Results rows={state.rows} total={state.total} />}
      </div>
    </div>
  );
}

function Results({ rows, total }: { rows: ScanRow[]; total: number }) {
  const { t } = useI18n();
  const hits = rows.filter((r) => r.result.score >= SUSPICIOUS_THRESHOLD);
  const cleanCount = total - hits.length;

  if (hits.length === 0) {
    return <Empty>{t("scan.results.empty", { total })}</Empty>;
  }

  return (
    <div className="scan-results">
      <div className="scan-summary">
        <span>{t("scan.results.total", { total })}</span>
        <span className="badge badge-open">
          <span className="badge-dot" aria-hidden />
          {t("scan.results.hits", { count: hits.length })}
        </span>
        <span className="muted">{t("scan.results.clean", { count: cleanCount })}</span>
      </div>

      <table className="scan-table">
        <thead>
          <tr>
            <th>{t("scan.col.package")}</th>
            <th>{t("scan.col.score")}</th>
            <th>{t("scan.col.nearest")}</th>
          </tr>
        </thead>
        <tbody>
          {hits
            .sort((a, b) => b.result.score - a.result.score)
            .map(({ name, result }) => (
              <tr key={name}>
                <td className="mono">{name}</td>
                <td>{(result.score * 100).toFixed(0)}%</td>
                <td className="mono">{result.nearest}</td>
              </tr>
            ))}
        </tbody>
      </table>
    </div>
  );
}
