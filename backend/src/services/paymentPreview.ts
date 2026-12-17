// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Borrower next scheduled payment breakdown preview & execution alignment
 * (issue #1197).
 *
 * Computes the upcoming scheduled payment split across fees, interest, and
 * principal ahead of time, reflecting any approved grace period, skip, or fee
 * adjustment for that upcoming cycle. Preview and actual scheduled execution
 * share `computeScheduledPaymentBreakdown` and always recompute live from the
 * loan's current terms and approved adjustments so previews never go stale
 * silently and match the recorded statement breakdown 1-for-1 when run.
 */

import crypto from "crypto";
import { AppError } from "../errors/catalog.js";

export const DEFAULT_SCHEDULED_LATE_FEE = 50;
export const DEFAULT_LOAN_TERM_MONTHS = 12;

export interface ScheduledLoanTermsInput {
  loanId: string;
  /** Remaining or original principal balance (> 0). */
  principal: number;
  /** Annual interest rate in basis points (e.g. 800 = 8.00% APR). */
  interestRateBps: number;
  /** Remaining amortization periods in months (defaults to 12). */
  remainingTermMonths?: number;
  /** Scheduled due date of the upcoming payment. */
  dueDate: Date | string;
  /** Active grace period end timestamp on the loan record, if any. */
  gracePeriodEndsAt?: Date | string | null;
  /** Accrued unpaid late-fee balance currently on the loan record. */
  lateFeeBalance?: number;
  /** Fixed recurring servicing/autopay fee per installment (defaults to 0). */
  servicingFee?: number;
  /** Late fee assessed when overdue past any applicable grace period. */
  overdueLateFeeAmount?: number;
  /** Optimistic concurrency / terms version counter on LoanApplication. */
  version?: number;
}

export interface UpcomingPaymentAdjustment {
  /** When true, the upcoming scheduled installment is skipped/deferred. */
  skipApproved?: boolean;
  /** Approved grace-period extension in days from the scheduled due date. */
  gracePeriodDays?: number;
  /** Explicit approved grace-period cutoff timestamp. */
  gracePeriodEndsAt?: string;
  /**
   * Signed fee delta applied to this upcoming payment (negative for a fee
   * waiver/credit, positive for an approved fee addition).
   */
  feeAdjustment?: number;
  reason?: string;
  approvedBy?: string;
  approvedAt?: string;
}

export interface PaymentBreakdown {
  loanId: string;
  status: "SCHEDULED" | "IN_GRACE_PERIOD" | "OVERDUE" | "SKIPPED";
  scheduledDueDate: string;
  effectiveDueDate: string;
  gracePeriodEndsAt: string | null;
  inGracePeriod: boolean;
  skipApproved: boolean;
  principalAmount: number;
  interestAmount: number;
  feesAmount: number;
  feeDetails: {
    existingLateFeeBalance: number;
    servicingFee: number;
    assessedLateFee: number;
    feeAdjustment: number;
  };
  totalAmount: number;
  remainingPrincipalAfterPayment: number;
  /** Deterministic fingerprint of all underlying terms + adjustments used. */
  termsSignature: string;
  computedAt: string;
}

export interface RecordedScheduledPayment {
  paymentId: string;
  loanId: string;
  executedAt: string;
  breakdown: PaymentBreakdown;
}

const upcomingAdjustments = new Map<string, UpcomingPaymentAdjustment>();
const recordedPayments = new Map<string, RecordedScheduledPayment[]>();

function roundCents(amount: number): number {
  return Math.round((amount + Number.EPSILON) * 100) / 100;
}

function parseValidDate(value: Date | string, field: string): Date {
  const parsed = value instanceof Date ? new Date(value.getTime()) : new Date(value);
  if (Number.isNaN(parsed.getTime())) {
    throw new AppError("VALIDATION_ERROR", `\`${field}\` must be a valid date`);
  }
  return parsed;
}

function addDaysUtc(base: Date, days: number): Date {
  const out = new Date(base.getTime());
  out.setUTCDate(out.getUTCDate() + days);
  return out;
}

function addOneMonthUtc(base: Date): Date {
  const out = new Date(base.getTime());
  out.setUTCMonth(out.getUTCMonth() + 1);
  return out;
}

function resolveGracePeriodEnd(
  dueDate: Date,
  loanGraceEnd: Date | string | null | undefined,
  adjustment: UpcomingPaymentAdjustment | undefined
): Date | null {
  const candidates: Date[] = [];
  if (loanGraceEnd) {
    candidates.push(parseValidDate(loanGraceEnd, "gracePeriodEndsAt"));
  }
  if (adjustment?.gracePeriodEndsAt) {
    candidates.push(parseValidDate(adjustment.gracePeriodEndsAt, "adjustment.gracePeriodEndsAt"));
  }
  if (adjustment?.gracePeriodDays !== undefined && adjustment.gracePeriodDays > 0) {
    candidates.push(addDaysUtc(dueDate, adjustment.gracePeriodDays));
  }
  if (candidates.length === 0) return null;
  return candidates.reduce((latest, cur) =>
    cur.getTime() > latest.getTime() ? cur : latest
  );
}

function buildTermsSignature(
  terms: ScheduledLoanTermsInput,
  dueDateIso: string,
  graceIso: string | null,
  adjustment: UpcomingPaymentAdjustment | undefined
): string {
  const canonical = JSON.stringify({
    loanId: terms.loanId,
    principal: roundCents(terms.principal),
    interestRateBps: terms.interestRateBps,
    remainingTermMonths: terms.remainingTermMonths ?? DEFAULT_LOAN_TERM_MONTHS,
    dueDate: dueDateIso,
    gracePeriodEndsAt: graceIso,
    lateFeeBalance: roundCents(terms.lateFeeBalance ?? 0),
    servicingFee: roundCents(terms.servicingFee ?? 0),
    overdueLateFeeAmount: roundCents(terms.overdueLateFeeAmount ?? DEFAULT_SCHEDULED_LATE_FEE),
    version: terms.version ?? 1,
    skipApproved: Boolean(adjustment?.skipApproved),
    feeAdjustment: roundCents(adjustment?.feeAdjustment ?? 0),
  });
  return crypto.createHash("sha256").update(canonical).digest("hex").slice(0, 16);
}

export function approveUpcomingPaymentAdjustment(
  loanId: string,
  input: UpcomingPaymentAdjustment,
  now: Date = new Date()
): UpcomingPaymentAdjustment {
  if (!loanId || loanId.trim() === "") {
    throw new AppError("VALIDATION_ERROR", "`loanId` is required");
  }
  if (
    input.gracePeriodDays !== undefined &&
    (!Number.isInteger(input.gracePeriodDays) || input.gracePeriodDays < 0 || input.gracePeriodDays > 90)
  ) {
    throw new AppError(
      "VALIDATION_ERROR",
      "`gracePeriodDays` must be an integer between 0 and 90"
    );
  }
  if (input.gracePeriodEndsAt !== undefined) {
    parseValidDate(input.gracePeriodEndsAt, "gracePeriodEndsAt");
  }
  if (
    input.feeAdjustment !== undefined &&
    (typeof input.feeAdjustment !== "number" || !Number.isFinite(input.feeAdjustment))
  ) {
    throw new AppError("VALIDATION_ERROR", "`feeAdjustment` must be a finite number");
  }

  const existing = upcomingAdjustments.get(loanId) ?? {};
  const merged: UpcomingPaymentAdjustment = {
    ...existing,
    ...input,
    ...(input.gracePeriodEndsAt !== undefined
      ? { gracePeriodEndsAt: parseValidDate(input.gracePeriodEndsAt, "gracePeriodEndsAt").toISOString() }
      : {}),
    approvedAt: input.approvedAt ?? now.toISOString(),
  };
  upcomingAdjustments.set(loanId, merged);
  return { ...merged };
}

export function getUpcomingPaymentAdjustment(
  loanId: string
): UpcomingPaymentAdjustment | null {
  const found = upcomingAdjustments.get(loanId);
  return found ? { ...found } : null;
}

export function clearUpcomingPaymentAdjustment(loanId: string): void {
  upcomingAdjustments.delete(loanId);
}

export function resetPaymentPreviewState(): void {
  upcomingAdjustments.clear();
  recordedPayments.clear();
}

/**
 * Core deterministic breakdown computation shared by both preview and actual
 * payment execution. Always evaluates from the live `terms` and current
 * approved adjustment so changing principal, rate, fees, due date, or grace
 * window immediately produces a fresh breakdown.
 */
export function computeScheduledPaymentBreakdown(
  terms: ScheduledLoanTermsInput,
  options?: {
    asOf?: Date | string;
    adjustment?: UpcomingPaymentAdjustment | null;
  }
): PaymentBreakdown {
  if (!terms.loanId || terms.loanId.trim() === "") {
    throw new AppError("VALIDATION_ERROR", "`loanId` is required");
  }
  if (typeof terms.principal !== "number" || !Number.isFinite(terms.principal) || terms.principal < 0) {
    throw new AppError("VALIDATION_ERROR", "`principal` must be a non-negative number");
  }
  if (
    typeof terms.interestRateBps !== "number" ||
    !Number.isFinite(terms.interestRateBps) ||
    terms.interestRateBps < 0
  ) {
    throw new AppError("VALIDATION_ERROR", "`interestRateBps` must be a non-negative number");
  }

  const remainingMonths = Math.max(1, Math.floor(terms.remainingTermMonths ?? DEFAULT_LOAN_TERM_MONTHS));
  const dueDate = parseValidDate(terms.dueDate, "dueDate");
  const asOf = options?.asOf ? parseValidDate(options.asOf, "asOf") : new Date();
  const adjustment =
    options?.adjustment !== undefined
      ? options.adjustment ?? undefined
      : upcomingAdjustments.get(terms.loanId);

  const graceEnd = resolveGracePeriodEnd(dueDate, terms.gracePeriodEndsAt, adjustment);
  const dueDateIso = dueDate.toISOString();
  const graceIso = graceEnd ? graceEnd.toISOString() : null;
  const termsSignature = buildTermsSignature(terms, dueDateIso, graceIso, adjustment);

  const existingLateFeeBalance = roundCents(Math.max(0, terms.lateFeeBalance ?? 0));
  const servicingFee = roundCents(Math.max(0, terms.servicingFee ?? 0));
  const feeDelta = roundCents(adjustment?.feeAdjustment ?? 0);

  // 1. Approved skip for this upcoming payment: zero due now, advance schedule by 1 month.
  if (adjustment?.skipApproved) {
    const nextDue = addOneMonthUtc(dueDate).toISOString();
    return {
      loanId: terms.loanId,
      status: "SKIPPED",
      scheduledDueDate: dueDateIso,
      effectiveDueDate: nextDue,
      gracePeriodEndsAt: graceIso,
      inGracePeriod: false,
      skipApproved: true,
      principalAmount: 0,
      interestAmount: 0,
      feesAmount: 0,
      feeDetails: {
        existingLateFeeBalance,
        servicingFee,
        assessedLateFee: 0,
        feeAdjustment: feeDelta,
      },
      totalAmount: 0,
      remainingPrincipalAfterPayment: roundCents(terms.principal),
      termsSignature,
      computedAt: asOf.toISOString(),
    };
  }

  // 2. Grace period & overdue evaluation.
  const pastScheduledDue = asOf.getTime() > dueDate.getTime();
  const hasGraceWindow = graceEnd !== null && graceEnd.getTime() > dueDate.getTime();
  const withinGraceWindow =
    hasGraceWindow && asOf.getTime() <= graceEnd!.getTime();
  const inGracePeriod = hasGraceWindow && (pastScheduledDue ? withinGraceWindow : true);
  const isOverduePastGrace =
    pastScheduledDue && (!hasGraceWindow || asOf.getTime() > graceEnd!.getTime());

  const overduePenalty = roundCents(
    Math.max(0, terms.overdueLateFeeAmount ?? DEFAULT_SCHEDULED_LATE_FEE)
  );
  // While inside an approved or active grace period, no new overdue late fee is charged.
  const assessedLateFee = isOverduePastGrace ? overduePenalty : 0;

  const rawFees = existingLateFeeBalance + servicingFee + assessedLateFee + feeDelta;
  const feesAmount = roundCents(Math.max(0, rawFees));

  // 3. Monthly interest & principal amortization split.
  const principal = roundCents(terms.principal);
  const monthlyRate = terms.interestRateBps / 10_000 / 12;
  const interestAmount = principal === 0 ? 0 : roundCents(principal * monthlyRate);

  let principalAmount = 0;
  if (principal > 0) {
    if (monthlyRate === 0) {
      principalAmount =
        remainingMonths === 1
          ? principal
          : Math.min(principal, roundCents(principal / remainingMonths));
    } else if (remainingMonths === 1) {
      principalAmount = principal;
    } else {
      const factor = (1 + monthlyRate) ** remainingMonths;
      const scheduledInstallment = roundCents(
        (principal * (monthlyRate * factor)) / (factor - 1)
      );
      principalAmount = Math.min(
        principal,
        Math.max(0, roundCents(scheduledInstallment - interestAmount))
      );
    }
  }

  const totalAmount = roundCents(principalAmount + interestAmount + feesAmount);
  const effectiveDueDate = hasGraceWindow ? graceEnd!.toISOString() : dueDateIso;
  const status: PaymentBreakdown["status"] = isOverduePastGrace
    ? "OVERDUE"
    : inGracePeriod
      ? "IN_GRACE_PERIOD"
      : "SCHEDULED";

  return {
    loanId: terms.loanId,
    status,
    scheduledDueDate: dueDateIso,
    effectiveDueDate,
    gracePeriodEndsAt: graceIso,
    inGracePeriod,
    skipApproved: false,
    principalAmount,
    interestAmount,
    feesAmount,
    feeDetails: {
      existingLateFeeBalance,
      servicingFee,
      assessedLateFee,
      feeAdjustment: feeDelta,
    },
    totalAmount,
    remainingPrincipalAfterPayment: roundCents(Math.max(0, principal - principalAmount)),
    termsSignature,
    computedAt: asOf.toISOString(),
  };
}

/**
 * Live preview of the borrower's next scheduled payment breakdown.
 */
export function previewNextScheduledPayment(
  terms: ScheduledLoanTermsInput,
  options?: { asOf?: Date | string }
): PaymentBreakdown {
  return computeScheduledPaymentBreakdown(terms, { asOf: options?.asOf });
}

/**
 * Executes and records the scheduled payment using the exact same breakdown
 * logic as `previewNextScheduledPayment`, consuming any one-time upcoming
 * payment adjustment for that cycle.
 */
export function executeScheduledPayment(
  terms: ScheduledLoanTermsInput,
  options?: { executedAt?: Date | string }
): RecordedScheduledPayment {
  const executedAtDate = options?.executedAt
    ? parseValidDate(options.executedAt, "executedAt")
    : new Date();
  const breakdown = computeScheduledPaymentBreakdown(terms, { asOf: executedAtDate });
  // Consume the one-time adjustment for the cycle that just ran.
  upcomingAdjustments.delete(terms.loanId);

  const record: RecordedScheduledPayment = {
    paymentId: crypto.randomUUID(),
    loanId: terms.loanId,
    executedAt: executedAtDate.toISOString(),
    breakdown,
  };
  const list = recordedPayments.get(terms.loanId) ?? [];
  list.push(record);
  recordedPayments.set(terms.loanId, list);
  return record;
}

export function listRecordedScheduledPayments(
  loanId: string
): RecordedScheduledPayment[] {
  return [...(recordedPayments.get(loanId) ?? [])];
}
