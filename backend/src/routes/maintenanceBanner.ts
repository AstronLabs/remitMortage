// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { Router, type Response } from "express";
import { requireAdmin, type AuthenticatedRequest } from "../middleware/auth.js";
import {
  cancelBanner,
  editBanner,
  getActiveBanner,
  listBanners,
  MaintenanceBannerError,
  scheduleBanner,
} from "../services/maintenanceBanner.js";
import { logAudit } from "../services/audit.js";
import logger from "../utils/logger.js";

/** Admin scheduling of maintenance banners (issue #1178). */
export const maintenanceBannerAdminRouter = Router();

/** Public read of the banner currently in its window (issue #1178). */
export const maintenanceBannerPublicRouter = Router();

const STATUS_BY_CODE = { invalid_input: 400, not_found: 404, not_upcoming: 409 } as const;

function fail(res: Response, error: unknown) {
  if (error instanceof MaintenanceBannerError) {
    return res.status(STATUS_BY_CODE[error.code]).json({ error: error.code, message: error.message });
  }
  logger.error("Maintenance banner error", { error });
  return res.status(500).json({ error: "maintenance_banner_failed" });
}

/**
 * @openapi
 * /api/maintenance-banner:
 *   get:
 *     summary: The maintenance banner currently inside its scheduled window
 *     tags: [Status]
 *     responses:
 *       200:
 *         description: The active banner, or `{ banner: null }` when none is showing.
 */
maintenanceBannerPublicRouter.get("/", async (_req, res: Response) => {
  try {
    res.json({ banner: await getActiveBanner() });
  } catch (error) {
    fail(res, error);
  }
});

/**
 * @openapi
 * /api/admin/maintenance-banners:
 *   get:
 *     summary: List scheduled and active maintenance banners
 *     tags: [Admin]
 *   post:
 *     summary: Schedule a maintenance banner
 *     tags: [Admin]
 *     requestBody:
 *       required: true
 *       content:
 *         application/json:
 *           schema:
 *             type: object
 *             required: [message, startsAt, endsAt]
 *             properties:
 *               message: { type: string, maxLength: 500 }
 *               startsAt: { type: string, format: date-time }
 *               endsAt: { type: string, format: date-time }
 *     responses:
 *       201:
 *         description: The scheduled banner.
 *       400:
 *         description: Invalid message or window.
 */
maintenanceBannerAdminRouter.get(
  "/maintenance-banners",
  requireAdmin,
  async (_req: AuthenticatedRequest, res: Response) => {
    try {
      res.json({ banners: await listBanners() });
    } catch (error) {
      fail(res, error);
    }
  }
);

maintenanceBannerAdminRouter.post(
  "/maintenance-banners",
  requireAdmin,
  async (req: AuthenticatedRequest, res: Response) => {
    try {
      const banner = await scheduleBanner(req.body ?? {}, req.user?.walletAddress ?? "admin");
      await logAudit({
        action: "MAINTENANCE_BANNER_SCHEDULED",
        actorAddress: req.user?.walletAddress,
        ipAddress: req.ip,
        metadata: { bannerId: banner.id, startsAt: banner.startsAt, endsAt: banner.endsAt },
      });
      return res.status(201).json(banner);
    } catch (error) {
      return fail(res, error);
    }
  }
);

/**
 * @openapi
 * /api/admin/maintenance-banners/{id}:
 *   patch:
 *     summary: Edit a still-upcoming maintenance banner
 *     tags: [Admin]
 *     responses:
 *       200:
 *         description: The updated banner.
 *       409:
 *         description: The banner already started, ended or was cancelled.
 *   delete:
 *     summary: Cancel a still-upcoming maintenance banner
 *     tags: [Admin]
 *     responses:
 *       200:
 *         description: The cancelled banner.
 *       409:
 *         description: The banner already started, ended or was cancelled.
 */
maintenanceBannerAdminRouter.patch(
  "/maintenance-banners/:id",
  requireAdmin,
  async (req: AuthenticatedRequest, res: Response) => {
    try {
      const banner = await editBanner(String(req.params.id), req.body ?? {});
      await logAudit({
        action: "MAINTENANCE_BANNER_EDITED",
        actorAddress: req.user?.walletAddress,
        ipAddress: req.ip,
        metadata: { bannerId: banner.id, startsAt: banner.startsAt, endsAt: banner.endsAt },
      });
      return res.json(banner);
    } catch (error) {
      return fail(res, error);
    }
  }
);

maintenanceBannerAdminRouter.delete(
  "/maintenance-banners/:id",
  requireAdmin,
  async (req: AuthenticatedRequest, res: Response) => {
    try {
      const banner = await cancelBanner(String(req.params.id));
      await logAudit({
        action: "MAINTENANCE_BANNER_CANCELLED",
        actorAddress: req.user?.walletAddress,
        ipAddress: req.ip,
        metadata: { bannerId: banner.id },
      });
      return res.json(banner);
    } catch (error) {
      return fail(res, error);
    }
  }
);
