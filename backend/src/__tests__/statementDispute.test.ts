// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Statement line-item dispute flow: borrower files a dispute, an admin
 * reviews and resolves it with an adjustment, and the borrower sees the
 * outcome. Prisma is mocked with an in-memory table.
 */

const disputes: any[] = [];
const auditEntries: any[] = [];

jest.mock("../utils/logger.js", () => ({
  __esModule: true,
  default: { info: jest.fn(), warn: jest.fn(), error: jest.fn(), debug: jest.fn() },
}));
jest.mock("../services/audit.js", () => ({
  logAudit: (entry: any) => {
    auditEntries.push(entry);
  },
}));

function matches(row: any, where: any): boolean {
  return Object.entries(where ?? {}).every(([key, value]: [string, any]) =>
    value && typeof value === "object" && Array.isArray(value.in)
      ? value.in.includes(row[key])
      : row[key] === value
  );
}

jest.mock("../services/db.js", () => ({
  prisma: {
    statementDispute: {
      findFirst: jest.fn(async ({ where }: any) => disputes.find((d) => matches(d, where)) ?? null),
      findUnique: jest.fn(async ({ where }: any) => disputes.find((d) => d.id === where.id) ?? null),
      findMany: jest.fn(async ({ where }: any) => disputes.filter((d) => matches(d, where))),
      create: jest.fn(async ({ data }: any) => {
        const row = { id: `sd-${disputes.length + 1}`, adjustmentAmount: 0, ...data, createdAt: new Date() };
        disputes.push(row);
        return row;
      }),
      update: jest.fn(async ({ where, data }: any) => {
        const row = disputes.find((d) => d.id === where.id)!;
        Object.assign(row, data);
        return row;
      }),
    },
  },
}));

import {
  createStatementDispute,
  listDisputesForBorrower,
  listUnresolvedDisputes,
  resolveStatementDispute,
  startDisputeReview,
  StatementDisputeError,
} from "../services/statementDispute.js";

const BORROWER = "GBORROWER";
const OTHER = "GOTHER";
const ADMIN = "GADMIN";

function fileDispute(overrides: Record<string, unknown> = {}) {
  return createStatementDispute({
    loanId: "loan-1",
    borrowerAddress: BORROWER,
    statementPeriod: "2026-11",
    lineItemId: "fee-late-1",
    lineItemLabel: "Late fee",
    reason: "I paid on the due date, so this late fee should not apply.",
    ...overrides,
  });
}

beforeEach(() => {
  disputes.length = 0;
  auditEntries.length = 0;
});

describe("statement line-item disputes", () => {
  it("creates an OPEN dispute the borrower can track", async () => {
    const created = await fileDispute();
    expect(created.status).toBe("OPEN");
    expect(created.lineItemId).toBe("fee-late-1");

    const mine = await listDisputesForBorrower("loan-1", BORROWER);
    expect(mine).toHaveLength(1);
    expect(mine[0].status).toBe("OPEN");
    expect(auditEntries.map((e) => e.action)).toContain("STATEMENT_DISPUTE_OPENED");
  });

  it("rejects bad input and a second open dispute on the same line item", async () => {
    await expect(fileDispute({ statementPeriod: "2026-13" })).rejects.toBeInstanceOf(StatementDisputeError);
    await expect(fileDispute({ reason: "short" })).rejects.toMatchObject({ code: "invalid_reason" });
    await fileDispute();
    await expect(fileDispute()).rejects.toMatchObject({ code: "dispute_pending", httpStatus: 409 });
  });

  it("lets an admin review and resolve with an adjustment the borrower then sees", async () => {
    const created = await fileDispute();
    expect(await listUnresolvedDisputes()).toHaveLength(1);

    const reviewing = await startDisputeReview(created.id, ADMIN);
    expect(reviewing.status).toBe("UNDER_REVIEW");

    await resolveStatementDispute({
      disputeId: created.id,
      outcome: "UPHELD",
      adjustmentAmount: 25,
      resolutionNote: "Payment was received on time; late fee reversed.",
      resolvedBy: ADMIN,
    });

    const [seen] = await listDisputesForBorrower("loan-1", BORROWER);
    expect(seen).toMatchObject({
      status: "RESOLVED",
      outcome: "UPHELD",
      adjustmentAmount: 25,
      resolutionNote: "Payment was received on time; late fee reversed.",
      resolvedBy: ADMIN,
    });
    expect(await listUnresolvedDisputes()).toHaveLength(0);
    expect(auditEntries.find((e) => e.action === "STATEMENT_DISPUTE_RESOLVED")?.metadata).toMatchObject({
      outcome: "UPHELD",
      adjustmentAmount: 25,
    });
  });

  it("records no adjustment for a rejected dispute and refuses to resolve twice", async () => {
    const created = await fileDispute();
    const resolved = await resolveStatementDispute({
      disputeId: created.id,
      outcome: "REJECTED",
      adjustmentAmount: 40,
      resolutionNote: "The fee matches the agreed schedule.",
      resolvedBy: ADMIN,
    });
    expect(resolved.adjustmentAmount).toBe(0);
    await expect(
      resolveStatementDispute({
        disputeId: created.id,
        outcome: "UPHELD",
        resolutionNote: "Second attempt at resolving.",
        resolvedBy: ADMIN,
      })
    ).rejects.toMatchObject({ code: "already_resolved" });
  });

  it("only lists a borrower's own disputes", async () => {
    await fileDispute();
    await fileDispute({ borrowerAddress: OTHER, lineItemId: "fee-other" });
    const mine = await listDisputesForBorrower("loan-1", BORROWER);
    expect(mine.map((d: any) => d.borrowerAddress)).toEqual([BORROWER]);
  });
});
