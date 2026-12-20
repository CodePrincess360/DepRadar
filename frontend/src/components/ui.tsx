import { useState, type ReactNode } from "react";
import { explorer } from "../config";
import { shortAddress } from "../lib/format";
import { BOUNTY_LABEL, CLAIM_LABEL } from "../lib/insights";
import { useI18n } from "../lib/i18n";
import type { BountyStatus, ClaimStatus } from "../lib/types";

const LABELS: Record<string, string> = { ...BOUNTY_LABEL, ...CLAIM_LABEL };

export function StatusBadge({ status }: { status: BountyStatus | ClaimStatus }) {
  // Try i18n first; fall back to the legacy label map for tests that don't
  // mount I18nProvider.
  let label: string;
  try {
    // eslint-disable-next-line react-hooks/rules-of-hooks
    const { t } = useI18n();
    label = t(`status.${status}` as Parameters<typeof t>[0]);
  } catch {
    label = LABELS[status] ?? status;
  }
  return (
    <span className={`badge badge-${status.toLowerCase()}`}>
      <span className="badge-dot" aria-hidden />
      {label}
    </span>
  );
}

/** Deterministic two-tone avatar for a Stellar address. */
export function Identicon({ address, size = 28 }: { address: string; size?: number }) {
  let h = 0;
  for (const ch of address) h = (h * 31 + ch.charCodeAt(0)) >>> 0;
  const hue = h % 360;
  return (
    <span
      className="identicon"
      aria-hidden
      style={{
        width: size,
        height: size,
        background: `linear-gradient(135deg, hsl(${hue} 70% 55%), hsl(${(hue + 60) % 360} 70% 35%))`,
      }}
    />
  );
}

export function AddressLink({ address, avatar = false }: { address: string; avatar?: boolean }) {
  const href = address.startsWith("C") ? explorer.contract(address) : explorer.account(address);
  return (
    <a className="address" href={href} target="_blank" rel="noreferrer" title={address}>
      {avatar && <Identicon address={address} size={20} />}
      <span className="mono">{shortAddress(address)}</span>
    </a>
  );
}

export function CopyButton({ value }: { value: string }) {
  const [copied, setCopied] = useState(false);
  let copyLabel = "Copy";
  let copiedLabel = "Copied";
  try {
    // eslint-disable-next-line react-hooks/rules-of-hooks
    const { t } = useI18n();
    copyLabel = t("ui.copy");
    copiedLabel = t("ui.copied");
  } catch {
    // outside provider — use defaults
  }
  return (
    <button
      type="button"
      className="copy"
      aria-label={copyLabel}
      onClick={() => {
        navigator.clipboard?.writeText(value).then(() => {
          setCopied(true);
          setTimeout(() => setCopied(false), 1500);
        });
      }}
    >
      {copied ? copiedLabel : copyLabel}
    </button>
  );
}

export function Skeleton({ className = "" }: { className?: string }) {
  return <span className={`skeleton ${className}`} aria-hidden />;
}

export function Loading({ label }: { label?: string }) {
  let defaultLabel = "Scanning testnet…";
  try {
    // eslint-disable-next-line react-hooks/rules-of-hooks
    const { t } = useI18n();
    defaultLabel = t("ui.loading");
  } catch {
    // outside provider
  }
  return (
    <div className="state" role="status">
      <span className="spinner" aria-hidden /> {label ?? defaultLabel}
    </div>
  );
}

export function ErrorState({ error, onRetry }: { error: Error; onRetry?: () => void }) {
  let heading = "Couldn't read the contract.";
  let retryLabel = "Retry";
  try {
    // eslint-disable-next-line react-hooks/rules-of-hooks
    const { t } = useI18n();
    heading = t("ui.error.heading");
    retryLabel = t("ui.error.retry");
  } catch {
    // outside provider
  }
  return (
    <div className="state state-error" role="alert">
      <strong>{heading}</strong>
      <span className="muted">{error.message}</span>
      {onRetry && (
        <button type="button" className="btn" onClick={onRetry}>
          {retryLabel}
        </button>
      )}
    </div>
  );
}

export function Empty({ children }: { children: ReactNode }) {
  return <div className="state muted">{children}</div>;
}
