import { useState, type ReactNode } from "react";
import { Link } from "react-router-dom";
import { explorer } from "../config";
import { friendlyError } from "../lib/errors";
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

export function AddressLink({
  address,
  avatar = false,
  copy = false,
}: {
  address: string;
  avatar?: boolean;
  /** Adds a button that copies the full address. */
  copy?: boolean;
}) {
  const isContract = address.startsWith("C");
  const explorerHref = isContract ? explorer.contract(address) : explorer.account(address);
  const content = (
    <>
      {avatar && <Identicon address={address} size={20} />}
      <span className="mono">{shortAddress(address)}</span>
    </>
  );

  // Contract addresses (e.g. tokens) have no profile page, so they link straight to the explorer.
  if (isContract) {
    return (
      <a className="address" href={explorerHref} target="_blank" rel="noreferrer" title={address}>
        {content}
      </a>
    );
  }

  const link = (
    <span className="address-link">
      <Link className="address" to={`/address/${address}`} title={address}>
        {content}
      </Link>
      <a
        className="address-explorer"
        href={explorerHref}
        target="_blank"
        rel="noreferrer"
        aria-label="View on Stellar Expert"
        title="View on Stellar Expert"
      >
        <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" aria-hidden>
          <path d="M14 3h7v7M21 3l-9 9M19 14v5a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2h5" />
        </svg>
      </a>
    </span>
  );

  if (!copy) return link;
  // The copy button sits beside the link, not inside it: a button inside an <a> is invalid HTML.
  return (
    <span className="address-copy">
      {link}
      <CopyButton value={address} label="Copy address" />
    </span>
  );
}

export function CopyButton({ value, label }: { value: string; label?: string }) {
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
      aria-label={label ?? copyLabel}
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

/** Placeholder for a block of text: `lines` skeleton lines. */
export function SkeletonText({ lines = 3, className = "" }: { lines?: number; className?: string }) {
  return (
    <span className={`skeleton-text ${className}`} aria-hidden>
      {Array.from({ length: lines }, (_, i) => (
        <span key={i} className="skeleton sk-line" aria-hidden />
      ))}
    </span>
  );
}

/** Card-shaped placeholder matching the BountyCard layout. */
export function SkeletonCard({ className = "" }: { className?: string }) {
  return (
    <div className={`card skeleton-card ${className}`} aria-hidden>
      <div className="card-top">
        <Skeleton className="sk-title" />
        <Skeleton className="sk-badge" />
      </div>
      <Skeleton className="sk-line" />
      <Skeleton className="sk-line sk-short" />
      <div className="card-foot">
        <Skeleton className="sk-reward" />
        <Skeleton className="sk-meta" />
      </div>
    </div>
  );
}

/** Placeholder for the bounty detail page: hero plus detail grid. */
export function SkeletonDetail({ className = "" }: { className?: string }) {
  return (
    <div className={`skeleton-detail ${className}`} aria-hidden>
      <div className="detail-hero">
        <Skeleton className="sk-title" />
        <Skeleton className="sk-line sk-short" />
        <Skeleton className="sk-badge" />
      </div>
      <div className="detail-grid">
        {Array.from({ length: 4 }, (_, i) => (
          <div key={i} className="detail-cell">
            <Skeleton className="sk-line sk-short" />
            <Skeleton className="sk-line" />
          </div>
        ))}
      </div>
    </div>
  );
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
  const { title, detail } = friendlyError(error);
  let retryLabel = "Retry";
  try {
    // eslint-disable-next-line react-hooks/rules-of-hooks
    const { t } = useI18n();
    retryLabel = t("ui.error.retry");
  } catch {
    // outside provider
  }
  return (
    <div className="state state-error" role="alert">
      <strong>{title}</strong>
      <span className="muted">{detail}</span>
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
