import { useTranslation } from "react-i18next";
import { useAsync } from "../lib/useAsync";
import {
  getAdmin,
  getPendingAdmin,
  CONTRACT_ID,
  NETWORK,
} from "../lib/contract";
import { DRIPS_PROJECT_URL, getDripsSplits } from "../lib/drips";

export function About() {
  const { t } = useTranslation();
  const admin = useAsync(getAdmin, "admin");
  const pendingAdmin = useAsync(getPendingAdmin, "pendingAdmin");
  const splits = useAsync(getDripsSplits, "dripsSplits");

  return (
    <div className="page about-page">
      <h1>{t("about.title")}</h1>
      <p className="about-intro">{t("about.intro")}</p>

      <section className="about-section" aria-labelledby="contract-heading">
        <h2 id="contract-heading">{t("about.contract")}</h2>
        <dl className="about-details">
          <dt>{t("about.contractId")}</dt>
          <dd data-testid="contract-id" className="about-value">
            {CONTRACT_ID ?? t("about.unknown")}
          </dd>
          <dt>{t("about.network")}</dt>
          <dd data-testid="network" className="about-value">
            {NETWORK ?? t("about.unknown")}
          </dd>
        </dl>
      </section>

      <section className="about-section" aria-labelledby="admin-heading">
        <h2 id="admin-heading">{t("about.administration")}</h2>
        {admin.status === "loading" && <p>{t("about.loadingAdmin")}</p>}
        {admin.status === "error" && (
          <p className="error" role="alert">
            {t("about.failedAdmin", { message: admin.error.message })}
          </p>
        )}
        {admin.status === "success" && (
          <dl className="about-details">
            <dt>{t("about.currentAdmin")}</dt>
            <dd data-testid="current-admin" className="about-value">
              {admin.data ?? t("about.notSet")}
            </dd>
            <dt>{t("about.pendingAdmin")}</dt>
            <dd data-testid="pending-admin" className="about-value">
              {pendingAdmin.status === "loading"
                ? t("about.loading")
                : pendingAdmin.status === "error"
                  ? t("about.unavailable")
                  : (pendingAdmin.data ?? t("about.none"))}
            </dd>
          </dl>
        )}
      </section>

      <section className="about-section" aria-labelledby="funding-heading">
        <h2 id="funding-heading">{t("about.funding")}</h2>
        <p>{t("about.fundingDescription")}</p>
        <p>
          <a
            href={DRIPS_PROJECT_URL}
            target="_blank"
            rel="noopener noreferrer"
            data-testid="drips-link"
          >
            {t("about.dripsProject")}
          </a>
        </p>
        {splits.status === "loading" && <p>{t("about.loadingSplits")}</p>}
        {splits.status === "error" && (
          <p className="error" role="alert">
            {t("about.failedSplits", { message: splits.error.message })}
          </p>
        )}
        {splits.status === "success" &&
          (splits.data && splits.data.length > 0 ? (
            <dl className="about-details" data-testid="drips-splits">
              {splits.data.map((split) => (
                <div key={split.recipient}>
                  <dt>{split.recipient}</dt>
                  <dd>{split.weight}%</dd>
                </div>
              ))}
            </dl>
          ) : (
            <p data-testid="drips-splits-empty">{t("about.noSplits")}</p>
          ))}
      </section>

      <section className="about-section" aria-labelledby="rules-heading">
        <h2 id="rules-heading">{t("about.rules")}</h2>

        <h3>{t("about.claims")}</h3>
        <ul>
          <li>{t("about.claimsRule1")}</li>
          <li>{t("about.claimsRule2")}</li>
          <li>{t("about.claimsRule3")}</li>
        </ul>

        <h3>{t("about.refunds")}</h3>
        <ul>
          <li>{t("about.refundsRule1")}</li>
          <li>{t("about.refundsRule2")}</li>
        </ul>
      </section>
    </div>
  );
}

export default About;
