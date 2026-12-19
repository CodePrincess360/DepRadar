import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { MemoryRouter } from "react-router-dom";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { BountyList } from "./BountyList";
import type { Bounty } from "../lib/types";
import { NATIVE_XLM_SAC } from "../config";
import { listBountiesPage } from "../lib/contract";

vi.mock("../components/Radar", () => ({ Radar: () => null }));

const bounty = (id: number, issueRef: string): Bounty => ({
  id,
  creator: "GCREATOR",
  issueRef,
  amount: 50_000_000n,
  token: NATIVE_XLM_SAC,
  status: "Open",
  createdAt: 1_700_000_000,
  deadline: 1_900_000_000,
  claimCount: 0,
  pendingClaims: 0,
});

const fixtures = [bounty(1, "npm:lodash typosquat"), bounty(2, "npm:express typosquat")];

vi.mock("../lib/contract", () => ({
  listBountiesPage: vi.fn(async () => ({ bounties: fixtures, nextBeforeId: null })),
}));

const mockedListBountiesPage = vi.mocked(listBountiesPage);

function renderList() {
  return render(
    <MemoryRouter>
      <BountyList />
    </MemoryRouter>,
  );
}

beforeEach(() => {
  mockedListBountiesPage.mockReset();
  mockedListBountiesPage.mockResolvedValue({ bounties: fixtures, nextBeforeId: null });
});

describe("BountyList states", () => {
  it("renders loading skeletons while the request is pending", () => {
    mockedListBountiesPage.mockImplementation(() => new Promise(() => {}));

    const { container } = renderList();

    expect(container.querySelectorAll(".animate-pulse").length).toBeGreaterThan(0);
  });

  it("renders the empty state CTA when there are no bounties", async () => {
    mockedListBountiesPage.mockResolvedValue({ bounties: [], nextBeforeId: null });

    renderList();

    expect(await screen.findByText(/no bounties/i)).toBeInTheDocument();
    expect(screen.getByRole("link", { name: /create/i })).toBeInTheDocument();
  });

  it("renders ErrorState with a retry button when the request fails", async () => {
    mockedListBountiesPage.mockRejectedValue(new Error("boom"));

    renderList();

    expect(await screen.findByText(/boom/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /retry/i })).toBeInTheDocument();
  });

  it("renders BountyCards when bounties are returned", async () => {
    renderList();

    expect(await screen.findAllByText(/lodash/)).not.toHaveLength(0);
    expect(screen.getAllByText(/express/).length).toBeGreaterThan(0);
  });
});

describe("BountyList search", () => {
  it("keeps only bounties whose issueRef matches the query", async () => {
    renderList();
    await screen.findAllByText(/express/);

    fireEvent.change(screen.getByRole("searchbox"), { target: { value: "LODASH" } });

    await waitFor(() => expect(screen.queryByText(/express/)).toBeNull());
    expect(screen.getAllByText(/lodash/).length).toBeGreaterThan(0);
  });

  it("shows 'No matches' when nothing matches", async () => {
    renderList();
    await screen.findAllByText(/express/);

    fireEvent.change(screen.getByRole("searchbox"), { target: { value: "zzz-no-such-package" } });

    expect(await screen.findByText("No matches")).toBeInTheDocument();
  });

  it("clears the query and restores the full list", async () => {
    renderList();
    await screen.findAllByText(/express/);

    fireEvent.change(screen.getByRole("searchbox"), { target: { value: "zzz-no-such-package" } });
    await screen.findByText("No matches");

    fireEvent.click(screen.getAllByRole("button", { name: "Clear search" })[0]);

    expect(screen.getByRole("searchbox")).toHaveValue("");
    await waitFor(() => expect(screen.getAllByText(/express/).length).toBeGreaterThan(0));
    expect(screen.queryByText("No matches")).toBeNull();
  });
});

describe("BountyList loading state", () => {
  it("renders skeletons instead of a spinner while loading", async () => {
    const contract = await import("../lib/contract");
    vi.mocked(contract.listBountiesPage).mockImplementationOnce(
      () => new Promise(() => {}),
    );

    const { container } = renderList();

    expect(container.querySelectorAll(".skeleton").length).toBeGreaterThan(0);
    expect(screen.queryByRole("status")).toBeNull();
  });
});
