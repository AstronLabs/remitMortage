"use client";
// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { useMemo } from "react";
import AccessibleChart from "@/components/charts/AccessibleChart";
import {
  breakdownTableData,
  buildPaymentBreakdown,
  describeBreakdown,
  type PaymentComponent,
  type PaymentSplitRecord,
} from "@/lib/paymentBreakdown";

const SEGMENT_CLASS: Record<PaymentComponent, string> = {
  fees: "bg-amber-400",
  interest: "bg-violet-400",
  principal: "bg-cyan-400",
};

interface PaymentBreakdownBarProps {
  payment: PaymentSplitRecord;
  currency?: string;
}

/**
 * Stacked bar showing how one payment split across fees, interest and
 * principal, with the same values available as a table through the shared
 * AccessibleChart toggle.
 */
export default function PaymentBreakdownBar({ payment, currency = "USDC" }: PaymentBreakdownBarProps) {
  const breakdown = useMemo(() => buildPaymentBreakdown(payment), [payment]);
  const tableData = useMemo(() => breakdownTableData(payment, currency), [payment, currency]);
  const description = describeBreakdown(payment, currency);

  return (
    <div data-testid="payment-breakdown" data-payment-id={payment.id}>
      <AccessibleChart chartTitle={`Payment ${payment.id} breakdown`} summary={description} data={tableData}>
        <div
          role="img"
          aria-label={description}
          className="flex h-3 w-full overflow-hidden rounded-full bg-slate-800"
        >
          {breakdown.segments.map((segment) =>
            segment.minorUnits > 0n ? (
              <span
                key={segment.component}
                data-testid={`payment-breakdown-${segment.component}`}
                data-amount={segment.amount}
                className={SEGMENT_CLASS[segment.component]}
                style={{ width: `${segment.percent}%` }}
              />
            ) : null
          )}
        </div>
        <ul className="mt-2 flex flex-wrap gap-3 text-xs text-slate-400" aria-hidden="true">
          {breakdown.segments.map((segment) => (
            <li key={segment.component} className="flex items-center gap-1.5">
              <span className={`inline-block h-2 w-2 rounded-full ${SEGMENT_CLASS[segment.component]}`} />
              {segment.label}: {segment.amount} {currency}
            </li>
          ))}
        </ul>
      </AccessibleChart>
      {!breakdown.matchesRecordedTotal && (
        <p role="alert" className="mt-2 text-xs text-amber-400">
          The parts of this payment do not add up to its recorded total. Contact support if this looks wrong.
        </p>
      )}
    </div>
  );
}
