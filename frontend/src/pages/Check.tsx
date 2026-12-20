import { useEffect, useRef, useState } from "react";
import { checkName, type CheckResult } from "../lib/typosquat";
import { useI18n } from "../lib/i18n";
import { Empty, ErrorState } from "../components/ui";

type State =
  | { status: "idle" }
  | { status: "loading" }
  | { status: "error"; error: Error }
  | { status: "done"; result: CheckResult; name: string };

const SUSPICIOUS_THRESHOLD = 0.5;

export function Check() {
  const { t } = useI18n();
  const [input, setInput] = useState("");
  const [state, setState] = useState<State>({ status: "idle" });
  const debounceRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  useEffect(() => {
    if (debounceRef.current) clearTimeout(debounceRef.current);
    const trimmed = input.trim();
    if (!trimmed) {
      setState({ status: "idle" });
      return;
    }
    setState({ status: "loading" });
    debounceRef.current = setTimeout(() => {
      checkName(trimmed)
        .then((result) => setState({ status: "done", result, name: trimmed }))
        .catch((err: unknown) =>
          setState({ status: "error", error: err instanceof Error ? err : new Error(String(err)) }),
        );
    }, 300);
    return () => {
      if (debounceRef.current) clearTimeout(debounceRef.current);
    };
  }, [input]);

  return (
    <div className="check-page">
      <div className="page-hero">
        <h1>{t("check.heading")}</h1>
        <p className="lede">{t("check.description")}</p>
      </div>

      <div className="check-input-wrap">
        <label htmlFor="check-input" className="check-label">
          {t("check.inputLabel")}
        </label>
        <input
          id="check-input"
          className="check-input mono"
          type="text"
          autoComplete="off"
          spellCheck={false}
          placeholder={t("check.inputPlaceholder")}
          value={input}
          onChange={(e) => setInput(e.target.value)}
        />
      </div>

      <div className="check-result" aria-live="polite">
        {state.status === "idle" && <Empty>{t("check.idle")}</Empty>}
        {state.status === "loading" && (
          <div className="state" role="status">
            <span className="spinner" aria-hidden />
          </div>
        )}
        {state.status === "error" && <ErrorState error={state.error} />}
        {state.status === "done" && <ResultCard result={state.result} name={state.name} />}
      </div>
    </div>
  );
}

function ResultCard({ result, name }: { result: CheckResult; name: string }) {
  const { t } = useI18n();
  const suspicious = result.score >= SUSPICIOUS_THRESHOLD;

  return (
    <div className={`result-card ${suspicious ? "result-suspicious" : "result-clean"}`}>
      <div className="result-header">
        <span className="mono result-name">{name}</span>
        <span className={`badge ${suspicious ? "badge-open" : "badge-released"}`}>
          <span className="badge-dot" aria-hidden />
          {suspicious ? t("check.suspicious") : t("check.clean")}
        </span>
      </div>

      {suspicious && (
        <dl className="result-details">
          {result.distance !== Infinity && (
            <>
              <div>
                <dt>{t("check.nearestLabel")}</dt>
                <dd className="mono">{result.nearest}</dd>
              </div>
              <div>
                <dt>{t("check.distanceLabel")}</dt>
                <dd>{result.distance}</dd>
              </div>
            </>
          )}
          <div>
            <dt>{t("check.homoglyphLabel")}</dt>
            <dd>{result.homoglyph ? "✓" : "—"}</dd>
          </div>
          <div>
            <dt>{t("check.scoreLabel")}</dt>
            <dd>{(result.score * 100).toFixed(0)}%</dd>
          </div>
        </dl>
      )}
    </div>
  );
}
