// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Webhook Subscription Management API
 *
 * All routes are admin-gated (requireAdmin) except the signature-verification
 * helper which is intentionally public so receivers can test their integration.
 *
 * Base path: /api/webhooks  (mounted in index.ts)
 *
 * POST   /api/webhooks/subscriptions            — create subscription
 * GET    /api/webhooks/subscriptions            — list subscriptions
 * GET    /api/webhooks/subscriptions/:id        — get one subscription
 * PATCH  /api/webhooks/subscriptions/:id/status — pause / revoke / reactivate
 * POST   /api/webhooks/subscriptions/:id/rotate — rotate HMAC secret
 * POST   /api/webhooks/subscriptions/:id/rotate/confirm — confirm cutover, expire the old secret now
 * GET    /api/webhooks/subscriptions/:id/deliveries — delivery history
 * POST   /api/webhooks/deliveries/:deliveryId/replay — manual replay
 * POST   /api/webhooks/verify                   — test signature verification (public)
 */

import { Router, Request, Response } from "express";
import { requireAdmin, authMiddleware, type AuthenticatedRequest } from "../middleware/auth.js";
import { prisma } from "../services/db.js";
import {
  createSubscription,
  listSubscriptions,
  getSubscription,
  updateSubscriptionStatus,
  updateSubscriptionSubtypeFilters,
  rotateSecret,
  confirmSecretRotation,
  replayDelivery,
  sendTestEvent,
  verifyWebhookSignature,
  verifySubscriptionSignature,
  type EventTopic,
} from "../services/webhook.js";
import {
  replayEventWindow,
  checkAndIncrementRateLimit,
  MAX_REPLAY_WINDOW_MS,
  MAX_DELIVERIES_PER_REPLAY,
} from "../services/webhookReplayWindow.js";
import {
  getWebhookSchema,
  listWebhookSchemas,
  WEBHOOK_SCHEMA_VERSIONS,
  WEBHOOK_EVENT_TOPICS,
} from "../services/webhookSchemas.js";
import { AppError } from "../errors/catalog.js";
import { isAdminRequest } from "../security/requireResourceOwnership.js";
import {
  clearSubscriptionRetryConfig,
  computeRetryScheduleMs,
  DEFAULT_WEBHOOK_RETRY_PLATFORM_LIMITS,
  getSubscriptionRetryConfig,
  getWebhookRetryPlatformLimits,
  resetAllSubscriptionRetryConfigs,
  resetWebhookRetryPlatformLimits,
  resolveSubscriptionRetryPolicy,
  setSubscriptionRetryConfig,
  setWebhookRetryPlatformLimits,
} from "../services/webhookRetryPolicy.js";

export {
  DEFAULT_WEBHOOK_RETRY_PLATFORM_LIMITS,
  getSubscriptionRetryConfig,
  resetAllSubscriptionRetryConfigs,
  resetWebhookRetryPlatformLimits,
};

export const webhooksRouter = Router();

// ---------------------------------------------------------------------------
// Input validation helpers
// ---------------------------------------------------------------------------

const VALID_TOPICS = new Set([
  "deposit",
  "withdraw",
  "release",
  "disburse",
  "repay",
  "all",
]);
const SUBTYPE_FILTER_TOPICS = ["deposit", "withdraw", "release", "disburse", "repay"] as const;
const VALID_STATUSES = new Set(["active", "paused", "revoked"]);

function parseSubtypeFilters(
  value: unknown,
  topics?: unknown
): Partial<Record<EventTopic, string[]>> | null {
  if (value === undefined || value === null) return null;
  if (typeof value !== "object" || Array.isArray(value)) return null;

  const filters: Partial<Record<EventTopic, string[]>> = {};
  const subscribedTopics = Array.isArray(topics) ? topics as string[] : ["all"];
  for (const [topic, subtypes] of Object.entries(value as Record<string, unknown>)) {
    if (!SUBTYPE_FILTER_TOPICS.includes(topic as typeof SUBTYPE_FILTER_TOPICS[number])) return null;
    if (!subscribedTopics.includes("all") && !subscribedTopics.includes(topic)) return null;
    if (
      !Array.isArray(subtypes) ||
      subtypes.some((subtype) => typeof subtype !== "string" || subtype.trim() === "" || subtype.length > 100)
    ) {
      return null;
    }
    filters[topic as EventTopic] = [...new Set((subtypes as string[]).map((subtype) => subtype.trim()))];
  }
  return filters;
}

function hasValidSubtypeFilters(value: unknown): boolean {
  return value === undefined || value === null || parseSubtypeFilters(value) !== null;
}

