// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Advance reminder for an upcoming balloon payment (#1213) — distinct from,
 * and shown well before, the routine upcoming-payment reminder.
 */

import { render, screen } from "@testing-library/react";
import BalloonPaymentReminder, {
  BALLOON_ADVANCE_REMINDER_DAYS,
} from "../BalloonPaymentReminder";
import { STROOPS_PER_UNIT } from "@/lib/amortization";

const REGULAR_PAYMENT = 1_000n * STROOPS_PER_UNIT;
const BALLOON_AMOUNT = 5_000n * STROOPS_PER_UNIT;

describe("BalloonPaymentReminder", () => {
  it("fires well before the routine payment-due reminder would", () => {
    render(
      <BalloonPaymentReminder
        balloonAmount={BALLOON_AMOUNT}
        regularPayment={REGULAR_PAYMENT}
        dueInDays={BALLOON_ADVANCE_REMINDER_DAYS - 1}
      />
    );

    const reminder = screen.getByTestId("balloon-advance-reminder");
    expect(reminder).toHaveTextContent(`due in ${BALLOON_ADVANCE_REMINDER_DAYS - 1} days`);
    expect(reminder).toHaveTextContent("5,000.00 USDC");
    expect(reminder).toHaveTextContent("5.0× your regular installment");
  });

  it("stays hidden while the balloon payment is still outside the advance window", () => {
    render(
      <BalloonPaymentReminder
        balloonAmount={BALLOON_AMOUNT}
        regularPayment={REGULAR_PAYMENT}
        dueInDays={BALLOON_ADVANCE_REMINDER_DAYS + 1}
      />
    );

    expect(screen.queryByTestId("balloon-advance-reminder")).not.toBeInTheDocument();
  });

  it("stays hidden once the payment is overdue — the routine reminder owns that", () => {
    render(
      <BalloonPaymentReminder
        balloonAmount={BALLOON_AMOUNT}
        regularPayment={REGULAR_PAYMENT}
        dueInDays={-1}
      />
    );

    expect(screen.queryByTestId("balloon-advance-reminder")).not.toBeInTheDocument();
  });

  it("stays hidden for a loan with no real balloon payment", () => {
    render(
      <BalloonPaymentReminder
        balloonAmount={REGULAR_PAYMENT}
        regularPayment={REGULAR_PAYMENT}
        dueInDays={10}
      />
    );

    expect(screen.queryByTestId("balloon-advance-reminder")).not.toBeInTheDocument();
  });
});
