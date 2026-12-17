// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Balloon-payment visual callout on the final row of the schedule (#1213).
 */

import { render, screen } from "@testing-library/react";
import AmortizationScheduleTable from "../AmortizationScheduleTable";
import { STROOPS_PER_UNIT } from "@/lib/amortization";

const PRINCIPAL = 10_000n * STROOPS_PER_UNIT; // 10,000 USDC
const DURATION_MONTHS = 10;
// With 0% interest this is flat principal / months = 1,000 USDC/month.
const REGULAR_PAYMENT_USDC = "1,000.00";
const BALLOON_AMOUNT = 5_000n * STROOPS_PER_UNIT; // 5,000 USDC — 5x the regular payment

describe("AmortizationScheduleTable balloon callout", () => {
  it("flags only the final row when a balloon amount is larger than the regular payment", () => {
    render(
      <AmortizationScheduleTable
        principal={PRINCIPAL}
        interestRateBps={0}
        durationMonths={DURATION_MONTHS}
        interactive={false}
        balloonAmount={BALLOON_AMOUNT}
      />
    );

    const rows = screen.getAllByRole("row").slice(1); // drop the header row
    expect(rows).toHaveLength(DURATION_MONTHS);

    // Only the last row carries the callout.
    expect(rows.slice(0, -1).map((row) => row.getAttribute("data-balloon"))).toEqual(
      rows.slice(0, -1).map(() => null)
    );
    expect(rows.at(-1)).toHaveAttribute("data-balloon", "true");

    const callout = screen.getByTestId("balloon-callout");
    expect(callout).toHaveTextContent("Balloon payment");
    expect(callout).toHaveTextContent("5.0× your regular payment");

    // The final row shows the real balloon amount, not the computed
    // installment (which would otherwise absorb the rounding remainder).
    expect(rows.at(-1)).toHaveTextContent("5,000.00");

    // Earlier rows still show the ordinary level payment, untouched.
    expect(rows[0]).toHaveTextContent(REGULAR_PAYMENT_USDC);
  });

  it("leaves a loan with no balloon payment completely unaffected", () => {
    render(
      <AmortizationScheduleTable
        principal={PRINCIPAL}
        interestRateBps={0}
        durationMonths={DURATION_MONTHS}
        interactive={false}
      />
    );

    expect(screen.queryByTestId("balloon-callout")).not.toBeInTheDocument();
    const rows = screen.getAllByRole("row").slice(1);
    for (const row of rows) {
      expect(row).not.toHaveAttribute("data-balloon");
    }
  });

  it("does not flag a balloonAmount that is not actually larger than the regular payment", () => {
    // Equal to the regular payment: this is the ordinary rounding remainder
    // the schedule already attaches to the final row, not a real balloon.
    render(
      <AmortizationScheduleTable
        principal={PRINCIPAL}
        interestRateBps={0}
        durationMonths={DURATION_MONTHS}
        interactive={false}
        balloonAmount={10_000_000_000n /* 1,000 USDC, equal to the regular payment */}
      />
    );

    expect(screen.queryByTestId("balloon-callout")).not.toBeInTheDocument();
  });
});