function isValidUrl(raw: string): boolean {
  try {
    const u = new URL(raw);
    return u.protocol === "https:" || u.protocol === "http:";
  } catch {
    return false;
  }
}

// ---------------------------------------------------------------------------
// Published payload schemas (issue #990)
// ---------------------------------------------------------------------------

/**
 * @openapi
 * /api/webhooks/schemas:
 *   get:
 *     summary: List published webhook payload schemas
 *     description: >
 *       Public index of every event type and schema version.
 *
 *       **Pagination convention (issue #1100):** an event whose full payload
 *       would exceed the server's configured size limit is split into
 *       multiple deliveries instead of one oversized one. A paginated
 *       delivery's `data` carries a `pagination: { eventId, page, pageCount }`
 *       object alongside a `records` array holding that page's slice of the
 *       event's full record list. Every page of the same logical event
 *       shares `eventId`; collect all deliveries with that `eventId`, sort by
 *       `pagination.page` ascending, and concatenate their `data.records`
 *       arrays to reconstruct the complete, original list. A delivery with no
 *       `pagination` field was never paginated — its payload is the whole
 *       event as-is.
 *     tags: [Webhooks]
 *     responses:
 *       200:
 *         description: Schema index
 */
webhooksRouter.get("/schemas", (_req: Request, res: Response) => {
  const entries = listWebhookSchemas();
  return res.json({
    versions: [...WEBHOOK_SCHEMA_VERSIONS],
    topics: [...WEBHOOK_EVENT_TOPICS],
    schemas: entries.map((entry) => ({
      version: entry.version,
      topic: entry.topic,
      url: `/api/webhooks/schemas/${entry.version}/${entry.topic}`,
    })),
  });
});

/**
 * @openapi
 * /api/webhooks/schemas/{version}:
 *   get:
 *     summary: Get every schema for one webhook schema version
 *     tags: [Webhooks]
 *     parameters:
 *       - in: path
 *         name: version
 *         required: true
 *         schema: { type: integer, enum: [1, 2] }
 *     responses:
 *       200:
 *         description: Schemas keyed by event topic
 *       404:
 *         description: Unknown schema version
 */
webhooksRouter.get("/schemas/:version", (req: Request, res: Response) => {
  const version = Number(req.params.version);
  const entries = listWebhookSchemas(version);
  if (entries.length === 0) {
    return res.status(404).json({ error: "schema_version_not_found" });
  }

  return res.json({
    version,
    schemas: Object.fromEntries(entries.map((entry) => [entry.topic, entry.schema])),
  });
});

/**
 * @openapi
 * /api/webhooks/schemas/{version}/{topic}:
 *   get:
 *     summary: Get the JSON Schema for one webhook payload
 *     tags: [Webhooks]
 *     parameters:
 *       - in: path
 *         name: version
 *         required: true
 *         schema: { type: integer, enum: [1, 2] }
 *       - in: path
 *         name: topic
 *         required: true
 *         schema: { type: string, enum: [deposit, withdraw, release, disburse, repay] }
 *     responses:
 *       200:
 *         description: JSON Schema (draft 2020-12)
 *       404:
 *         description: Unknown version or event topic
 */
webhooksRouter.get("/schemas/:version/:topic", (req: Request, res: Response) => {
  const version = Number(req.params.version);
  const schema = getWebhookSchema(version, String(req.params.topic));
  if (!schema) {
    return res.status(404).json({ error: "schema_not_found" });
  }
  return res.json(schema);
});

// ---------------------------------------------------------------------------
// POST /api/webhooks/subscriptions
// ---------------------------------------------------------------------------

/**
 * @openapi
 * /api/webhooks/subscriptions:
 *   post:
 *     summary: Create a webhook subscription
 *     description: >
 *       Registers a new endpoint to receive signed webhook events.
 *       The response includes the plaintext HMAC secret — it is shown **once**
 *       and cannot be retrieved again. Store it securely.
 *     tags: [Webhooks]
 *     security:
 *       - bearerAuth: []
 *     requestBody:
 *       required: true
 *       content:
 *         application/json:
 *           schema:
 *             type: object
 *             required: [label, url]
 *             properties:
 *               label:       { type: string, example: "Acme Underwriter" }
 *               url:         { type: string, format: uri, example: "https://partner.example.com/hooks" }
 *               topics:      { type: array, items: { type: string }, example: ["deposit","disburse"] }
 *               subtypeFilters: { type: object, additionalProperties: { type: array, items: { type: string } }, example: { repay: ["payment_recorded"] } }
 *               ownerAddress: { type: string, example: "GABC..." }
 *     responses:
 *       201:
 *         description: Subscription created — secret shown once
 *       400:
 *         description: Validation error
 *       401:
 *         description: Unauthorized
 */
