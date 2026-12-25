import { lazy, Suspense } from "react";
import { HashRouter, Route, Routes } from "react-router-dom";
import { ErrorBoundary } from "./components/ErrorBoundary";
import { Layout } from "./components/Layout";
import { Loading } from "./components/ui";
import { WalletProvider } from "./wallet/WalletContext";

// Pages are lazy so the shell renders immediately and the Stellar SDK (pulled
// in by the contract layer) loads only with the routes that need it.
const Address = lazy(() => import("./pages/Address").then((m) => ({ default: m.Address })));
const About = lazy(() => import("./pages/About").then((m) => ({ default: m.About })));
const BountyDetail = lazy(() => import("./pages/BountyDetail").then((m) => ({ default: m.BountyDetail })));
const BountyList = lazy(() => import("./pages/BountyList").then((m) => ({ default: m.BountyList })));
const Check = lazy(() => import("./pages/Check").then((m) => ({ default: m.Check })));
const Leaderboard = lazy(() => import("./pages/Leaderboard").then((m) => ({ default: m.Leaderboard })));
const Scan = lazy(() => import("./pages/Scan").then((m) => ({ default: m.Scan })));
const NewBounty = lazy(() => import("./pages/NewBounty").then((m) => ({ default: m.NewBounty })));
const NotFound = lazy(() => import("./pages/NotFound").then((m) => ({ default: m.NotFound })));
const Report = lazy(() => import("./pages/Report").then((m) => ({ default: m.Report })));
const RepoScanReport = lazy(() =>
  import("./pages/RepoScanReport").then((m) => ({ default: m.RepoScanReport })),
);

/** Hash routing so the build works on any static host with no rewrite rules. */
export default function App() {
  return (
    <ErrorBoundary>
      <WalletProvider>
        <HashRouter>
          <Suspense fallback={<Loading />}>
            <Routes>
              <Route element={<Layout />}>
                <Route index element={<BountyList />} />
                <Route path="new" element={<NewBounty />} />
                <Route path="bounty/:id" element={<BountyDetail />} />
                <Route path="check" element={<Check />} />
                <Route path="scan" element={<Scan />} />
                <Route path="leaderboard" element={<Leaderboard />} />
                <Route path="report" element={<Report />} />
                <Route path="repo-scan" element={<RepoScanReport />} />
                <Route path="address/:id" element={<Address />} />
                <Route path="about" element={<About />} />
                <Route path="*" element={<NotFound />} />
              </Route>
            </Routes>
          </Suspense>
        </HashRouter>
      </WalletProvider>
    </ErrorBoundary>
  );
}
