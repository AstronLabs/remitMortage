// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { Router } from "express";
import { requireAdmin, type AuthenticatedRequest } from "../middleware/auth.js";
import { prisma } from "../services/db.js";
import { getAccessibilityPreferenceForApplicant } from "../services/accessibilityPreference.js";
import { idempotencyMiddleware } from "../middleware/idempotency.js";
import { streamApplicantFilePdf } from "../services/applicantFilePdf.js";
import { logAudit } from "../services/audit.js";

// Prisma excludes relations from every default applicant projection.
export const applicantNotesRouter = Router();
applicantNotesRouter.use(requireAdmin);

applicantNotesRouter.get("/:id/notes", async (req, res, next) => {
  try {
    res.json(await prisma.applicantNote.findMany({
      where: { applicantId: req.params.id },
      orderBy: { createdAt: "desc" },
    }));
  } catch (error) { next(error); }
});

// Staff view of the applicant's accessibility preference (issue #1202).
applicantNotesRouter.get("/:id/accessibility-preference", async (req, res, next) => {
  try {
    const accessibilityPreference = await getAccessibilityPreferenceForApplicant(String(req.params.id));
    if (accessibilityPreference === undefined) {
      res.status(404).json({ error: "applicant_not_found" });
      return;
    }
    res.json({ applicantId: req.params.id, accessibilityPreference });
  } catch (error) { next(error); }
});

// Sensitive export: the full applicant file as a PDF, watermarked on every
// page with the requesting admin and time (issue #1182).
applicantNotesRouter.get("/:id/file.pdf", async (req: AuthenticatedRequest, res, next) => {
  const adminId = req.user?.walletAddress;
  if (!adminId) {
    res.status(403).json({ error: "staff_session_required" });
    return;
  }
  try {
    const applicant = await prisma.applicant.findFirst({
      where: { id: String(req.params.id), deletedAt: null },
      select: {
        id: true,
        stellarAddress: true,
        verificationStatus: true,
        creditScore: true,
        loanApplications: {
          where: { deletedAt: null },
          orderBy: { createdAt: "desc" },
          select: { id: true, principal: true, status: true, createdAt: true },
        },
      },
    });
    if (!applicant) {
      res.status(404).json({ error: "applicant_not_found" });
      return;
    }
    const exportedAt = new Date();
    await logAudit({
      action: "APPLICANT_FILE_EXPORTED",
      actorAddress: adminId,
      ipAddress: req.ip,
      metadata: { applicantId: applicant.id, exportedAt: exportedAt.toISOString() },
    });
    res.setHeader("Content-Type", "application/pdf");
    res.setHeader("Content-Disposition", `attachment; filename="applicant-file-${applicant.id}.pdf"`);
    streamApplicantFilePdf(applicant, { adminId, exportedAt }, res);
  } catch (error) { next(error); }
});

applicantNotesRouter.post("/:id/notes", idempotencyMiddleware, async (req: AuthenticatedRequest, res, next) => {
  const author = req.user?.walletAddress;
  if (req.adminAuth?.via !== "session" || !author) {
    res.status(403).json({ error: "staff_session_required" });
    return;
  }
  const body = req.body?.body;
  if (typeof body !== "string" || !body.trim() || body.length > 4000) {
    res.status(400).json({ error: "invalid_note" });
    return;
  }
  try {
    res.status(201).json(await prisma.applicantNote.create({
      data: { applicantId: String(req.params.id), author, body: body.trim() },
    }));
  } catch (error) { next(error); }
});
