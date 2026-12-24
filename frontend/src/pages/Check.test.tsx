import { render, screen, fireEvent } from "@testing-library/react";
import { describe, it, expect, vi, beforeEach } from "vitest";
import { Check } from "./Check";
import { I18nProvider } from "../lib/i18n";

vi.mock("../lib/typosquat", () => ({
  checkName: vi.fn().mockImplementation((name: string) => {
    if (name === "expresss") {
      return Promise.resolve({ score: 0.8, nearest: "express", distance: 1, homoglyph: false });
    }
    return Promise.resolve({ score: 0, nearest: "react", distance: 10, homoglyph: false });
  }),
}));

function renderCheck() {
  return render(
    <I18nProvider>
      <Check />
    </I18nProvider>,
  );
}

beforeEach(() => {
  vi.useFakeTimers();
});

describe("Check page", () => {
  it("renders the heading", () => {
    renderCheck();
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Check a package name");
  });

  it("renders the input", () => {
    renderCheck();
    expect(screen.getByRole("textbox")).toBeInTheDocument();
  });

  it("shows idle state before typing", () => {
    renderCheck();
    expect(screen.getByText("Enter a package name above.")).toBeInTheDocument();
  });

  it("shows suspicious result for a typosquat after debounce", async () => {
    renderCheck();
    const input = screen.getByRole("textbox");
    fireEvent.change(input, { target: { value: "expresss" } });

    // Advance past the 300 ms debounce
    await vi.runAllTimersAsync();

    expect(await screen.findByText("Looks suspicious")).toBeInTheDocument();
    expect(screen.getByText("express")).toBeInTheDocument();
  });

  it("shows clean result for a safe name after debounce", async () => {
    renderCheck();
    const input = screen.getByRole("textbox");
    fireEvent.change(input, { target: { value: "completely-unrelated" } });

    await vi.runAllTimersAsync();

    expect(await screen.findByText("No typosquat signals detected.")).toBeInTheDocument();
  });
});
