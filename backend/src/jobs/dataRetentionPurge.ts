// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Unified per-table data retention purge job (issue #1093).
 *
 * Gathers the tables that already have a documented retention policy in
 * `config.ts` into one registry and purges each on a single schedule,
 * logging a summary of rows deleted per table (never the purged rows
 * themselves).
 *
 * Scope: SessionToken and ScoreLineage only. Soft-deleted Borrower/
 * LoanApplication records are deliberately left to `orphanedRecordCleanup.ts`,
 * which checks for active references (open loans, pending escrow, etc.)
 * before deleting — logic that can't be safely reduced to a generic
 * "older than N days" rule.
 */

import { prisma } from "../services/db.js";
import { loadConfig } from "../config.js";
import logger from "../utils/logger.js";

export interface TablePurgeResult {
  table: string;
  retentionDays: number;
  deletedCount: number;
}

export interface DataRetentionPurgeSummary {
  results: TablePurgeResult[];
  durationMs: number;
}

interface RetentionPolicy {
  table: string;
  retentionDays: number;
  purge: () => Promise<number>;
}

function buildRetentionPolicies(config: ReturnType<typeof loadConfig>): RetentionPolicy[] {
  return [
    {
      table: "SessionToken",
      retentionDays: config.sessionTokenRetentionDays,
      purge: async () => {
        const cutoff = new Date(Date.now() - config.sessionTokenRetentionDays * 24 * 60 * 60 * 1000);
        const result = await prisma.sessionToken.deleteMany({
          where: { expiresAt: { lt: cutoff } },
        });
        return result.count;
      },
    },
    {
      table: "ScoreLineage",
      retentionDays: config.scoreLineageRetentionDays,
      purge: async () => {
        const result = await (prisma as any).scoreLineage.deleteMany({
          where: { expiresAt: { lte: new Date() } },
        });
        return result.count;
      },
    },
  ];
}

/**
 * Purges rows older than their table's documented retention period, one
 * table at a time, and returns a per-table summary (table name + retention
 * window + rows deleted — never the rows themselves).
 */
export async function runDataRetentionPurgeJob(): Promise<DataRetentionPurgeSummary> {
  const startTime = Date.now();
  const config = loadConfig();
  const policies = buildRetentionPolicies(config);

  const results: TablePurgeResult[] = [];
  for (const policy of policies) {
    const deletedCount = await policy.purge();
    results.push({ table: policy.table, retentionDays: policy.retentionDays, deletedCount });
  }

  const durationMs = Date.now() - startTime;
  logger.info("[DataRetentionPurge] Retention purge completed", { results, durationMs });

  return { results, durationMs };
}
