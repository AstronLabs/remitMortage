// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Status of an admin's own long-running exports (issue #1199).
 */

import express from "express";
import request from "supertest";

type Row = {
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
};
const mockJobs: Row[] = [];

jest.mock("../services/db.js", () => ({
  prisma: {
    adminExportJob: {
      create: jest.fn(async ({ data }: any) => {
        const row = {
          id: `job-${mockJobs.length + 1}`,
          processedRows: null,
          totalRows: null,
          error: null,
          createdAt: new Date(Date.now() + mockJobs.length),
          startedAt: null,
          completedAt: null,
          ...data,
        };
        mockJobs.push(row);
        return row;
      }),
      update: jest.fn(async ({ where, data }: any) => {
        const row = mockJobs.find((j) => j.id === where.id)!;
        Object.assign(row, data);
        return row;
      }),
      findMany: jest.fn(async ({ where }: any) =>
        mockJobs.filter((j) => j.requestedBy === where.requestedBy).reverse()
      ),
      findFirst: jest.fn(
        async ({ where }: any) => mockJobs.find((j) => j.id === where.id && j.requestedBy === where.requestedBy) ?? null
      ),
    },
  },
}));

jest.mock("../middleware/auth.js", () => ({
  requireAdmin: (req: any, res: any, next: () => void) => {
    const wallet = req.headers["x-admin"];
    if (!wallet) return res.sendStatus(403);
    req.user = { walletAddress: wallet, network: "stellar" };
    next();
  },
}));

import { adminExportJobsRouter } from "../routes/adminExportJobs.js";
import {
  completeAdminExportJob,
  createAdminExportJob,
  failAdminExportJob,
  reportAdminExportProgress,
  runAdminExportJob,
  startAdminExportJob,
} from "../services/adminExportJobs.js";

const app = express();
app.use("/api/admin", adminExportJobsRouter);

const ALICE = "admin-alice";
const BOB = "admin-bob";

function status(id: string, admin = ALICE) {
  return request(app).get(`/api/admin/export-jobs/${id}`).set("x-admin", admin);
}

beforeEach(() => {
  mockJobs.length = 0;
});

it("reports queued, running with progress, complete and failed accurately", async () => {
  const job = await createAdminExportJob(ALICE, "loan_applications");
  expect((await status(job.id).expect(200)).body).toMatchObject({ status: "QUEUED", progress: null });

  await startAdminExportJob(job.id, 2000);
  await reportAdminExportProgress(job.id, 500);
  expect((await status(job.id).expect(200)).body).toMatchObject({
    status: "RUNNING",
    progress: { processedRows: 500, totalRows: 2000, percent: 25 },
  });

  await completeAdminExportJob(job.id);
  const done = (await status(job.id).expect(200)).body;
  expect(done).toMatchObject({ status: "COMPLETE", progress: null, error: null });
  expect(Date.parse(done.completedAt)).toBeGreaterThan(0);

  const broken = await createAdminExportJob(ALICE, "audit_log");
  await startAdminExportJob(broken.id);
  await failAdminExportJob(broken.id, "statement timeout");
  expect((await status(broken.id).expect(200)).body).toMatchObject({ status: "FAILED", error: "statement timeout" });
});

it("shows running progress without a percentage when the total is unknown", async () => {
  const job = await createAdminExportJob(ALICE, "transactions");
  await startAdminExportJob(job.id);
  await reportAdminExportProgress(job.id, 120);
  expect((await status(job.id).expect(200)).body.progress).toEqual({
    processedRows: 120,
    totalRows: null,
    percent: null,
  });
});

it("never shows one admin another admin's export", async () => {
  const mine = await createAdminExportJob(ALICE, "loan_applications");
  await createAdminExportJob(BOB, "audit_log");

  expect((await status(mine.id, BOB).expect(404)).body).toEqual({ error: "export_job_not_found" });

  const list = await request(app).get("/api/admin/export-jobs").set("x-admin", BOB).expect(200);
  expect(list.body.jobs.map((j: { kind: string }) => j.kind)).toEqual(["audit_log"]);
  await request(app).get("/api/admin/export-jobs").expect(403);
});

it("runs a background export through the job lifecycle", async () => {
  let finish!: () => void;
  const gate = new Promise<void>((resolve) => (finish = resolve));
  const job = await runAdminExportJob(ALICE, "loan_applications", async (report) => {
    await report(10, 40);
    await gate;
  });
  await new Promise((resolve) => setImmediate(resolve));
  expect((await status(job.id).expect(200)).body).toMatchObject({ status: "RUNNING", progress: { percent: 25 } });

  finish();
  await new Promise((resolve) => setImmediate(resolve));
  expect((await status(job.id).expect(200)).body.status).toBe("COMPLETE");

  const failing = await runAdminExportJob(ALICE, "audit_log", async () => {
    throw new Error("disk full");
  });
  await new Promise((resolve) => setImmediate(resolve));
  expect((await status(failing.id).expect(200)).body).toMatchObject({ status: "FAILED", error: "disk full" });
});
