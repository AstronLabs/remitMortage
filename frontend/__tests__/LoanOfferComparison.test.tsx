import React from "react";
import { render, screen, fireEvent, within } from "@testing-library/react";

jest.mock("next/navigation", () => ({
  useRouter: () => ({ push: jest.fn(), replace: jest.fn() }),
}));

import LoanOfferComparison from "@/components/LoanOfferComparison";
import { getLoanComparisonStore } from "@/hooks/useLoanComparison";
import { createScenario } from "@/lib/loanComparison";

describe("LoanOfferComparison (#1204)", () => {
  beforeEach(() => {
    localStorage.clear();
    getLoanComparisonStore().getState().reset();
  });

  it("lays out multiple scenarios side by side with key terms (rate, term, payment, total interest)", () => {
    const scenarios = [
      createScenario({
        id: "s1",
        label: "Standard 12m",
        propertyValue: 100_000,
        downPaymentPct: 30,
        interestRateBps: 800,
        termMonths: 12,
      }),
      createScenario({
        id: "s2",
        label: "Extended 24m",
        propertyValue: 100_000,
        downPaymentPct: 30,
        interestRateBps: 1_000,
        termMonths: 24,
      }),
      createScenario({
        id: "s3",
        label: "Low-rate 18m",
        propertyValue: 100_000,
        downPaymentPct: 30,
        interestRateBps: 600,
        termMonths: 18,
      }),
    ];

    render(<LoanOfferComparison initialScenarios={scenarios} continueHref={null} />);

    expect(screen.getByDisplayValue("Standard 12m")).toBeInTheDocument();
    expect(screen.getByDisplayValue("Extended 24m")).toBeInTheDocument();
    expect(screen.getByDisplayValue("Low-rate 18m")).toBeInTheDocument();

    expect(screen.getByText("Interest rate")).toBeInTheDocument();
    expect(screen.getByText("Term")).toBeInTheDocument();
    expect(screen.getByText("Monthly payment")).toBeInTheDocument();
    expect(screen.getByText("Total interest")).toBeInTheDocument();
  });

  it("recomputes an adjusted scenario without changing the values shown for other scenarios", () => {
    const scenarios = [
      createScenario({
        id: "s1",
        label: "Offer A",
        propertyValue: 50_000,
        downPaymentPct: 30,
        interestRateBps: 800,
        termMonths: 12,
      }),
      createScenario({
        id: "s2",
        label: "Offer B",
        propertyValue: 50_000,
        downPaymentPct: 30,
        interestRateBps: 1_000,
        termMonths: 24,
      }),
    ];

    render(<LoanOfferComparison initialScenarios={scenarios} continueHref={null} />);

    const monthlyRow = screen.getByRole("row", { name: /Monthly payment/i });
    const interestRow = screen.getByRole("row", { name: /Total interest/i });

    const beforeOfferBMonthly = within(monthlyRow).getAllByRole("cell")[1].textContent;
    const beforeOfferBInterest = within(interestRow).getAllByRole("cell")[1].textContent;
    const beforeOfferAMonthly = within(monthlyRow).getAllByRole("cell")[0].textContent;

    // Adjust Offer A's interest rate from 800 bps to 1200 bps
    const rateInputA = screen.getByLabelText("Interest rate for Offer A");
    fireEvent.change(rateInputA, { target: { value: "1200" } });

    const afterOfferAMonthly = within(monthlyRow).getAllByRole("cell")[0].textContent;
    const afterOfferBMonthly = within(monthlyRow).getAllByRole("cell")[1].textContent;
    const afterOfferBInterest = within(interestRow).getAllByRole("cell")[1].textContent;

    // Offer A recomputed
    expect(afterOfferAMonthly).not.toBe(beforeOfferAMonthly);
    // Offer B's own raw monthly payment and total interest values stayed unchanged
    expect(afterOfferBMonthly?.split(/[+−—]/)[0]).toBe(beforeOfferBMonthly?.split(/[+−—]/)[0]);
    expect(afterOfferBInterest?.split(/[+−—]/)[0]).toBe(beforeOfferBInterest?.split(/[+−—]/)[0]);
  });

  it("visually highlights differences between scenarios against the baseline", () => {
    const scenarios = [
      createScenario({
        id: "base",
        label: "Baseline Offer",
        propertyValue: 50_000,
        downPaymentPct: 30,
        interestRateBps: 800,
        termMonths: 12,
      }),
      createScenario({
        id: "alt",
        label: "Higher Rate Offer",
        propertyValue: 50_000,
        downPaymentPct: 30,
        interestRateBps: 1_000,
        termMonths: 24,
      }),
    ];

    render(<LoanOfferComparison initialScenarios={scenarios} continueHref={null} />);

    expect(screen.getByTestId("rate-delta-alt")).toHaveTextContent("+2.00% vs baseline");
    expect(screen.getByTestId("term-delta-alt")).toHaveTextContent("+12 mo vs baseline");

    const rateRow = screen.getByRole("row", { name: /Interest rate/i });
    const rateCells = within(rateRow).getAllByRole("cell");
    expect(rateCells[0]).not.toHaveAttribute("data-diff");
    expect(rateCells[1]).toHaveAttribute("data-diff", "changed");

    const interestRow = screen.getByRole("row", { name: /Total interest/i });
    const interestCells = within(interestRow).getAllByRole("cell");
    expect(interestCells[0]).not.toHaveAttribute("data-diff");
    expect(interestCells[1]).toHaveAttribute("data-diff", "worse");
  });
});
