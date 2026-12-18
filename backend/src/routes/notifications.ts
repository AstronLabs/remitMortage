// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { Router, Request, Response } from "express";
import logger from "../utils/logger.js";
import {
  getNotificationPreference,
  upsertNotificationPreference,
  getInAppNotificationsPage,
  countUnreadInAppNotifications,
  markInAppNotificationRead,
  markAllInAppNotificationsRead,
  createInAppNotification,
} from "../services/db.js";
import { dispatchMaturityAlerts } from "../services/notification.js";
import {
  confirmPhoneVerification,
  PhoneVerificationError,
  requestPhoneVerification,
} from "../services/phoneVerification.js";
import type { NotificationFrequency } from "../services/db.js";
import {
  decodeCursor,
  parsePageQuery,
  InvalidPaginationError,
} from "../utils/pagination.js";

export const notificationsRouter = Router();

const VALID_FREQUENCIES: NotificationFrequency[] = ["IMMEDIATE", "DAILY_DIGEST", "WEEKLY_DIGEST"];

function isValidFrequency(value: unknown): value is NotificationFrequency {
  return typeof value === "string" && (VALID_FREQUENCIES as string[]).includes(value);
}

/**
 * GET /api/notifications
 * Fetch cursor-paginated in-app notifications for a given wallet address.
 *
 * `?limit` defaults to 20 and is capped at 100; `?cursor` is the opaque
 * `nextCursor` from the previous page (issue #993).
 */
notificationsRouter.get("/", async (req: Request, res: Response) => {
  const address = (req.query.address || req.query.walletAddress || req.query.userId) as string;

  if (!address) {
    return res.status(400).json({ error: "Address or walletAddress query parameter is required." });
  }

  try {
    const query = parsePageQuery(req.query as Record<string, unknown>);
    const cursor = decodeCursor(query.cursor);
    const page = await getInAppNotificationsPage(address, { limit: query.limit, cursor });
    const unreadCount = await countUnreadInAppNotifications(address);

    return res.json({
      notifications: page.data,
      unreadCount,
      pagination: { ...page.pagination, cursor: query.cursor },
    });
  } catch (error: any) {
    if (error instanceof InvalidPaginationError) {
      return res.status(400).json({ error: error.code, field: error.field, message: error.message });
    }
    logger.error("[NotificationsRouter] Error fetching in-app notifications:", { error });
    return res.status(500).json({ error: "Failed to fetch in-app notifications." });
  }
});

/**
 * PATCH /api/notifications/:id/read
 * Mark a single in-app notification as read.
 */
notificationsRouter.patch("/:id/read", async (req: Request, res: Response) => {
  const { id } = req.params;
  const address = (req.body.address || req.body.walletAddress || req.query.address) as string;

  if (!address) {
    return res.status(400).json({ error: "Address or walletAddress is required." });
  }

  try {
    const rawId = req.params.id;
    const id = Array.isArray(rawId) ? rawId[0] : rawId;
    await markInAppNotificationRead(id, address);
    return res.json({ success: true, message: `Notification ${id} marked as read.` });
  } catch (error: any) {
    logger.error("[NotificationsRouter] Error marking notification read:", { id, error });
    return res.status(500).json({ error: "Failed to mark notification as read." });
  }
});

/**
 * POST /api/notifications/read-all
 * Mark all in-app notifications as read for a given wallet address.
 */
notificationsRouter.post("/read-all", async (req: Request, res: Response) => {
  const { address, walletAddress } = req.body;
  const targetAddress = address || walletAddress;

  if (!targetAddress) {
    return res.status(400).json({ error: "Address or walletAddress is required." });
  }

  try {
    await markAllInAppNotificationsRead(targetAddress);
    return res.json({ success: true, message: "All notifications marked as read." });
  } catch (error: any) {
    logger.error("[NotificationsRouter] Error marking all notifications read:", { address: targetAddress, error });
    return res.status(500).json({ error: "Failed to mark all notifications as read." });
  }
});

/**
 * POST /api/notifications/in-app
 * Ingest a new in-app notification.
 */
notificationsRouter.post("/in-app", async (req: Request, res: Response) => {
  const { address, walletAddress, title, message, variant, metadata } = req.body;
  const targetAddress = address || walletAddress;

  if (!targetAddress || !title) {
    return res.status(400).json({ error: "Address and title are required." });
  }

  try {
    const notification = await createInAppNotification({
      walletAddress: targetAddress,
      title,
      message,
      variant,
      metadata,
    });

    return res.json({ success: true, notification });
  } catch (error: any) {
    logger.error("[NotificationsRouter] Error creating in-app notification:", { error });
    return res.status(500).json({ error: "Failed to create in-app notification." });
  }
});

/**
 * GET /api/notifications/preferences
 * Fetch notification preferences for a user by address or applicantId.
 */
notificationsRouter.get("/preferences", async (req: Request, res: Response) => {
  const address = (req.query.address || req.query.userId) as string;

  if (!address) {
    return res.status(400).json({ error: "Address or userId query parameter is required." });
  }

  try {
    const preferences = await getNotificationPreference(address);
    return res.json({ preferences: preferences || null });
  } catch (error: any) {
    logger.error("[NotificationsRouter] Error fetching preferences:", { error });
    return res.status(500).json({ error: "Failed to fetch notification preferences." });
  }
});

