// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * How one payment split across principal, interest and fees.
 *
 * Amounts are taken from the payment record exactly as the backend recorded
 * them: nothing here re-derives a split. The decimal strings are parsed into
 * integer minor units only to size the bar and to check that the parts add up
 * to the recorded total; every value shown to the user is the record's own.
 */

import type { ChartExportData } from "./chart-export";

export interface PaymentSplitRecord {
  id: string;
  paidAt?: string;
  /** Decimal amount strings, e.g. "125.50". */
  principal: string;
  interest: string;
  fees: string;
  /** The recorded payment total, when the record carries one. */
  total?: string;
}

/**
 * The order a payment is applied in, fees first, then interest, then
 * principal. Segments are drawn and listed in this order.
 */
export const PAYMENT_APPLICATION_ORDER = ["fees", "interest", "principal"] as const;
export type PaymentComponent = (typeof PAYMENT_APPLICATION_ORDER)[number];

export const COMPONENT_LABELS: Record<PaymentComponent, string> = {
  fees: "Fees",
  interest: "Interest",
  principal: "Principal",
};

const SCALE_DIGITS = 7; // Stellar asset precision.
const DECIMAL = /^\d+(\.\d{1,7})?$/;

/** Parses a non-negative decimal string into integer units of 10^-7. */
export function toMinorUnits(value: string): bigint {
  const text = value.trim();
  if (!DECIMAL.test(text)) throw new Error(`Invalid amount: ${value}`);
  const [whole, fraction = ""] = text.split(".");
  return BigInt(whole) * 10n ** BigInt(SCALE_DIGITS) + BigInt(fraction.padEnd(SCALE_DIGITS, "0"));
}

export interface BreakdownSegment {
  component: PaymentComponent;
  label: string;
  /** The record's own amount string. */
  amount: string;
  minorUnits: bigint;
  /** Share of the payment, 0–100, for sizing the bar only. */
  percent: number;
}

export interface PaymentBreakdown {
  segments: BreakdownSegment[];
  totalMinorUnits: bigint;
  /** False when the record's total does not equal principal + interest + fees. */
  matchesRecordedTotal: boolean;
}

export function buildPaymentBreakdown(record: PaymentSplitRecord): PaymentBreakdown {
  const units = PAYMENT_APPLICATION_ORDER.map((component) => toMinorUnits(record[component]));
  const totalMinorUnits = units.reduce((sum, u) => sum + u, 0n);
  const segments = PAYMENT_APPLICATION_ORDER.map((component, index) => ({
    component,
    label: COMPONENT_LABELS[component],
    amount: record[component],
    minorUnits: units[index],
    percent: totalMinorUnits === 0n ? 0 : Number((units[index] * 10_000n) / totalMinorUnits) / 100,
  }));
  const matchesRecordedTotal =
    record.total === undefined || toMinorUnits(record.total) === totalMinorUnits;
  return { segments, totalMinorUnits, matchesRecordedTotal };
}

/** Table rows for the accessible text alternative and CSV export. */
export function breakdownTableData(record: PaymentSplitRecord, currency = "USDC"): ChartExportData {
  return {
    columns: ["Component", `Amount (${currency})`],
    rows: [
      ...PAYMENT_APPLICATION_ORDER.map((component) => [COMPONENT_LABELS[component], record[component]]),
      ...(record.total !== undefined ? [["Total", record.total]] : []),
    ],
  };
}

/** One-sentence description of the split, used as the bar's accessible name. */
export function describeBreakdown(record: PaymentSplitRecord, currency = "USDC"): string {
  const parts = PAYMENT_APPLICATION_ORDER.map(
    (component) => `${COMPONENT_LABELS[component].toLowerCase()} ${record[component]} ${currency}`
  );
  return `Payment applied to ${parts.join(", ")}.`;
}
