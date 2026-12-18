"use client";
// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { TriangleAlert } from "lucide-react";
import { formatStroops } from "@/lib/amortization";

/**
 * How long before a balloon payment's due date this reminder starts showing.
 * A balloon payment is typically many times a regular installment, so a
 * borrower needs far more lead time to arrange funds than the routine
 * upcoming-payment reminder (which only concerns itself with a few days'
 * notice) ever gives.
 */
export const BALLOON_ADVANCE_REMINDER_DAYS = 60;

export interface BalloonPaymentReminderProps {
  /** The lump-sum amount due on the final installment, in stroops. */
  balloonAmount: bigint;
  /** The loan's ordinary level installment, in stroops, for the size comparison. */
  regularPayment: bigint;
  /** Days remaining until the balloon payment is due. */
  dueInDays: number;
  /** Token ticker shown alongside figures. */
  symbol?: string;
  /** Lead time, in days, before which this reminder stays hidden. */
  advanceWindowDays?: number;
}

/**
 * Advance notice for an upcoming balloon payment (#1213) — deliberately
 * separate from, and shown well before, the routine "payment due soon"
 * reminder. A balloon payment is many times the borrower's regular
 * installment, so it gets its own distinct callout, its own longer lead
 * time, and copy that names the size difference instead of just a due date.
 *
 * Renders nothing once `dueInDays` is outside the advance window (either
 * still far off, or the payment is already overdue — the routine reminder
 * owns that case) or once the payment is due.
 */
export default function BalloonPaymentReminder({
  balloonAmount,
  regularPayment,
  dueInDays,
  symbol = "USDC",
  advanceWindowDays = BALLOON_ADVANCE_REMINDER_DAYS,
}: BalloonPaymentReminderProps) {
  if (balloonAmount <= regularPayment) return null;
  if (dueInDays > advanceWindowDays || dueInDays < 0) return null;

  const multiple = Number(balloonAmount) / Number(regularPayment);

  return (
    <div
      role="alert"
      data-testid="balloon-advance-reminder"
      className="flex items-start gap-3 rounded-lg border border-indigo-500/40 bg-indigo-500/10 p-4 text-indigo-100"
    >
      <TriangleAlert className="mt-0.5 h-5 w-5 shrink-0 text-indigo-400" aria-hidden="true" />
      <div className="space-y-1 text-sm">
        <p className="font-semibold">
          Balloon payment due in {dueInDays} {dueInDays === 1 ? "day" : "days"}
        </p>
        <p className="text-indigo-200/90">
          Your final payment of {formatStroops(balloonAmount)} {symbol} is{" "}
          {multiple.toFixed(1)}× your regular installment. Start arranging funds
          now — this is separate from your routine payment reminder.
        </p>
      </div>
    </div>
  );
}
