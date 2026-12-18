// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { Router, type Response } from "express";
import { requireAdmin, type AuthenticatedRequest } from "../middleware/auth.js";
import {
  getIdempotencyTtlSeconds,
  MAX_IDEMPOTENCY_TTL_SECONDS,
  MIN_IDEMPOTENCY_TTL_SECONDS,
  setIdempotencyTtlSeconds,
} from "../middleware/idempotency.js";
import { logAudit } from "../services/audit.js";

/** Admin control over how long stored idempotency keys are honoured (issue #1181). */
export const adminIdempotencyRouter = Router();

/**
 * @openapi
 * /api/admin/idempotency-ttl:
 *   get:
 *     summary: Get how long an Idempotency-Key is honoured
 *     tags: [Admin]
 *     responses:
 *       200:
 *         description: The expiry window in seconds.
 *   put:
 *     summary: Set how long an Idempotency-Key is honoured
 *     tags: [Admin]
 *     requestBody:
 *       required: true
 *       content:
 *         application/json:
 *           schema:
 *             type: object
 *             required: [ttlSeconds]
 *             properties:
 *               ttlSeconds: { type: integer, minimum: 60, maximum: 2592000 }
 *     responses:
 *       200:
 *         description: The updated expiry window.
 *       400:
 *         description: ttlSeconds out of range.
 */
adminIdempotencyRouter.get("/idempotency-ttl", requireAdmin, (_req: AuthenticatedRequest, res: Response) => {
  res.json({
    ttlSeconds: getIdempotencyTtlSeconds(),
    minTtlSeconds: MIN_IDEMPOTENCY_TTL_SECONDS,
    maxTtlSeconds: MAX_IDEMPOTENCY_TTL_SECONDS,
  });
});

adminIdempotencyRouter.put("/idempotency-ttl", requireAdmin, async (req: AuthenticatedRequest, res: Response) => {
  const ttlSeconds = req.body?.ttlSeconds;
  try {
    setIdempotencyTtlSeconds(ttlSeconds);
  } catch (error) {
    return res.status(400).json({
      error: "invalid_ttl_seconds",
      message: error instanceof Error ? error.message : "Invalid ttlSeconds",
    });
  }
  await logAudit({
    action: "IDEMPOTENCY_TTL_UPDATED",
    actorAddress: req.user?.walletAddress,
    ipAddress: req.ip,
    metadata: { ttlSeconds },
  });
  return res.json({ ttlSeconds: getIdempotencyTtlSeconds() });
});
