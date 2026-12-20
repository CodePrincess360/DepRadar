import { HashRouter, Route, Routes } from "react-router-dom";
import { Layout } from "./components/Layout";
import { Empty } from "./components/ui";
import { BountyDetail } from "./pages/BountyDetail";
import { BountyList } from "./pages/BountyList";
import { Check } from "./pages/Check";
import { Scan } from "./pages/Scan";

/** Hash routing so the build works on any static host with no rewrite rules. */
export default function App() {
  return (
    <HashRouter>
      <Routes>
        <Route element={<Layout />}>
          <Route index element={<BountyList />} />
          <Route path="bounty/:id" element={<BountyDetail />} />
          <Route path="check" element={<Check />} />
          <Route path="scan" element={<Scan />} />
          <Route path="*" element={<Empty>Page not found.</Empty>} />
        </Route>
      </Routes>
    </HashRouter>
  );
}
