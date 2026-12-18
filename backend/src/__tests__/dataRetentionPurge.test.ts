// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Unified per-table data retention purge job (issue #1093).
 * Covers rows inside/outside the retention window across both registered
 * tables, the per-table + count summary, and idempotency on a second run.
 */

let sessionTokens: any[] = [];
let scoreLineages: any[] = [];

jest.mock("../services/db.js", () => ({
  prisma: {
    sessionToken: {
      deleteMany: jest.fn(async ({ where }: any) => {
        const cutoff = where.expiresAt.lt as Date;
        const before = sessionTokens.length;
        sessionTokens = sessionTokens.filter((t) => !(t.expiresAt < cutoff));
        return { count: before - sessionTokens.length };
      }),
    },
    scoreLineage: {
      deleteMany: jest.fn(async ({ where }: any) => {
        const cutoff = where.expiresAt.lte as Date;
        const before = scoreLineages.length;
        scoreLineages = scoreLineages.filter((r) => !(r.expiresAt <= cutoff));
        return { count: before - scoreLineages.length };
      }),
    },
  },
}));

jest.mock("../config.js", () => ({
  loadConfig: jest.fn(() => ({
    sessionTokenRetentionDays: 7,
    scoreLineageRetentionDays: 365,
  })),
}));

import { runDataRetentionPurgeJob } from "../jobs/dataRetentionPurge.js";

const DAY_MS = 24 * 60 * 60 * 1000;

describe("unified data retention purge job (issue #1093)", () => {
  beforeEach(() => {
    sessionTokens = [];
    scoreLineages = [];
  });

  it("purges only rows past their table's retention window, per table", async () => {
    const now = Date.now();
    sessionTokens = [
      { id: "s-old", expiresAt: new Date(now - 10 * DAY_MS) },
      { id: "s-new", expiresAt: new Date(now - 1 * DAY_MS) },
    ];
    scoreLineages = [
      { id: "l-old", expiresAt: new Date(now - 1 * DAY_MS) },
      { id: "l-new", expiresAt: new Date(now + 10 * DAY_MS) },
    ];

    const summary = await runDataRetentionPurgeJob();

    expect(summary.results).toEqual(
      expect.arrayContaining([
        { table: "SessionToken", retentionDays: 7, deletedCount: 1 },
        { table: "ScoreLineage", retentionDays: 365, deletedCount: 1 },
      ])
    );
    expect(sessionTokens.map((t) => t.id)).toEqual(["s-new"]);
    expect(scoreLineages.map((r) => r.id)).toEqual(["l-new"]);
  });

  it("is idempotent: running it again immediately deletes nothing further", async () => {
    const now = Date.now();
    sessionTokens = [{ id: "s-old", expiresAt: new Date(now - 10 * DAY_MS) }];
    scoreLineages = [{ id: "l-old", expiresAt: new Date(now - 1 * DAY_MS) }];

    const first = await runDataRetentionPurgeJob();
    expect(first.results.find((r) => r.table === "SessionToken")?.deletedCount).toBe(1);
    expect(first.results.find((r) => r.table === "ScoreLineage")?.deletedCount).toBe(1);

    const second = await runDataRetentionPurgeJob();
    expect(second.results.find((r) => r.table === "SessionToken")?.deletedCount).toBe(0);
    expect(second.results.find((r) => r.table === "ScoreLineage")?.deletedCount).toBe(0);
  });
});