webhooksRouter.post(
  "/subscriptions",
  requireAdmin,
  async (req: Request, res: Response): Promise<void> => {
    const {
      label,
      url,
      topics,
      subtypeFilters,
      ownerAddress,
      webhookSchemaVersion,
      retryCount,
      backoffMs,
      backoffIntervalMs,
      retryConfig,
    } = req.body ?? {};

    if (!label || typeof label !== "string" || label.trim() === "") {
      res.status(400).json({ error: "validation", message: "`label` is required" });
      return;
    }

    if (!url || typeof url !== "string" || !isValidUrl(url)) {
      res.status(400).json({ error: "validation", message: "`url` must be a valid HTTP/S URL" });
      return;
    }

    if (topics !== undefined) {
      if (!Array.isArray(topics) || topics.some((t) => !VALID_TOPICS.has(t))) {
        res.status(400).json({
          error: "validation",
          message: `\`topics\` must be an array of: ${[...VALID_TOPICS].join(", ")}`,
        });
        return;
      }
    }

    if (!hasValidSubtypeFilters(subtypeFilters)) {
      res.status(400).json({
        error: "validation",
        message: "`subtypeFilters` must map subscribed topics to arrays of non-empty subtype strings",
      });
      return;
    }
    const parsedSubtypeFilters = parseSubtypeFilters(subtypeFilters, topics);
    if (subtypeFilters != null && parsedSubtypeFilters === null) {
      res.status(400).json({
        error: "validation",
        message: "`subtypeFilters` may only include topics in `topics`",
      });
      return;
    }

    if (webhookSchemaVersion !== undefined && ![1, 2].includes(webhookSchemaVersion)) {
      res.status(400).json({
        error: "validation",
        message: "`webhookSchemaVersion` must be 1 or 2",
      });
      return;
    }

    try {
      const { subscription, plaintextSecret } = await createSubscription({
        label: label.trim(),
        url: url.trim(),
        topics: topics as EventTopic[] | undefined,
        subtypeFilters: parsedSubtypeFilters ?? undefined,
        ownerAddress: ownerAddress ?? undefined,
        webhookSchemaVersion,
        retryCount,
        backoffMs,
        backoffIntervalMs,
        retryConfig,
      });

      res.status(201).json({
        subscription,
        // Shown once — the caller must deliver this to their receiver securely.
        secret: plaintextSecret,
        _warning:
          "Store the secret immediately. It will not be shown again.",
      });
    } catch (err) {
      if (err instanceof AppError) {
        res.status(err.statusCode).json({ error: "validation", code: err.code, message: err.message });
        return;
      }
      const message = err instanceof Error ? err.message : "Failed to create subscription";
      res.status(500).json({ error: "server_error", message });
    }
  }
);

/**
 * @openapi
 * /api/webhooks/subscriptions/{id}/filters:
 *   patch:
 *     summary: Update event subtype filters
 *     description: >-
 *       Replaces the subscription's subtype allow-list per event topic.
 *       Send null to clear all filters. Changes apply to the next event.
 *     tags: [Webhooks]
 *     security:
 *       - bearerAuth: []
 *     parameters:
 *       - in: path
 *         name: id
 *         required: true
 *         schema: { type: string }
 *     requestBody:
 *       required: true
 *       content:
 *         application/json:
 *           schema:
 *             type: object
 *             required: [subtypeFilters]
 *             properties:
 *               subtypeFilters:
 *                 type: object
 *                 nullable: true
 *                 additionalProperties:
 *                   type: array
 *                   items: { type: string }
 *                 example: { repay: ["payment_recorded"] }
 *     responses:
 *       200:
 *         description: Updated subscription
 *       400:
 *         description: Invalid subtype filter or unsubscribed topic
 *       404:
 *         description: Subscription not found
 */

webhooksRouter.patch(
  "/subscriptions/:id/filters",
  requireAdmin,
  async (req: Request, res: Response): Promise<void> => {
    const { subtypeFilters } = req.body ?? {};
    if (subtypeFilters === undefined || !hasValidSubtypeFilters(subtypeFilters)) {
      res.status(400).json({
        error: "validation",
        message: "`subtypeFilters` must be null or map subscribed topics to arrays of non-empty subtype strings",
      });
      return;
    }

    try {
      const id = Array.isArray(req.params.id) ? req.params.id[0] : req.params.id;
      const existing = await getSubscription(id);
      if (!existing) {
        res.status(404).json({ error: "not_found", message: "Subscription not found" });
        return;
      }
      const filters = parseSubtypeFilters(subtypeFilters, existing.topics);
      if (subtypeFilters !== null && filters === null) {
        res.status(400).json({
          error: "validation",
          message: "`subtypeFilters` may only include topics in this subscription",
        });
        return;
      }
      const subscription = await updateSubscriptionSubtypeFilters(id, filters);
      res.json({ subscription });
    } catch (err) {
      const message = err instanceof Error ? err.message : "Failed to update subtype filters";
      res.status(500).json({ error: "server_error", message });
    }
  }
);