/**
 * POST /api/notifications/preferences
 * Save notification preferences for a user in the database.
 */
notificationsRouter.post("/preferences", async (req: Request, res: Response) => {
  const {
    address,
    userId,
    email,
    phone,
    emailAlerts,
    smsAlerts,
    escrowApproaching,
    escrowReached,
    paymentMissed,
    loanMilestones,
    governanceAlerts,
    depositsFrequency,
    milestonesFrequency,
    governanceFrequency,
    securityFrequency,
    webhookUrl,
  } = req.body;
  const targetId = address || userId;

  if (!targetId) {
    return res.status(400).json({ error: "Address or userId is required." });
  }

  // Security alerts are never configurable — reject the request outright
  // rather than silently ignoring the field, so a client relying on this
  // (a bug, or a UI that doesn't yet know better) finds out immediately.
  if (securityFrequency !== undefined) {
    return res.status(400).json({
      error: "security_frequency_not_configurable",
      message: "Security alerts are always delivered immediately and cannot be changed.",
    });
  }

  for (const [field, value] of [
    ["depositsFrequency", depositsFrequency],
    ["milestonesFrequency", milestonesFrequency],
    ["governanceFrequency", governanceFrequency],
  ] as const) {
    if (value !== undefined && !isValidFrequency(value)) {
      return res.status(400).json({
        error: "invalid_frequency",
        field,
        message: `${field} must be one of: ${VALID_FREQUENCIES.join(", ")}`,
      });
    }
  }

  try {
    const updated = await upsertNotificationPreference(targetId, {
      email,
      phone,
      emailAlerts: Boolean(emailAlerts),
      smsAlerts: Boolean(smsAlerts),
      escrowApproaching: Boolean(escrowApproaching),
      escrowReached: Boolean(escrowReached),
      paymentMissed: Boolean(paymentMissed),
      loanMilestones: Boolean(loanMilestones),
      governanceAlerts: Boolean(governanceAlerts),
      ...(isValidFrequency(depositsFrequency) ? { depositsFrequency } : {}),
      ...(isValidFrequency(milestonesFrequency) ? { milestonesFrequency } : {}),
      ...(isValidFrequency(governanceFrequency) ? { governanceFrequency } : {}),
      webhookUrl,
    });

    return res.json({ success: true, preferences: updated });
  } catch (error: any) {
    logger.error("[NotificationsRouter] Error saving preferences:", { error });
    return res.status(500).json({ error: "Failed to save notification preferences." });
  }
});

function sendPhoneVerificationError(res: Response, error: unknown): Response | void {
  if (!(error instanceof PhoneVerificationError)) return undefined;
  const status = error.code === "rate_limited" ? 429 : 400;
  if (error.retryAfterSeconds !== undefined) res.setHeader("Retry-After", String(error.retryAfterSeconds));
  return res.status(status).json({
    error: error.code,
    message: error.message,
    ...(error.retryAfterSeconds !== undefined ? { retryAfter: error.retryAfterSeconds } : {}),
  });
}

/**
 * POST /api/notifications/phone/verification
 * Sends a one-time code by SMS to the given number. Rate-limited per number.
 * Body: { address, phone }
 */
notificationsRouter.post("/phone/verification", async (req: Request, res: Response) => {
  const { address, phone } = req.body ?? {};
  if (!address || typeof address !== "string") {
    return res.status(400).json({ error: "Address is required." });
  }
  try {
    const { expiresAt } = await requestPhoneVerification(address, phone);
    return res.status(202).json({ success: true, expiresAt });
  } catch (error: any) {
    if (sendPhoneVerificationError(res, error)) return;
    logger.error("[NotificationsRouter] Error requesting phone verification:", { error });
    return res.status(500).json({ error: "Failed to send verification code." });
  }
});

/**
 * POST /api/notifications/phone/verification/confirm
 * Confirms the code and marks the number verified for SMS delivery.
 * Body: { address, phone, code }
 */
notificationsRouter.post("/phone/verification/confirm", async (req: Request, res: Response) => {
  const { address, phone, code } = req.body ?? {};
  if (!address || typeof address !== "string") {
    return res.status(400).json({ error: "Address is required." });
  }
  try {
    const result = await confirmPhoneVerification(address, phone, code);
    return res.json({ success: true, phone: result.phone, verifiedAt: result.verifiedAt });
  } catch (error: any) {
    if (sendPhoneVerificationError(res, error)) return;
    logger.error("[NotificationsRouter] Error confirming phone verification:", { error });
    return res.status(500).json({ error: "Failed to verify phone number." });
  }
});

/**
 * POST /api/notifications/evaluate
 * Triggers evaluation and dispatch of escrow maturity or milestone alerts based on user settings.
 */
notificationsRouter.post("/evaluate", async (req: Request, res: Response) => {
  const { address, event } = req.body;

  if (!address || !event || !event.type) {
    return res.status(400).json({ error: "Address and event specification are required." });
  }

  try {
    await dispatchMaturityAlerts(address, event);
    return res.json({ success: true, message: `Maturity alert evaluated for ${event.type}` });
  } catch (error: any) {
    logger.error("[NotificationsRouter] Error evaluating maturity alert:", { error });
    return res.status(500).json({ error: "Failed to evaluate maturity alert." });
  }
});
