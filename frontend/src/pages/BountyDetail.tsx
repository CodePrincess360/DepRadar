import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Link, useParams } from "react-router-dom";
import { AdminReview, TxLink } from "../components/AdminReview";
import { CreatorCancel } from "../components/CreatorCancel";
import { ScannerDetection } from "../components/ScannerDetection";
import { SubmitClaim } from "../components/SubmitClaim";
import { AddressLink, CopyButton, Empty, ErrorState, Identicon, Skeleton, StatusBadge } from "../components/ui";
import { NATIVE_XLM_SAC } from "../config";
import { getBounty, listClaims } from "../lib/contract";
import {
  formatAmount,
  formatDate,
  formatDuration,
  refToUrl,
  reclaimAt,
  relativeTime,
  splitIssueRef,
  timeLeft,
  tokenSymbol,
} from "../lib/format";
import { bountyTimeline, type TimelineEvent } from "../lib/insights";
import { bountyPackage } from "../lib/typosquat";
import type { Bounty, Claim } from "../lib/types";
import { useAsync } from "../lib/useAsync";
import { useNow } from "../lib/useNow";
import { useTokenInfo } from "../lib/useTokenInfo";

export function BountyDetail() {
  const { t } = useTranslation();
  const idParam = useParams().id;
  const id = Number(idParam);
  /** Hash of the last wallet-signed action; kept here so it survives the reload it triggers. */
  const [lastTx, setLastTx] = useState<string | null>(null);
  const state = useAsync(async () => {
    if (!Number.isInteger(id) || id < 1) return null;
    const bounty = await getBounty(id);
    return bounty && { bounty, claims: await listClaims(bounty) };
  }, `bounty:${idParam}`);

  return (
    <div className="detail">
      <Link to="/" className="back">
        {t("app.backToBoard")}
      </Link>

      {state.status === "loading" && <DetailSkeleton />}
      {state.status === "error" && <ErrorState error={state.error} onRetry={state.reload} />}
      {state.status === "success" && state.data === null && <Empty>{t("app.bountyMissing", { id: idParam })}</Empty>}
      {state.status === "success" && lastTx && (
        <p className="notice">
          Action submitted. <TxLink hash={lastTx} />
        </p>
      )}
      {state.status === "success" && state.data && (
        <Detail
          bounty={state.data.bounty}
          claims={state.data.claims}
          onAction={(hash) => {
            setLastTx(hash);
            state.reload();
          }}
          onChanged={state.reload}
        />
      )}
    </div>
  );
}