// ---------------------------------------------------------------------------
// GET /api/webhooks/subscriptions
// ---------------------------------------------------------------------------

/**
 * @openapi
 * /api/webhooks/subscriptions:
 *   get:
 *     summary: List webhook subscriptions
 *     tags: [Webhooks]
 *     security:
 *       - bearerAuth: []
 *     parameters:
 *       - in: query
 *         name: ownerAddress
 *         schema: { type: string }
 *         description: Filter by owner wallet address
 *     responses:
 *       200:
 *         description: Array of subscription objects (secrets omitted)
 */
webhooksRouter.get(
  "/subscriptions",
  requireAdmin,
  async (req: Request, res: Response): Promise<void> => {
    try {
      const ownerAddress = req.query.ownerAddress as string | undefined;
      const subscriptions = await listSubscriptions(ownerAddress);
      res.json({ subscriptions });
    } catch (err) {
      const message = err instanceof Error ? err.message : "Failed to list subscriptions";
      res.status(500).json({ error: "server_error", message });
    }
  }
);

// ---------------------------------------------------------------------------
// GET /api/webhooks/subscriptions/:id
// ---------------------------------------------------------------------------

/**
 * @openapi
 * /api/webhooks/subscriptions/{id}:
 *   get:
 *     summary: Get a single webhook subscription
 *     tags: [Webhooks]
 *     security:
 *       - bearerAuth: []
 *     parameters:
 *       - in: path
 *         name: id
 *         required: true
 *         schema: { type: string }
 *     responses:
 *       200:
 *         description: Subscription object (secret omitted)
 *       404:
 *         description: Not found
 */
webhooksRouter.get(
  "/subscriptions/:id",
  requireAdmin,
  async (req: Request, res: Response): Promise<void> => {
    try {
      const id = Array.isArray(req.params.id) ? req.params.id[0] : req.params.id;
      const sub = await getSubscription(id);
      if (!sub) {
        res.status(404).json({ error: "not_found", message: "Subscription not found" });
        return;
      }
      res.json({ subscription: sub });
    } catch (err) {
      const message = err instanceof Error ? err.message : "Failed to fetch subscription";
      res.status(500).json({ error: "server_error", message });
    }
  }
);

// ---------------------------------------------------------------------------
// PATCH /api/webhooks/subscriptions/:id/status
// ---------------------------------------------------------------------------

/**
 * @openapi
 * /api/webhooks/subscriptions/{id}/status:
 *   patch:
 *     summary: Update subscription status
 *     description: Pause, revoke, or reactivate a subscription.
 *     tags: [Webhooks]
 *     security:
 *       - bearerAuth: []
 *     parameters:
 *       - in: path
 *         name: id
 *         required: true
 *         schema: { type: string }
 *     requestBody:
 *       required: true
 *       content:
 *         application/json:
 *           schema:
 *             type: object
 *             required: [status]
 *             properties:
 *               status: { type: string, enum: [active, paused, revoked] }
 *     responses:
 *       200:
 *         description: Updated subscription
 *       400:
 *         description: Invalid status value
 *       404:
 *         description: Not found
 */
webhooksRouter.patch(
  "/subscriptions/:id/status",
  requireAdmin,
  async (req: Request, res: Response): Promise<void> => {
    const { status } = req.body ?? {};

    if (!status || !VALID_STATUSES.has(status)) {
      res.status(400).json({
        error: "validation",
        message: `\`status\` must be one of: ${[...VALID_STATUSES].join(", ")}`,
      });
      return;
    }

    try {
      const id = Array.isArray(req.params.id) ? req.params.id[0] : req.params.id;
      const existing = await getSubscription(id);
      if (!existing) {
        res.status(404).json({ error: "not_found", message: "Subscription not found" });
        return;
      }

      const updated = await updateSubscriptionStatus(id, status as "active" | "paused" | "revoked");
      res.json({ subscription: updated });
    } catch (err) {
      const message = err instanceof Error ? err.message : "Failed to update status";
      res.status(500).json({ error: "server_error", message });
    }
  }
);

