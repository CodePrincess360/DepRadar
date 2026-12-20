import { useSearchParams } from "react-router-dom";
import { BountyCard, BountyCardSkeleton } from "../components/BountyCard";
import { Radar } from "../components/Radar";
import { Empty, ErrorState, Skeleton } from "../components/ui";
import { listBounties } from "../lib/contract";
import { formatAmount } from "../lib/format";
import { boardStats } from "../lib/insights";
import { useI18n } from "../lib/i18n";
import type { Bounty, BountyStatus } from "../lib/types";
import { useAsync } from "../lib/useAsync";

type FilterKey = "all" | "open" | "paid" | "refunded";

interface Filter {
  key: FilterKey;
  labelKey: string;
  status?: BountyStatus;
}

const FILTERS: Filter[] = [
  { key: "all",      labelKey: "board.filter.all" },
  { key: "open",     labelKey: "board.filter.open",     status: "Open" },
  { key: "paid",     labelKey: "board.filter.paid",     status: "Released" },
  { key: "refunded", labelKey: "board.filter.refunded", status: "Cancelled" },
];

export function BountyList() {
  const { t } = useI18n();
  const state = useAsync(listBounties, "bounties");
  const [params, setParams] = useSearchParams();
  const filter = FILTERS.find((f) => f.key === params.get("status")) ?? FILTERS[0];
  const bounties = state.status === "success" ? state.data : [];
  const shown = filter.status ? bounties.filter((b) => b.status === filter.status) : bounties;

  return (
    <>
      <section className="hero">
        <div className="hero-copy">
          <p className="eyebrow">
            <span className="live-dot" aria-hidden /> {t("hero.eyebrow")}
          </p>
          <h1>
            {t("hero.heading.prefix")} <span className="grad">{t("hero.heading.accent")}</span>
          </h1>
          <p className="lede">{t("hero.lede")}</p>
          <HeroStats bounties={state.status === "success" ? state.data : null} />
        </div>
        <Radar bounties={bounties} />
      </section>

      <section className="board">
        <div className="board-head">
          <h2>{t("board.heading")}</h2>
          <div className="chips" role="tablist" aria-label={t("board.heading")}>
            {FILTERS.map((f) => {
              const count = f.status ? bounties.filter((b) => b.status === f.status).length : bounties.length;
              return (
                <button
                  key={f.key}
                  type="button"
                  role="tab"
                  aria-selected={f.key === filter.key}
                  className={`chip ${f.key === filter.key ? "chip-on" : ""}`}
                  onClick={() => setParams(f.key === "all" ? {} : { status: f.key })}
                >
                  {t(f.labelKey as Parameters<typeof t>[0])}
                  {state.status === "success" && <span className="chip-count">{count}</span>}
                </button>
              );
            })}
          </div>
        </div>

        {state.status === "loading" && (
          <div className="grid">
            {[0, 1, 2].map((i) => (
              <BountyCardSkeleton key={i} />
            ))}
          </div>
        )}
        {state.status === "error" && <ErrorState error={state.error} onRetry={state.reload} />}
        {state.status === "success" &&
          (shown.length === 0 ? (
            <Empty>
              {bounties.length === 0
                ? t("board.empty.none")
                : t("board.empty.filtered", { status: t(filter.labelKey as Parameters<typeof t>[0]).toLowerCase() })}
            </Empty>
          ) : (
            <div className="grid">
              {shown.map((b) => (
                <BountyCard key={b.id} bounty={b} />
              ))}
            </div>
          ))}
      </section>
    </>
  );
}

function HeroStats({ bounties }: { bounties: Bounty[] | null }) {
  const { t } = useI18n();
  const stats = bounties && boardStats(bounties);
  const items = [
    { label: t("hero.stat.paidXlm"),   value: stats && formatAmount(stats.paidXlm),   accent: true },
    { label: t("hero.stat.lockedXlm"), value: stats && formatAmount(stats.lockedXlm) },
    { label: t("hero.stat.total"),     value: stats && String(stats.total) },
    { label: t("hero.stat.claims"),    value: stats && String(stats.claims) },
  ];
  return (
    <dl className="hero-stats">
      {items.map((i) => (
        <div key={i.label} className={i.accent ? "stat stat-accent" : "stat"}>
          <dd>{i.value ?? <Skeleton className="sk-stat" />}</dd>
          <dt>{i.label}</dt>
        </div>
      ))}
    </dl>
  );
}
