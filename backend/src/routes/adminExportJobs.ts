// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { Router, type Response } from "express";
import { requireAdmin, type AuthenticatedRequest } from "../middleware/auth.js";
import { getOwnAdminExportJob, listOwnAdminExportJobs } from "../services/adminExportJobs.js";
import logger from "../utils/logger.js";

/**
 * Status of the calling admin's own export requests (issue #1199). Another
 * admin's job answers 404, the same as a job that does not exist.
 */
export const adminExportJobsRouter = Router();

function requester(req: AuthenticatedRequest, res: Response): string | null {
  const wallet = req.user?.walletAddress;
  if (!wallet) {
    res.status(403).json({ error: "admin_wallet_required" });
    return null;
  }
  return wallet;
}

/**
 * @openapi
 * /api/admin/export-jobs:
 *   get:
 *     summary: List the calling admin's export jobs, newest first
 *     tags: [Admin]
 *     responses:
 *       200:
 *         description: "`{ jobs }` with status QUEUED, RUNNING, COMPLETE or FAILED and progress while running."
 */
adminExportJobsRouter.get("/export-jobs", requireAdmin, async (req: AuthenticatedRequest, res: Response) => {
  const wallet = requester(req, res);
  if (!wallet) return;
  try {
    return res.json({ jobs: await listOwnAdminExportJobs(wallet) });
  } catch (error) {
    logger.error("List export jobs error", { error });
    return res.status(500).json({ error: "failed_to_list_export_jobs" });
  }
});

/**
 * @openapi
 * /api/admin/export-jobs/{id}:
 *   get:
 *     summary: Current status of one of the calling admin's export jobs
 *     tags: [Admin]
 *     parameters:
 *       - in: path
 *         name: id
 *         required: true
 *         schema: { type: string }
 *     responses:
 *       200:
 *         description: The job status.
 *       404:
 *         description: No such job for this admin.
 */
adminExportJobsRouter.get("/export-jobs/:id", requireAdmin, async (req: AuthenticatedRequest, res: Response) => {
  const wallet = requester(req, res);
  if (!wallet) return;
  try {
    const job = await getOwnAdminExportJob(String(req.params.id), wallet);
    if (!job) return res.status(404).json({ error: "export_job_not_found" });
    return res.json(job);
  } catch (error) {
    logger.error("Export job status error", { error });
    return res.status(500).json({ error: "failed_to_load_export_job" });
  }
});
