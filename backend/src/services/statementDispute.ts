// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Formal disputes of a single statement line item.
 *
 * Borrower flow: dispute one line item (for example a fee) on one statement
 * period with a written reason, then track it through
 * OPEN -> UNDER_REVIEW -> RESOLVED.
 *
 * Admin flow: pick up an open dispute for review, then resolve it as UPHELD
 * (with an optional adjustment credited to the borrower) or REJECTED, with a
 * note the borrower can read. Every step is written to the audit log.
 */

import { prisma } from "./db.js";
import { logAudit } from "./audit.js";
import logger from "../utils/logger.js";

export const DISPUTE_STATUSES = ["OPEN", "UNDER_REVIEW", "RESOLVED"] as const;
export const DISPUTE_OUTCOMES = ["UPHELD", "REJECTED"] as const;

export type DisputeStatus = (typeof DISPUTE_STATUSES)[number];
export type DisputeOutcome = (typeof DISPUTE_OUTCOMES)[number];

export class StatementDisputeError extends Error {
  constructor(
    public readonly code: string,
    message: string,
    public readonly httpStatus = 400
  ) {
    super(message);
  }
}

const PERIOD_RE = /^\d{4}-(0[1-9]|1[0-2])$/;
const LINE_ITEM_RE = /^[A-Za-z0-9._:-]{1,100}$/;

function requirePeriod(value: unknown): string {
  if (typeof value !== "string" || !PERIOD_RE.test(value)) {
    throw new StatementDisputeError("invalid_statement_period", "statementPeriod must be YYYY-MM");
  }
  return value;
}

function requireLineItemId(value: unknown): string {
  if (typeof value !== "string" || !LINE_ITEM_RE.test(value)) {
    throw new StatementDisputeError("invalid_line_item", "lineItemId is required");
  }
  return value;
}

function requireText(value: unknown, field: string, min: number, max: number): string {
  const text = typeof value === "string" ? value.trim() : "";
  if (text.length < min || text.length > max) {
    throw new StatementDisputeError(
      `invalid_${field}`,
      `${field} must be between ${min} and ${max} characters`
    );
  }
  return text;
}

export interface CreateDisputeInput {
  loanId: string;
  borrowerAddress: string;
  statementPeriod: unknown;
  lineItemId: unknown;
  lineItemLabel?: unknown;
  reason: unknown;
  ipAddress?: string;
}

/** Borrower files a dispute against one line item on one statement. */
export async function createStatementDispute(input: CreateDisputeInput) {
  const statementPeriod = requirePeriod(input.statementPeriod);
  const lineItemId = requireLineItemId(input.lineItemId);
  const reason = requireText(input.reason, "reason", 10, 2000);
  const lineItemLabel =
    typeof input.lineItemLabel === "string" && input.lineItemLabel.trim()
      ? input.lineItemLabel.trim().slice(0, 200)
      : null;

  const existing = await (prisma as any).statementDispute.findFirst({
    where: {
      loanApplicationId: input.loanId,
      statementPeriod,
      lineItemId,
      status: { in: ["OPEN", "UNDER_REVIEW"] },
    },
  });
  if (existing) {
    throw new StatementDisputeError(
      "dispute_pending",
      "This line item already has a dispute in progress",
      409
    );
  }

  const created = await (prisma as any).statementDispute.create({
    data: {
      loanApplicationId: input.loanId,
      borrowerAddress: input.borrowerAddress,
      statementPeriod,
      lineItemId,
      lineItemLabel,
      reason,
      status: "OPEN",
    },
  });

  logAudit({
    action: "STATEMENT_DISPUTE_OPENED",
    actorAddress: input.borrowerAddress,
    ipAddress: input.ipAddress,
    metadata: { loanId: input.loanId, disputeId: created.id, statementPeriod, lineItemId },
  });
  logger.info(`[statement-dispute] ${created.id} opened for loan ${input.loanId}`);
  return created;
}

