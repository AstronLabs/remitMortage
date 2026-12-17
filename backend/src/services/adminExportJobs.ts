// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Status tracking for long-running admin exports (issue #1199).
 *
 * An export that runs in the background records a job row when it is
 * requested and moves it through QUEUED -> RUNNING -> COMPLETE | FAILED,
 * reporting row progress while it runs when it knows the total. The
 * requesting admin polls the job instead of waiting for an email. Reads are
 * always scoped to the requesting admin.
 */

import { prisma } from "./db.js";
import logger from "../utils/logger.js";

export const EXPORT_JOB_STATUSES = ["QUEUED", "RUNNING", "COMPLETE", "FAILED"] as const;
export type ExportJobStatus = (typeof EXPORT_JOB_STATUSES)[number];

interface ExportJobRow {
  id: string;
  requestedBy: string;
  kind: string;
  status: string;
  processedRows: number | null;
  totalRows: number | null;
  error: string | null;
  createdAt: Date;
  startedAt: Date | null;
  completedAt: Date | null;
}

export interface ExportJobView {
  id: string;
  kind: string;
  status: ExportJobStatus;
  /** Present while running when the job reports progress. */
  progress: { processedRows: number; totalRows: number | null; percent: number | null } | null;
  error: string | null;
  createdAt: string;
  startedAt: string | null;
  completedAt: string | null;
}

export function toExportJobView(row: ExportJobRow): ExportJobView {
  const status = (EXPORT_JOB_STATUSES as readonly string[]).includes(row.status)
    ? (row.status as ExportJobStatus)
    : "FAILED";
  const progress =
    status === "RUNNING" && row.processedRows !== null
      ? {
          processedRows: row.processedRows,
          totalRows: row.totalRows,
          percent:
            row.totalRows && row.totalRows > 0
              ? Math.min(100, Math.floor((row.processedRows / row.totalRows) * 100))
              : null,
        }
      : null;
  return {
    id: row.id,
    kind: row.kind,
    status,
    progress,
    error: status === "FAILED" ? row.error : null,
    createdAt: row.createdAt.toISOString(),
    startedAt: row.startedAt?.toISOString() ?? null,
    completedAt: row.completedAt?.toISOString() ?? null,
  };
}

export async function createAdminExportJob(requestedBy: string, kind: string): Promise<ExportJobRow> {
  return prisma.adminExportJob.create({ data: { requestedBy, kind, status: "QUEUED" } });
}

export async function startAdminExportJob(id: string, totalRows?: number): Promise<void> {
  await prisma.adminExportJob.update({
    where: { id },
    data: { status: "RUNNING", startedAt: new Date(), processedRows: 0, totalRows: totalRows ?? null },
  });
}

export async function reportAdminExportProgress(
  id: string,
  processedRows: number,
  totalRows?: number
): Promise<void> {
  await prisma.adminExportJob.update({
    where: { id },
    data: { processedRows, ...(totalRows !== undefined ? { totalRows } : {}) },
  });
}

export async function completeAdminExportJob(id: string): Promise<void> {
  await prisma.adminExportJob.update({
    where: { id },
    data: { status: "COMPLETE", completedAt: new Date() },
  });
}

export async function failAdminExportJob(id: string, error: string): Promise<void> {
  await prisma.adminExportJob.update({
    where: { id },
    data: { status: "FAILED", completedAt: new Date(), error: error.slice(0, 500) },
  });
}

/**
 * Records a job for `task` and runs it in the background. The task reports
 * progress through the callback it receives; a thrown error marks the job
 * FAILED. Returns the queued job straight away.
 */
export async function runAdminExportJob(
  requestedBy: string,
  kind: string,
  task: (reportProgress: (processedRows: number, totalRows?: number) => Promise<void>) => Promise<void>
): Promise<ExportJobRow> {
  const job = await createAdminExportJob(requestedBy, kind);
  void (async () => {
    try {
      await startAdminExportJob(job.id);
      await task((processedRows, totalRows) => reportAdminExportProgress(job.id, processedRows, totalRows));
      await completeAdminExportJob(job.id);
    } catch (error) {
      logger.error("Admin export job failed", { jobId: job.id, kind, error });
      await failAdminExportJob(job.id, error instanceof Error ? error.message : "Export failed").catch(() => {});
    }
  })();
  return job;
}

export async function listOwnAdminExportJobs(requestedBy: string, limit = 50): Promise<ExportJobView[]> {
  const rows = await prisma.adminExportJob.findMany({
    where: { requestedBy },
    orderBy: [{ createdAt: "desc" }, { id: "desc" }],
    take: limit,
  });
  return rows.map(toExportJobView);
}

/** The job's status, or null when it does not exist or another admin requested it. */
export async function getOwnAdminExportJob(id: string, requestedBy: string): Promise<ExportJobView | null> {
  const row = await prisma.adminExportJob.findFirst({ where: { id, requestedBy } });
  return row ? toExportJobView(row) : null;
}