// ---------------------------------------------------------------------------
// POST /api/webhooks/subscriptions/:id/rotate
// ---------------------------------------------------------------------------

/**
 * @openapi
 * /api/webhooks/subscriptions/{id}/rotate:
 *   post:
 *     summary: Rotate the HMAC secret for a subscription
 *     description: >
 *       Generates a new 32-byte random secret and promotes it to primary.
 *       The prior secret is kept as a secondary key for a 7-day grace period
 *       so deliveries verified against it don't break mid-rotation, then it
 *       is pruned automatically. The response includes the new plaintext
 *       secret **once** — update your receiver promptly.
 *     tags: [Webhooks]
 *     security:
 *       - bearerAuth: []
 *     parameters:
 *       - in: path
 *         name: id
 *         required: true
 *         schema: { type: string }
 *     responses:
 *       200:
 *         description: New secret (shown once)
 *       404:
 *         description: Not found
 */
webhooksRouter.post(
  "/subscriptions/:id/rotate",
  requireAdmin,
  async (req: Request, res: Response): Promise<void> => {
    try {
      const id = Array.isArray(req.params.id) ? req.params.id[0] : req.params.id;
      const existing = await getSubscription(id);
      if (!existing) {
        res.status(404).json({ error: "not_found", message: "Subscription not found" });
        return;
      }

      const { plaintextSecret } = await rotateSecret(id);
      res.json({
        secret: plaintextSecret,
        _warning:
          "Update your receiver with the new secret. The previous secret keeps validating for a 7-day grace period, then is pruned.",
      });
    } catch (err) {
      const message = err instanceof Error ? err.message : "Failed to rotate secret";
      res.status(500).json({ error: "server_error", message });
    }
  }
);

// ---------------------------------------------------------------------------
// POST /api/webhooks/subscriptions/:id/rotate/confirm
// ---------------------------------------------------------------------------

/**
 * @openapi
 * /api/webhooks/subscriptions/{id}/rotate/confirm:
 *   post:
 *     summary: Confirm cutover to the new secret, expiring the old one immediately
 *     description: >
 *       Once the subscriber has updated their receiver and verified the new
 *       secret, this ends the rotation grace period early — the previous
 *       secret stops being accepted right away instead of after 7 days.
 *       Safe to call speculatively: returns confirmed:false if there is no
 *       rotation awaiting cutover.
 *     tags: [Webhooks]
 *     security:
 *       - bearerAuth: []
 *     parameters:
 *       - in: path
 *         name: id
 *         required: true
 *         schema: { type: string }
 *     responses:
 *       200:
 *         description: Cutover confirmed or nothing to confirm
 *       404:
 *         description: Not found
 */
webhooksRouter.post(
  "/subscriptions/:id/rotate/confirm",
  requireAdmin,
  async (req: Request, res: Response): Promise<void> => {
    try {
      const id = Array.isArray(req.params.id) ? req.params.id[0] : req.params.id;
      const existing = await getSubscription(id);
      if (!existing) {
        res.status(404).json({ error: "not_found", message: "Subscription not found" });
        return;
      }

      const { confirmed } = await confirmSecretRotation(id);
      if (!confirmed) {
        res.status(409).json({
          error: "no_rotation_in_progress",
          message: "This subscription has no rotation awaiting cutover confirmation.",
        });
        return;
      }

      res.json({
        confirmed: true,
        message: "Cutover confirmed — the previous secret has been invalidated immediately.",
      });
    } catch (err) {
      const message = err instanceof Error ? err.message : "Failed to confirm rotation";
      res.status(500).json({ error: "server_error", message });
    }
  }
);

// ---------------------------------------------------------------------------
// GET /api/webhooks/subscriptions/:id/deliveries
// ---------------------------------------------------------------------------

/**
 * @openapi
 * /api/webhooks/subscriptions/{id}/deliveries:
 *   get:
 *     summary: List delivery attempts for a subscription
 *     tags: [Webhooks]
 *     security:
 *       - bearerAuth: []
 *     parameters:
 *       - in: path
 *         name: id
 *         required: true
 *         schema: { type: string }
 *       - in: query
 *         name: page
 *         schema: { type: integer, default: 1 }
 *       - in: query
 *         name: limit
 *         schema: { type: integer, default: 20, maximum: 100 }
 *       - in: query
 *         name: success
 *         schema: { type: boolean }
 *         description: Filter by outcome (true = successful only, false = failed only)
 *     responses:
 *       200:
 *         description: Paginated delivery history
 *       404:
 *         description: Subscription not found
 */
