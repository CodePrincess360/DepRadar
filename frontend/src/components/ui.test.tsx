import { fireEvent, render, screen, within } from "@testing-library/react";
import { MemoryRouter } from "react-router-dom";
import { describe, expect, it, vi } from "vitest";
import { AddressLink, ErrorState, SkeletonCard, SkeletonDetail, StatusBadge } from "./ui";

describe("StatusBadge", () => {
  it("renders the status with a status-specific class", () => {
    render(<StatusBadge status="Rejected" />);
    const badge = screen.getByText("Rejected");
    expect(badge).toHaveClass("badge", "badge-rejected");
  });
});

describe("ErrorState", () => {
  it("shows the error and calls onRetry", () => {
    const onRetry = vi.fn();
    render(<ErrorState error={new Error("RPC timed out")} onRetry={onRetry} />);
    expect(screen.getByRole("alert")).toHaveTextContent("RPC timed out");
    screen.getByRole("button", { name: "Retry" }).click();
    expect(onRetry).toHaveBeenCalledOnce();
  });

  it("explains common RPC failures in plain language", () => {
    const { container } = render(<ErrorState error={new TypeError("Failed to fetch")} />);
    const alert = within(container).getByRole("alert");
    expect(alert).toHaveTextContent("Can't reach the Stellar network.");
    expect(alert).not.toHaveTextContent("Failed to fetch");
  });
});

describe("SkeletonCard", () => {
  it("renders skeleton placeholders hidden from assistive tech", () => {
    const { container } = render(<SkeletonCard />);
    const skeletons = container.querySelectorAll(".skeleton");
    expect(skeletons.length).toBeGreaterThan(0);
    const wrapper = container.firstElementChild as HTMLElement;
    expect(wrapper).toHaveAttribute("aria-hidden", "true");
  });
});

describe("SkeletonDetail", () => {
  it("renders skeleton placeholders hidden from assistive tech", () => {
    const { container } = render(<SkeletonDetail />);
    const skeletons = container.querySelectorAll(".skeleton");
    expect(skeletons.length).toBeGreaterThan(0);
    const wrapper = container.firstElementChild as HTMLElement;
    expect(wrapper).toHaveAttribute("aria-hidden", "true");
  });
});

describe("AddressLink", () => {
  const ADDRESS = "GCFFP6RU6C3JOZBIUNZN2ELJAITUZ3HWEOUUCFXIAHE6M2GHVHZB4D6A";

  it("renders no copy button by default", () => {
    render(<MemoryRouter><AddressLink address={ADDRESS} /></MemoryRouter>);
    expect(screen.queryByRole("button", { name: "Copy address" })).toBeNull();
  });

  it("copies the full address with the copy option", async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
    render(<MemoryRouter><AddressLink address={ADDRESS} copy /></MemoryRouter>);
    fireEvent.click(screen.getByRole("button", { name: "Copy address" }));
    expect(writeText).toHaveBeenCalledWith(ADDRESS);
    expect(await screen.findByText("Copied")).toBeInTheDocument();
  });
});
