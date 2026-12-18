// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Statement line-item dispute HTTP surface.
 *
 * Borrower endpoints live under /api/loan (ownership-checked):
 *   POST /api/loan/:id/statement-disputes  — dispute a line item
 *   GET  /api/loan/:id/statement-disputes  — the caller's disputes and their status
 *
 * Admin endpoints live under /api/admin:
 *   GET  /api/admin/statement-disputes                     — unresolved queue
 *   POST /api/admin/statement-disputes/:disputeId/review   — OPEN -> UNDER_REVIEW
 *   POST /api/admin/statement-disputes/:disputeId/resolve  — record outcome + adjustment
 */

import { Router, Response } from "express";
import { requireAdmin, type AuthenticatedRequest } from "../middleware/auth.js";
import { requireLoanOwnership } from "../security/requireResourceOwnership.js";
import {
  createStatementDispute,
  listDisputesForBorrower,
  listUnresolvedDisputes,
  startDisputeReview,
  resolveStatementDispute,
  StatementDisputeError,
} from "../services/statementDispute.js";
import logger from "../utils/logger.js";
import { idempotencyMiddleware } from "../middleware/idempotency.js";

export const statementDisputeLoanRouter = Router({ mergeParams: true });
export const statementDisputeAdminRouter = Router();

function sendError(res: Response, err: unknown, fallback: string) {
  if (err instanceof StatementDisputeError) {
    return res.status(err.httpStatus).json({ error: err.code, message: err.message });
  }
  logger.error("Statement dispute request failed", { err });
  return res.status(500).json({ error: fallback });
}

statementDisputeLoanRouter.post("/:id/statement-disputes", idempotencyMiddleware, async (req: AuthenticatedRequest, res: Response) => {
  const loanId = String(req.params?.id ?? "");
  const owned = await requireLoanOwnership(req, res, loanId);
  if (!owned) return;
  const borrowerAddress = String((owned as any).borrowerAddress);
  const body = req.body ?? {};
  try {
    const created = await createStatementDispute({
      loanId,
      borrowerAddress,
      statementPeriod: body.statementPeriod,
      lineItemId: body.lineItemId,
      lineItemLabel: body.lineItemLabel,
      reason: body.reason,
      ipAddress: req.ip,
    });
    return res.status(201).json(created);
  } catch (err) {
    return sendError(res, err, "dispute_create_failed");
  }
});

statementDisputeLoanRouter.get("/:id/statement-disputes", async (req: AuthenticatedRequest, res: Response) => {
  const loanId = String(req.params?.id ?? "");
  const owned = await requireLoanOwnership(req, res, loanId);
  if (!owned) return;
  const borrowerAddress = String((owned as any).borrowerAddress);
  try {
    const disputes = await listDisputesForBorrower(loanId, borrowerAddress);
    return res.json({ loanId, disputes });
  } catch (err) {
    return sendError(res, err, "dispute_list_failed");
  }
});

statementDisputeAdminRouter.get("/statement-disputes", requireAdmin, async (_req: AuthenticatedRequest, res: Response) => {
  try {
    return res.json({ disputes: await listUnresolvedDisputes() });
  } catch (err) {
    return sendError(res, err, "dispute_queue_failed");
  }
});

statementDisputeAdminRouter.post(
  "/statement-disputes/:disputeId/review",
  requireAdmin,
  async (req: AuthenticatedRequest, res: Response) => {
    try {
      const updated = await startDisputeReview(
        String(req.params?.disputeId ?? ""),
        req.user?.walletAddress ?? "admin-api-key",
        req.ip
      );
      return res.json(updated);
    } catch (err) {
      return sendError(res, err, "dispute_review_failed");
    }
  }
);

statementDisputeAdminRouter.post(
  "/statement-disputes/:disputeId/resolve",
  requireAdmin,
  async (req: AuthenticatedRequest, res: Response) => {
    const body = req.body ?? {};
    try {
      const updated = await resolveStatementDispute({
        disputeId: String(req.params?.disputeId ?? ""),
        outcome: body.outcome,
        adjustmentAmount: body.adjustmentAmount,
        resolutionNote: body.resolutionNote,
        resolvedBy: req.user?.walletAddress ?? "admin-api-key",
        ipAddress: req.ip,
      });
      return res.json(updated);
    } catch (err) {
      return sendError(res, err, "dispute_resolve_failed");
    }
  }
);