webhooksRouter.get(
  "/subscriptions/:id/deliveries",
  requireAdmin,
  async (req: Request, res: Response): Promise<void> => {
    try {
      const id = Array.isArray(req.params.id) ? req.params.id[0] : req.params.id;
      const existing = await getSubscription(id);
      if (!existing) {
        res.status(404).json({ error: "not_found", message: "Subscription not found" });
        return;
      }

      const page = Math.max(1, parseInt(req.query.page as string) || 1);
      const limit = Math.min(100, Math.max(1, parseInt(req.query.limit as string) || 20));
      const skip = (page - 1) * limit;

      const subscriptionId = Array.isArray(req.params.id) ? req.params.id[0] : req.params.id;
      const where: Record<string, unknown> = { subscriptionId };
      if (req.query.success !== undefined) {
        where.success = req.query.success === "true";
      }

      const [deliveries, total] = await Promise.all([
        prisma.webhookDelivery.findMany({
          where,
          orderBy: { createdAt: "desc" },
          skip,
          take: limit,
          // Omit the raw payload from list view to keep responses compact.
          select: {
            id: true,
            topic: true,
            statusCode: true,
            responseBody: true,
            error: true,
            success: true,
            attempt: true,
            nextRetryAt: true,
            createdAt: true,
          },
        }),
        prisma.webhookDelivery.count({ where }),
      ]);

      res.json({
        deliveries,
        pagination: {
          page,
          limit,
          total,
          totalPages: Math.ceil(total / limit),
          hasNextPage: page < Math.ceil(total / limit),
          hasPrevPage: page > 1,
        },
      });
    } catch (err) {
      const message = err instanceof Error ? err.message : "Failed to list deliveries";
      res.status(500).json({ error: "server_error", message });
    }
  }
);

// ---------------------------------------------------------------------------
// POST /api/webhooks/subscriptions/:id/replay-window  (subscriber-authenticated)
// ---------------------------------------------------------------------------

/**
 * @openapi
 * /api/webhooks/subscriptions/{id}/replay-window:
 *   post:
 *     summary: Replay events for a bounded time window
 *     description: >
 *       A subscriber requests re-delivery of all events in a chosen window
 *       (max 24 h). Each event is re-queued through the existing delivery
 *       queue — replays cannot starve live traffic. Re-delivered events carry
 *       the original event ID (`replayOf`) so the subscriber can deduplicate.
 *       Rate-limited to 5 requests per subscription per hour.
 *     tags: [Webhooks]
 *     security:
 *       - bearerAuth: []
 *     parameters:
 *       - in: path
 *         name: id
 *         required: true
 *         schema: { type: string }
 *     requestBody:
 *       required: true
 *       content:
 *         application/json:
 *           schema:
 *             type: object
 *             required: [from, to]
 *             properties:
 *               from:   { type: string, format: date-time }
 *               to:     { type: string, format: date-time }
 *               topics: { type: array, items: { type: string } }
 *     responses:
 *       200:
 *         description: Replay queued successfully
 *       400:
 *         description: Invalid window or topics
 *       403:
 *         description: Subscription does not belong to authenticated user
 *       429:
 *         description: Rate limit exceeded
 */
webhooksRouter.post(
  "/subscriptions/:id/replay-window",
  authMiddleware,
  async (req: AuthenticatedRequest, res: Response): Promise<void> => {
    const subscriptionId = Array.isArray(req.params.id) ? req.params.id[0] : req.params.id;
    const { from, to, topics } = req.body ?? {};

    if (!from || !to) {
      res.status(400).json({ error: "validation", message: "`from` and `to` are required ISO-8601 timestamps" });
      return;
    }

    const fromDate = new Date(from as string);
    const toDate = new Date(to as string);

    if (isNaN(fromDate.getTime()) || isNaN(toDate.getTime())) {
      res.status(400).json({ error: "validation", message: "`from` and `to` must be valid ISO-8601 timestamps" });
      return;
    }

    if (topics !== undefined) {
      if (!Array.isArray(topics) || topics.some((t) => !VALID_TOPICS.has(t))) {
        res.status(400).json({
          error: "validation",
          message: `\`topics\` must be an array of: ${[...VALID_TOPICS].join(", ")}`,
        });
        return;
      }
    }

    // Scope check: the subscription must belong to the authenticated user
    try {
      const sub = await prisma.webhookSubscription.findUnique({
        where: { id: subscriptionId },
        select: { ownerAddress: true, status: true },
      });

      if (!sub) {
        res.status(404).json({ error: "not_found", message: "Subscription not found" });
        return;
      }

      if (sub.ownerAddress && sub.ownerAddress !== req.user?.walletAddress) {
        res.status(403).json({ error: "forbidden", message: "You can only replay your own subscription's events" });
        return;
      }

      const result = await replayEventWindow({
        subscriptionId,
        from: fromDate,
        to: toDate,
        topics: topics as EventTopic[] | undefined,
        requestorAddress: req.user?.walletAddress,
      });

      res.json({ ...result, maxWindowHours: MAX_REPLAY_WINDOW_MS / 3_600_000 });
    } catch (err) {
      const message = err instanceof Error ? err.message : "Replay failed";
      const status = message.includes("rate limit") ? 429
        : message.includes("cannot exceed") || message.includes("must be after") ? 400
        : 500;
      res.status(status).json({ error: "replay_error", message });
    }
  }
);

