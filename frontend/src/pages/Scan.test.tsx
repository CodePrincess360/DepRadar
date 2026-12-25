import { render, screen, fireEvent, waitFor } from "@testing-library/react";
import { describe, it, expect, vi } from "vitest";
import { Scan } from "./Scan";
import { I18nProvider } from "../lib/i18n";

vi.mock("../lib/typosquat", () => ({
  checkName: vi.fn().mockImplementation((name: string) => {
    // "expresss" is flagged, everything else is clean
    if (name === "expresss") {
      return Promise.resolve({ score: 0.8, nearest: "express", distance: 1, homoglyph: false });
    }
    return Promise.resolve({ score: 0, nearest: name, distance: 10, homoglyph: false });
  }),
}));

const FIXTURE_V2 = JSON.stringify({
  lockfileVersion: 2,
  packages: {
    "node_modules/react": { version: "18.2.0" },
    "node_modules/expresss": { version: "1.0.0" },
    "node_modules/lodash": { version: "4.17.21" },
  },
});

const FIXTURE_V1 = JSON.stringify({
  lockfileVersion: 1,
  dependencies: {
    react: { version: "18.2.0" },
    expresss: { version: "1.0.0" },
  },
});

function renderScan() {
  return render(
    <I18nProvider>
      <Scan />
    </I18nProvider>,
  );
}

function dropFile(input: HTMLElement, content: string, name = "package-lock.json") {
  const file = new File([content], name, { type: "application/json" });
  fireEvent.change(input, { target: { files: [file] } });
}

describe("Scan page", () => {
  it("renders the heading", () => {
    renderScan();
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Scan a lockfile");
  });

  it("shows the drop zone", () => {
    renderScan();
    expect(screen.getByRole("button")).toBeInTheDocument();
  });

  it("flags the suspicious package from a v2 lockfile", async () => {
    renderScan();
    const input = document.querySelector<HTMLInputElement>("input[type=file]")!;
    dropFile(input, FIXTURE_V2);

    await waitFor(() => expect(screen.getByText(/suspicious/i)).toBeInTheDocument());
    expect(screen.getByText("expresss")).toBeInTheDocument();
    // react and lodash are clean — they should not appear in the hits table
    expect(screen.queryByText("react")).not.toBeInTheDocument();
  });

  it("flags the suspicious package from a v1 lockfile", async () => {
    renderScan();
    const input = document.querySelector<HTMLInputElement>("input[type=file]")!;
    dropFile(input, FIXTURE_V1);

    await waitFor(() => expect(screen.getByText(/suspicious/i)).toBeInTheDocument());
    expect(screen.getByText("expresss")).toBeInTheDocument();
  });

  it("shows clean message when no packages are flagged", async () => {
    renderScan();
    const cleanLock = JSON.stringify({
      lockfileVersion: 2,
      packages: {
        "node_modules/react": { version: "18.2.0" },
        "node_modules/lodash": { version: "4.17.21" },
      },
    });
    const input = document.querySelector<HTMLInputElement>("input[type=file]")!;
    dropFile(input, cleanLock);

    await waitFor(() =>
      expect(screen.getByText(/all.*packages look clean/i)).toBeInTheDocument(),
    );
  });

  it("shows an error for an invalid file", async () => {
    renderScan();
    const input = document.querySelector<HTMLInputElement>("input[type=file]")!;
    dropFile(input, JSON.stringify({ name: "not-a-lockfile" }));

    await waitFor(() =>
      expect(screen.getByRole("alert")).toBeInTheDocument(),
    );
  });
});