/** The disputes one borrower filed on one loan, oldest first. */
export async function listDisputesForBorrower(loanId: string, borrowerAddress: string) {
  return (prisma as any).statementDispute.findMany({
    where: { loanApplicationId: loanId, borrowerAddress },
    orderBy: { createdAt: "asc" },
  });
}

/** Admin queue: every dispute not yet resolved, oldest first. */
export async function listUnresolvedDisputes() {
  return (prisma as any).statementDispute.findMany({
    where: { status: { in: ["OPEN", "UNDER_REVIEW"] } },
    orderBy: { createdAt: "asc" },
  });
}

async function loadDispute(disputeId: string) {
  const dispute: any = await (prisma as any).statementDispute.findUnique({
    where: { id: disputeId },
  });
  if (!dispute) throw new StatementDisputeError("not_found", "Dispute not found", 404);
  return dispute;
}

/** Admin moves an OPEN dispute to UNDER_REVIEW. */
export async function startDisputeReview(disputeId: string, reviewedBy: string, ipAddress?: string) {
  const dispute = await loadDispute(disputeId);
  if (dispute.status !== "OPEN") {
    throw new StatementDisputeError("invalid_transition", `Dispute is ${dispute.status}`, 409);
  }
  const updated = await (prisma as any).statementDispute.update({
    where: { id: disputeId },
    data: { status: "UNDER_REVIEW", reviewedBy, reviewStartedAt: new Date() },
  });
  logAudit({
    action: "STATEMENT_DISPUTE_REVIEW_STARTED",
    actorAddress: reviewedBy,
    ipAddress,
    metadata: { disputeId, loanId: dispute.loanApplicationId },
  });
  return updated;
}

export interface ResolveDisputeInput {
  disputeId: string;
  outcome: unknown;
  adjustmentAmount?: unknown;
  resolutionNote: unknown;
  resolvedBy: string;
  ipAddress?: string;
}

/**
 * Admin resolves a dispute. UPHELD may carry a positive adjustment credited to
 * the borrower; REJECTED always records an adjustment of 0.
 */
export async function resolveStatementDispute(input: ResolveDisputeInput) {
  const outcome = input.outcome;
  if (outcome !== "UPHELD" && outcome !== "REJECTED") {
    throw new StatementDisputeError("invalid_outcome", "outcome must be UPHELD or REJECTED");
  }
  const resolutionNote = requireText(input.resolutionNote, "resolutionNote", 10, 2000);

  let adjustmentAmount = 0;
  if (outcome === "UPHELD" && input.adjustmentAmount !== undefined && input.adjustmentAmount !== null) {
    adjustmentAmount = Number(input.adjustmentAmount);
    if (!Number.isFinite(adjustmentAmount) || adjustmentAmount < 0) {
      throw new StatementDisputeError(
        "invalid_adjustment",
        "adjustmentAmount must be a non-negative number"
      );
    }
  }

  const dispute = await loadDispute(input.disputeId);
  if (dispute.status === "RESOLVED") {
    throw new StatementDisputeError("already_resolved", "Dispute is already resolved", 409);
  }

  const updated = await (prisma as any).statementDispute.update({
    where: { id: input.disputeId },
    data: {
      status: "RESOLVED",
      outcome,
      adjustmentAmount,
      resolutionNote,
      resolvedBy: input.resolvedBy,
      resolvedAt: new Date(),
    },
  });

  logAudit({
    action: "STATEMENT_DISPUTE_RESOLVED",
    actorAddress: input.resolvedBy,
    ipAddress: input.ipAddress,
    metadata: {
      disputeId: input.disputeId,
      loanId: dispute.loanApplicationId,
      statementPeriod: dispute.statementPeriod,
      lineItemId: dispute.lineItemId,
      outcome,
      adjustmentAmount,
    },
  });
  logger.info(`[statement-dispute] ${input.disputeId} resolved ${outcome} adjustment=${adjustmentAmount}`);
  return updated;
}
