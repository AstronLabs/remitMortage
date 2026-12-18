// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Servicer performance scorecard (issue #1099).
 *
 * Splits a transferred loan's delinquency and repayment activity into
 * before/after the servicing transfer, using LoanServicingTransfer.
 * `missedPaymentsAtTransfer` (a snapshot of LoanApplication.missedPayments
 * taken at the moment the transfer was initiated) as the delinquency
 * dividing line, and the transfer's `effectiveDate` as the dividing line for
 * LoanRepayment timestamps.
 */

import { prisma } from "./db.js";

export interface ServicerPeriodMetrics {
  missedPayments: number;
  repaymentCount: number;
  /** Mean gap between consecutive repayments in this period, in days. Null with fewer than two repayments. */
  averageDaysBetweenRepayments: number | null;
}

export interface LoanServicerScorecard {
  loanId: string;
  fromServicer: string | null;
  toServicer: string;
  effectiveDate: string;
  before: ServicerPeriodMetrics;
  after: ServicerPeriodMetrics;
}

const MS_PER_DAY = 1000 * 60 * 60 * 24;

function averageDaysBetween(timestamps: Date[]): number | null {
  if (timestamps.length < 2) return null;
  const sorted = [...timestamps].sort((a, b) => a.getTime() - b.getTime());
  let totalMs = 0;
  for (let i = 1; i < sorted.length; i++) {
    totalMs += sorted[i].getTime() - sorted[i - 1].getTime();
  }
  return totalMs / (sorted.length - 1) / MS_PER_DAY;
}

/**
 * Before/after scorecard for one loan's most recently completed servicing
 * transfer. Returns null if the loan has no completed transfer to compare
 * around.
 */
export async function getLoanServicerScorecard(loanId: string): Promise<LoanServicerScorecard | null> {
  const loan = await prisma.loanApplication.findFirst({
    where: { id: loanId, deletedAt: null },
    select: {
      id: true,
      missedPayments: true,
      applicant: { select: { stellarAddress: true } },
      servicingTransfers: {
        where: { status: "COMPLETED" },
        orderBy: { completedAt: "desc" },
        take: 1,
      },
    },
  });
  if (!loan) return null;

  const transfer = loan.servicingTransfers[0];
  if (!transfer || !transfer.completedAt) return null;

  const borrower = await prisma.borrower.findUnique({
    where: { stellarAddress: loan.applicant.stellarAddress },
  });
  const repayments = borrower
    ? await prisma.loanRepayment.findMany({
        where: { borrowerId: borrower.id },
        select: { createdAt: true },
      })
    : [];

  const splitAt = transfer.effectiveDate.getTime();
  const beforeTimestamps = repayments.filter((r) => r.createdAt.getTime() < splitAt).map((r) => r.createdAt);
  const afterTimestamps = repayments.filter((r) => r.createdAt.getTime() >= splitAt).map((r) => r.createdAt);

  const missedBefore = transfer.missedPaymentsAtTransfer ?? 0;
  const missedAfter = Math.max(0, loan.missedPayments - missedBefore);

  return {
    loanId: loan.id,
    fromServicer: transfer.fromServicer,
    toServicer: transfer.toServicer,
    effectiveDate: transfer.effectiveDate.toISOString(),
    before: {
      missedPayments: missedBefore,
      repaymentCount: beforeTimestamps.length,
      averageDaysBetweenRepayments: averageDaysBetween(beforeTimestamps),
    },
    after: {
      missedPayments: missedAfter,
      repaymentCount: afterTimestamps.length,
      averageDaysBetweenRepayments: averageDaysBetween(afterTimestamps),
    },
  };
}

export interface ServicerPerformanceSummary {
  servicer: string;
  loanCount: number;
  totalMissedPaymentsAfter: number;
  totalRepaymentsAfter: number;
  averageDaysBetweenRepaymentsAfter: number | null;
}

/**
 * Aggregated post-transfer performance for a servicer, across every loan
 * ever transferred to it. Deliberately reports only aggregated counts —
 * no loan id, borrower address, or other per-borrower detail.
 */
export async function getServicerPerformanceSummary(servicer: string): Promise<ServicerPerformanceSummary> {
  const transfers = await prisma.loanServicingTransfer.findMany({
    where: { toServicer: servicer, status: "COMPLETED" },
    include: {
      loanApplication: {
        select: { missedPayments: true, applicant: { select: { stellarAddress: true } } },
      },
    },
  });

  let totalMissedPaymentsAfter = 0;
  let totalRepaymentsAfter = 0;
  const allIntervalsMs: number[] = [];

  for (const transfer of transfers) {
    const loan = transfer.loanApplication;
    const missedBefore = transfer.missedPaymentsAtTransfer ?? 0;
    totalMissedPaymentsAfter += Math.max(0, loan.missedPayments - missedBefore);

    if (!transfer.completedAt) continue;
    const borrower = await prisma.borrower.findUnique({
      where: { stellarAddress: loan.applicant.stellarAddress },
    });
    if (!borrower) continue;

    const repayments = await prisma.loanRepayment.findMany({
      where: { borrowerId: borrower.id, createdAt: { gte: transfer.effectiveDate } },
      select: { createdAt: true },
    });
    totalRepaymentsAfter += repayments.length;

    const sorted = repayments.map((r) => r.createdAt).sort((a, b) => a.getTime() - b.getTime());
    for (let i = 1; i < sorted.length; i++) {
      allIntervalsMs.push(sorted[i].getTime() - sorted[i - 1].getTime());
    }
  }

  const averageDaysBetweenRepaymentsAfter =
    allIntervalsMs.length > 0
      ? allIntervalsMs.reduce((sum, ms) => sum + ms, 0) / allIntervalsMs.length / MS_PER_DAY
      : null;

  return {
    servicer,
    loanCount: transfers.length,
    totalMissedPaymentsAfter,
    totalRepaymentsAfter,
    averageDaysBetweenRepaymentsAfter,
  };
}