// ---------------------------------------------------------------------------
// POST /api/webhooks/deliveries/:deliveryId/replay
// ---------------------------------------------------------------------------

/**
 * @openapi
 * /api/webhooks/deliveries/{deliveryId}/replay:
 *   post:
 *     summary: Manually replay a delivery attempt
 *     description: >
 *       Re-sends the original payload to the subscription's URL with a fresh
 *       timestamp and signature. Creates a new WebhookDelivery row.
 *     tags: [Webhooks]
 *     security:
 *       - bearerAuth: []
 *     parameters:
 *       - in: path
 *         name: deliveryId
 *         required: true
 *         schema: { type: string }
 *     responses:
 *       200:
 *         description: Replay result
 *       404:
 *         description: Original delivery not found
 *       400:
 *         description: Subscription is revoked
 */
webhooksRouter.post(
  "/deliveries/:deliveryId/replay",
  requireAdmin,
  async (req: Request, res: Response): Promise<void> => {
    try {
      const rawDeliveryId = req.params.deliveryId;
      const deliveryId = Array.isArray(rawDeliveryId) ? rawDeliveryId[0] : rawDeliveryId;
      const result = await replayDelivery(deliveryId);
      res.json({ result });
    } catch (err) {
      const message = err instanceof Error ? err.message : "Replay failed";
      const status = message.includes("not found")
        ? 404
        : message.includes("revoked")
          ? 400
          : 500;
      res.status(status).json({ error: "replay_error", message });
    }
  }
);

// ---------------------------------------------------------------------------
// POST /api/webhooks/verify  (public — no auth required)
// ---------------------------------------------------------------------------

/**
 * @openapi
 * /api/webhooks/verify:
 *   post:
 *     summary: Verify a webhook signature
 *     description: >
 *       Public helper endpoint. Receivers can POST their raw request body,
 *       timestamp, and signature here to confirm the signature is valid.
 *       Provide either `secret` directly, or `subscriptionId` to verify
 *       against that subscription's stored keys — which checks the current
 *       primary key *and*, during the post-rotation grace period, the
 *       previous key, so verification doesn't break mid-rotation.
 *       This endpoint does NOT require authentication.
 *     tags: [Webhooks]
 *     requestBody:
 *       required: true
 *       content:
 *         application/json:
 *           schema:
 *             type: object
 *             required: [timestamp, rawBody, signature]
 *             properties:
 *               secret:         { type: string, description: "Shared HMAC secret (mutually exclusive with subscriptionId)" }
 *               subscriptionId: { type: string, description: "Verify against a subscription's primary + previous keys" }
 *               timestamp: { type: string, description: "Value of X-Webhook-Timestamp header" }
 *               rawBody:   { type: string, description: "Raw (unparsed) JSON body string" }
 *               signature: { type: string, description: "Value of X-Webhook-Signature header (sha256=...)" }
 *     responses:
 *       200:
 *         description: Verification result
 *       400:
 *         description: Validation error
 */
