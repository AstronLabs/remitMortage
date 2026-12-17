// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { Router, type Response } from "express";
import { StrKey } from "@stellar/stellar-sdk";
import { requireAdmin, type AuthenticatedRequest } from "../middleware/auth.js";
import {
  getReapplicationCooldownDays,
  grantReapplicationOverride,
  MAX_REAPPLICATION_COOLDOWN_DAYS,
  setReapplicationCooldownDays,
} from "../services/reapplicationCooldown.js";
import { logAudit } from "../services/audit.js";
import logger from "../utils/logger.js";

/**
 * Admin control over the reapplication cooldown and per-applicant overrides
 * (issue #1200).
 */
export const adminReapplicationCooldownRouter = Router();

const MAX_OVERRIDE_REASON_LENGTH = 1000;

/**
 * @openapi
 * /api/admin/reapplication-cooldown:
 *   get:
 *     summary: Get the cooldown before a withdrawn or rejected applicant may reapply
 *     tags: [Admin]
 *     responses:
 *       200:
 *         description: The cooldown in days (0 means no cooldown).
 *   put:
 *     summary: Set the reapplication cooldown
 *     tags: [Admin]
 *     requestBody:
 *       required: true
 *       content:
 *         application/json:
 *           schema:
 *             type: object
 *             required: [cooldownDays]
 *             properties:
 *               cooldownDays: { type: integer, minimum: 0, maximum: 365 }
 *     responses:
 *       200:
 *         description: The updated cooldown.
 *       400:
 *         description: cooldownDays out of range.
 */
adminReapplicationCooldownRouter.get(
  "/reapplication-cooldown",
  requireAdmin,
  (_req: AuthenticatedRequest, res: Response) => {
    res.json({
      cooldownDays: getReapplicationCooldownDays(),
      maxCooldownDays: MAX_REAPPLICATION_COOLDOWN_DAYS,
    });
  }
);

adminReapplicationCooldownRouter.put(
  "/reapplication-cooldown",
  requireAdmin,
  async (req: AuthenticatedRequest, res: Response) => {
    const cooldownDays = req.body?.cooldownDays;
    try {
      setReapplicationCooldownDays(cooldownDays);
    } catch (error) {
      return res.status(400).json({
        error: "invalid_cooldown_days",
        message: error instanceof Error ? error.message : "Invalid cooldownDays",
      });
    }
    await logAudit({
      action: "REAPPLICATION_COOLDOWN_UPDATED",
      actorAddress: req.user?.walletAddress,
      ipAddress: req.ip,
      metadata: { cooldownDays },
    });
    return res.json({ cooldownDays: getReapplicationCooldownDays() });
  }
);

/**
 * @openapi
 * /api/admin/applicants/{address}/reapplication-override:
 *   post:
 *     summary: Let one applicant reapply before the cooldown ends
 *     tags: [Admin]
 *     parameters:
 *       - in: path
 *         name: address
 *         required: true
 *         schema: { type: string }
 *     requestBody:
 *       required: true
 *       content:
 *         application/json:
 *           schema:
 *             type: object
 *             required: [reason]
 *             properties:
 *               reason: { type: string, maxLength: 1000 }
 *     responses:
 *       201:
 *         description: The override that was granted.
 *       400:
 *         description: Invalid wallet address or missing reason.
 */
adminReapplicationCooldownRouter.post(
  "/applicants/:address/reapplication-override",
  requireAdmin,
  async (req: AuthenticatedRequest, res: Response) => {
    const address = String(req.params.address);
    if (!StrKey.isValidEd25519PublicKey(address)) {
      return res.status(400).json({ error: "invalid_address", message: "Invalid Stellar G-address" });
    }
    const reason = typeof req.body?.reason === "string" ? req.body.reason.trim() : "";
    if (!reason || reason.length > MAX_OVERRIDE_REASON_LENGTH) {
      return res.status(400).json({
        error: "invalid_reason",
        message: `reason is required and must be at most ${MAX_OVERRIDE_REASON_LENGTH} characters`,
      });
    }
    const grantedBy = req.user?.walletAddress ?? "admin";
    try {
      const override = await grantReapplicationOverride(address, grantedBy, reason);
      await logAudit({
        action: "REAPPLICATION_COOLDOWN_OVERRIDDEN",
        actorAddress: req.user?.walletAddress,
        ipAddress: req.ip,
        metadata: { walletAddress: address, reason },
      });
      return res.status(201).json(override);
    } catch (error) {
      logger.error("Reapplication override error", { error });
      return res.status(500).json({ error: "failed_to_grant_override" });
    }
  }
);
