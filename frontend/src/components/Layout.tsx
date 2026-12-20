import { useEffect } from "react";
import { Link, Outlet, useLocation } from "react-router-dom";
import { CONTRACT_ID, NETWORK, explorer } from "../config";
import { LOCALE_LABELS, type Locale, useI18n } from "../lib/i18n";
import { shortAddress } from "../lib/format";

export function Layout() {
  const { pathname } = useLocation();
  const { locale, setLocale, t } = useI18n();

  useEffect(() => {
    window.scrollTo(0, 0);
  }, [pathname]);

  return (
    <div className="app">
      <div className="bg-grid" aria-hidden />
      <header className="topbar">
        <div className="topbar-inner">
          <Link to="/" className="brand">
            <span className="brand-mark" aria-hidden>
              <span className="brand-sweep" />
            </span>
            DepRadar
          </Link>
          <nav className="topbar-meta">
            <span className="net">
              <span className="live-dot" aria-hidden />
              {NETWORK}
            </span>
            <a href={explorer.contract(CONTRACT_ID)} target="_blank" rel="noreferrer" className="mono hide-sm">
              {shortAddress(CONTRACT_ID)}
            </a>
            <Link to="/check" className="btn btn-ghost hide-sm">
              {t("nav.check")}
            </Link>
            <Link to="/scan" className="btn btn-ghost hide-sm">
              {t("nav.scan")}
            </Link>
            <a className="btn btn-ghost" href="https://github.com/DepRadarOrg/DepRadar" target="_blank" rel="noreferrer">
              {t("nav.github")}
            </a>
            <label className="lang-label" htmlFor="locale-select" aria-label="Language">
              <select
                id="locale-select"
                className="lang-select"
                value={locale}
                onChange={(e) => setLocale(e.target.value as Locale)}
              >
                {(Object.entries(LOCALE_LABELS) as [Locale, string][]).map(([code, label]) => (
                  <option key={code} value={code}>
                    {label}
                  </option>
                ))}
              </select>
            </label>
          </nav>
        </div>
      </header>
      <main className="content">
        <Outlet />
      </main>
      <footer className="footer">
        <span>{t("layout.footer.description")}</span>
        <span className="muted">{t("layout.footer.license")}</span>
      </footer>
    </div>
  );
}