webhooksRouter.post(
  "/verify",
  async (req: Request, res: Response): Promise<void> => {
    const { secret, subscriptionId, timestamp, rawBody, signature } = req.body ?? {};

    if (
      typeof timestamp !== "string" ||
      typeof rawBody !== "string" ||
      typeof signature !== "string" ||
      (secret === undefined && subscriptionId === undefined)
    ) {
      res.status(400).json({
        error: "validation",
        message:
          "Provide timestamp (string), rawBody (string), signature (string), and either secret (string) or subscriptionId (string)",
      });
      return;
    }

    if (subscriptionId !== undefined) {
      if (typeof subscriptionId !== "string") {
        res.status(400).json({ error: "validation", message: "`subscriptionId` must be a string" });
        return;
      }
      const valid = await verifySubscriptionSignature(subscriptionId, timestamp, rawBody, signature);
      res.json({
        valid,
        message: valid
          ? "Signature is valid."
          : "Signature is invalid, the timestamp is outside the 5-minute tolerance window, or no active key on this subscription matches.",
      });
      return;
    }

    if (typeof secret !== "string") {
      res.status(400).json({ error: "validation", message: "`secret` must be a string" });
      return;
    }

    const result = verifyWebhookSignature({ secret, timestamp, rawBody, signature });
    res.json({
      valid: result.valid,
      ...(result.reason ? { reason: result.reason } : {}),
      toleranceMs: result.toleranceMs,
      message: result.valid
        ? "Signature is valid."
        : `Signature verification failed (${result.reason}). The timestamp must be within ${Math.round(
            result.toleranceMs / 1000
          )} seconds of the receiver's clock.`,
    });
  }
);

// ---------------------------------------------------------------------------
// Platform & per-subscription retry backoff configuration (issue #1198)
// ---------------------------------------------------------------------------

webhooksRouter.get(
  "/retry-policy",
  requireAdmin,
  (_req: Request, res: Response): void => {
    res.json({ limits: getWebhookRetryPlatformLimits() });
  }
);

webhooksRouter.put(
  "/retry-policy",
  requireAdmin,
  (req: Request, res: Response): void => {
    try {
      const limits = setWebhookRetryPlatformLimits(req.body ?? {});
      res.json({ limits });
    } catch (err) {
      if (err instanceof AppError) {
        res.status(err.statusCode).json({ error: "validation", code: err.code, message: err.message });
        return;
      }
      const message = err instanceof Error ? err.message : "Failed to update retry limits";
      res.status(500).json({ error: "server_error", message });
    }
  }
);

webhooksRouter.put(
  "/subscriptions/:id/retry-policy",
  authMiddleware,
  async (req: AuthenticatedRequest, res: Response): Promise<void> => {
    const id = Array.isArray(req.params.id) ? req.params.id[0] : req.params.id;
    try {
      const existing = await getSubscription(id);
      if (!existing) {
        res.status(404).json({ error: "not_found", code: "NOT_FOUND", message: "Subscription not found" });
        return;
      }

      const isAdmin = isAdminRequest(req);
      const isOwner =
        Boolean(existing.ownerAddress) &&
        Boolean(req.user?.walletAddress) &&
        existing.ownerAddress === req.user?.walletAddress;
      if (!isAdmin && !isOwner) {
        res.status(403).json({
          error: "forbidden",
          code: "FORBIDDEN",
          message: "Only an administrator or the subscription owner may configure retry behavior.",
        });
        return;
      }

      const retryPolicy = setSubscriptionRetryConfig(id, req.body ?? {});
      res.json({
        subscriptionId: id,
        retryPolicy,
        scheduleMs: computeRetryScheduleMs(retryPolicy),
        limits: getWebhookRetryPlatformLimits(),
      });
    } catch (err) {
      if (err instanceof AppError) {
        res.status(err.statusCode).json({ error: "validation", code: err.code, message: err.message });
        return;
      }
      const message = err instanceof Error ? err.message : "Failed to update subscription retry policy";
      res.status(500).json({ error: "server_error", message });
    }
  }
);

webhooksRouter.delete(
  "/subscriptions/:id/retry-policy",
  authMiddleware,
  async (req: AuthenticatedRequest, res: Response): Promise<void> => {
    const id = Array.isArray(req.params.id) ? req.params.id[0] : req.params.id;
    try {
      const existing = await getSubscription(id);
      if (!existing) {
        res.status(404).json({ error: "not_found", code: "NOT_FOUND", message: "Subscription not found" });
        return;
      }

      const isAdmin = isAdminRequest(req);
      const isOwner =
        Boolean(existing.ownerAddress) &&
        Boolean(req.user?.walletAddress) &&
        existing.ownerAddress === req.user?.walletAddress;
      if (!isAdmin && !isOwner) {
        res.status(403).json({
          error: "forbidden",
          code: "FORBIDDEN",
          message: "Only an administrator or the subscription owner may reset retry behavior.",
        });
        return;
      }

      const retryPolicy = clearSubscriptionRetryConfig(id);
      res.json({
        subscriptionId: id,
        retryPolicy,
        scheduleMs: computeRetryScheduleMs(retryPolicy),
        limits: getWebhookRetryPlatformLimits(),
      });
    } catch (err) {
      const message = err instanceof Error ? err.message : "Failed to reset subscription retry policy";
      res.status(500).json({ error: "server_error", message });
    }
  }
);