function Detail({
  bounty,
  claims,
  onAction,
  onChanged,
}: {
  bounty: Bounty;
  claims: Claim[];
  onAction: (txHash: string) => void;
  onChanged: () => void;
}) {
  const { t } = useTranslation();
  const token = useTokenInfo(bounty.token);
  const { ecosystem, text } = splitIssueRef(bounty.issueRef);
  const timeline = bountyTimeline(bounty, claims);
  const packageName = bountyPackage(bounty);
  const now = useNow();
  const pastDeadline = bounty.deadline <= now;
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    if (!copied) return;
    const timer = window.setTimeout(() => setCopied(false), 2000);
    return () => window.clearTimeout(timer);
  }, [copied]);

  const copyLink = async () => {
    const url = `${window.location.origin}/bounty/${bounty.id}`;
    try {
      await navigator.clipboard.writeText(url);
      setCopied(true);
    } catch {
      setCopied(false);
    }
  };

  return (
    <>
      <header className={`detail-hero status-${bounty.status.toLowerCase()}`}>
        <div className="detail-hero-main">
          <div className="card-top">
            <span className="card-id mono">{t("bounty.id", { id: bounty.id })}</span>
            {ecosystem && <span className="eco">{ecosystem}</span>}
            <StatusBadge status={bounty.status} />
          </div>
          <h1>{text}</h1>
          <p className="muted">
            {t("bounty.fundedBy", { address: "", date: "" })}
            <AddressLink address={bounty.creator} avatar copy /> {formatDate(bounty.createdAt)}
          </p>
          <button
            type="button"
            className="btn btn-ghost copy-link"
            onClick={copyLink}
            aria-label={t("bounty.copyLink", { defaultValue: "Copy link" })}
          >
            {copied ? t("bounty.linkCopied", { defaultValue: "Copied!" }) : t("bounty.copyLink", { defaultValue: "Copy link" })}
          </button>
        </div>
        <div className="detail-reward">
          <span className="reward-label">{t("bounty.reward")}</span>
          <span className="reward-amount">{formatAmount(bounty.amount, token?.decimals)}</span>
          <span className="reward-token">{tokenSymbol(bounty.token, token?.symbol)}</span>
        </div>
      </header>

      <div className="detail-grid">
        <section>
          {bounty.status === "Open" && <SubmitClaim bounty={bounty} onSubmitted={onChanged} />}
          <h2>{t("bounty.timeline")}</h2>
          <ol className="timeline">
            {timeline.map((e, i) => (
              <TimelineItem key={i} event={e} />
            ))}
          </ol>
          <AdminReview bounty={bounty} claims={claims} onAction={onAction} />
        </section>

        <aside className="facts">
          <h2>{t("bounty.details")}</h2>
          <dl>
            <div>
              <dt>{t("bounty.status")}</dt>
              <dd>
                <StatusBadge status={bounty.status} />
              </dd>
            </div>
            <div>
              <dt>{t("bounty.claims")}</dt>
              <dd>{t("bounty.claimsSummary", { total: bounty.claimCount, review: bounty.pendingClaims })}</dd>
            </div>
            <div>
              <dt>{t("bounty.claimsClose")}</dt>
              <dd>
                {formatDate(bounty.deadline)}
                {bounty.status === "Open" && (
                  <span className="muted"> · {timeLeft(bounty.deadline, now) ?? relativeTime(bounty.deadline, now)}</span>
                )}
              </dd>
            </div>
            <div>
              <dt>{t("bounty.token")}</dt>
              <dd>
                {tokenSymbol(bounty.token, token?.symbol)}
                {bounty.token === NATIVE_XLM_SAC ? <span className="muted"> · {t("bounty.native")}</span> : null}{" "}
                <AddressLink address={bounty.token} copy />
              </dd>
            </div>
            <div>
              <dt>{t("bounty.findingRef")}</dt>
              <dd className="ref">
                <RefText refValue={bounty.issueRef} />
                <CopyButton value={bounty.issueRef} />
              </dd>
            </div>
          </dl>
          <CreatorCancel bounty={bounty} onAction={onAction} />
          {bounty.status === "Open" && pastDeadline && <ReviewNotice deadline={bounty.deadline} now={now} />}
          {packageName && <ScannerDetection name={packageName} />}
        </aside>
      </div>
    </>
  );
}

/** Shown after the deadline while claims are still open to review. */
function ReviewNotice({ deadline, now }: { deadline: number; now: number }) {
  const reclaimIn = reclaimAt(deadline) - now;
  return (
    <p className="muted review-notice">
      Under review — creator can reclaim {reclaimIn > 0 ? `in ${formatDuration(reclaimIn)}` : "now"}
    </p>
  );
}

function RefText({ refValue }: { refValue: string }) {
  const url = refToUrl(refValue);
  if (!url) return <code>{refValue}</code>;
  return (
    <a href={url} target="_blank" rel="noreferrer">
      {refValue}
    </a>
  );
}

function TimelineItem({ event }: { event: TimelineEvent }) {
  const { t } = useTranslation();
  const tone = event.claim ? event.claim.status.toLowerCase() : event.kind;
  return (
    <li className={`tl tl-${tone} ${event.upcoming ? "tl-upcoming" : ""}`}>
      <span className="tl-dot" aria-hidden />
      <div className="tl-body">
        <div className="tl-head">
          <strong>{event.title}</strong>
          {event.claim && event.kind === "claim" && <StatusBadge status={event.claim.status} />}
        </div>
        {event.at !== undefined && (
          <span className="muted tl-time">
            {formatDate(event.at)} · {relativeTime(event.at)}
          </span>
        )}
        {event.claim && event.kind === "claim" && (
          <div className="claim-box">
            <Identicon address={event.claim.claimant} />
            <div>
              <AddressLink address={event.claim.claimant} />
              <p className="proof">
                <RefText refValue={event.claim.proofRef} />
              </p>
            </div>
          </div>
        )}
        {event.kind === "paid" && event.claim && (
          <p className="muted">
            {t("bounty.sentTo", { address: "" })}
            <AddressLink address={event.claim.claimant} avatar />
          </p>
        )}
      </div>
    </li>
  );
}

function DetailSkeleton() {
  return (
    <div aria-hidden>
      <div className="detail-hero">
        <div className="detail-hero-main">
          <Skeleton className="sk-sm" />
          <Skeleton className="sk-h1" />
          <Skeleton className="sk-title" />
        </div>
        <Skeleton className="sk-reward" />
      </div>
      <div className="detail-grid">
        <div>
          {[0, 1, 2].map((i) => (
            <Skeleton key={i} className="sk-block" />
          ))}
        </div>
        <Skeleton className="sk-block sk-tall" />
      </div>
    </div>
  );
}
