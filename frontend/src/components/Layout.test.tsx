import { render, screen, fireEvent } from "@testing-library/react";
import { MemoryRouter } from "react-router-dom";
import { describe, it, expect, beforeEach, vi } from "vitest";
import { Layout } from "./Layout";
import { I18nProvider } from "../lib/i18n";

// Minimal stub so <Outlet /> renders without crashing
vi.mock("react-router-dom", async (importOriginal) => {
  const actual = await importOriginal<typeof import("react-router-dom")>();
  return { ...actual, Outlet: () => <div data-testid="outlet" /> };
});

function renderLayout(initialStorage: Record<string, string> = {}) {
  for (const [k, v] of Object.entries(initialStorage)) {
    localStorage.setItem(k, v);
  }
  return render(
    <MemoryRouter>
      <I18nProvider>
        <Layout />
      </I18nProvider>
    </MemoryRouter>,
  );
}

beforeEach(() => {
  localStorage.clear();
});

describe("Layout language switcher", () => {
  it("renders the locale selector", () => {
    renderLayout();
    expect(screen.getByRole("combobox")).toBeInTheDocument();
  });

  it("defaults to English when localStorage is empty", () => {
    renderLayout();
    const select = screen.getByRole<HTMLSelectElement>("combobox");
    expect(select.value).toBe("en");
  });

  it("persists locale choice to localStorage", () => {
    renderLayout();
    const select = screen.getByRole<HTMLSelectElement>("combobox");
    fireEvent.change(select, { target: { value: "fr" } });
    expect(localStorage.getItem("locale")).toBe("fr");
  });

  it("updates the select value after switching", () => {
    renderLayout();
    const select = screen.getByRole<HTMLSelectElement>("combobox");
    fireEvent.change(select, { target: { value: "es" } });
    expect(select.value).toBe("es");
  });

  it("restores locale from localStorage on mount", () => {
    renderLayout({ locale: "de" });
    const select = screen.getByRole<HTMLSelectElement>("combobox");
    expect(select.value).toBe("de");
  });
});
