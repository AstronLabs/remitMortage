// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

const mockLoanApplication = { findFirst: jest.fn() };
const mockLoanServicingTransfer = { findMany: jest.fn() };
const mockBorrower = { findUnique: jest.fn() };
const mockLoanRepayment = { findMany: jest.fn() };

jest.mock("../services/db.js", () => ({
  prisma: {
    loanApplication: mockLoanApplication,
    loanServicingTransfer: mockLoanServicingTransfer,
    borrower: mockBorrower,
    loanRepayment: mockLoanRepayment,
  },
}));

import { getLoanServicerScorecard, getServicerPerformanceSummary } from "../services/servicerScorecard";

const BORROWER_ADDRESS = "GBORROWER11111111111111111111111111111111111111111111";

describe("getLoanServicerScorecard", () => {
  beforeEach(() => {
    jest.clearAllMocks();
  });

  it("returns null for a loan with no completed servicing transfer", async () => {
    mockLoanApplication.findFirst.mockResolvedValue({
      id: "loan-1",
      missedPayments: 2,
      applicant: { stellarAddress: BORROWER_ADDRESS },
      servicingTransfers: [],
    });

    expect(await getLoanServicerScorecard("loan-1")).toBeNull();
  });

  it("separates a loan's pre- and post-transfer missed payments and repayment counts", async () => {
    const effectiveDate = new Date("2026-02-01T00:00:00.000Z");
    mockLoanApplication.findFirst.mockResolvedValue({
      id: "loan-1",
      missedPayments: 5, // 2 before the transfer, 3 accrued since
      applicant: { stellarAddress: BORROWER_ADDRESS },
      servicingTransfers: [
        {
          fromServicer: "Acme Servicing",
          toServicer: "Beta Servicing",
          effectiveDate,
          completedAt: effectiveDate,
          missedPaymentsAtTransfer: 2,
        },
      ],
    });
    mockBorrower.findUnique.mockResolvedValue({ id: "borrower-1" });
    mockLoanRepayment.findMany.mockResolvedValue([
      { createdAt: new Date("2026-01-01T00:00:00.000Z") }, // before
      { createdAt: new Date("2026-01-15T00:00:00.000Z") }, // before
      { createdAt: new Date("2026-02-10T00:00:00.000Z") }, // after
      { createdAt: new Date("2026-03-10T00:00:00.000Z") }, // after
    ]);

    const scorecard = await getLoanServicerScorecard("loan-1");

    expect(scorecard).toMatchObject({
      loanId: "loan-1",
      fromServicer: "Acme Servicing",
      toServicer: "Beta Servicing",
      before: { missedPayments: 2, repaymentCount: 2 },
      after: { missedPayments: 3, repaymentCount: 2 },
    });
    expect(scorecard!.before.averageDaysBetweenRepayments).toBeCloseTo(14, 5);
    expect(scorecard!.after.averageDaysBetweenRepayments).toBeCloseTo(28, 5);
  });

  it("never reports a negative post-transfer missed-payment count", async () => {
    mockLoanApplication.findFirst.mockResolvedValue({
      id: "loan-1",
      missedPayments: 1,
      applicant: { stellarAddress: BORROWER_ADDRESS },
      servicingTransfers: [
        {
          fromServicer: "Acme Servicing",
          toServicer: "Beta Servicing",
          effectiveDate: new Date("2026-02-01T00:00:00.000Z"),
          completedAt: new Date("2026-02-01T00:00:00.000Z"),
          missedPaymentsAtTransfer: 4, // loan.missedPayments somehow lower than the snapshot
        },
      ],
    });
    mockBorrower.findUnique.mockResolvedValue(null);

    const scorecard = await getLoanServicerScorecard("loan-1");
    expect(scorecard!.after.missedPayments).toBe(0);
  });
});

describe("getServicerPerformanceSummary", () => {
  beforeEach(() => {
    jest.clearAllMocks();
  });

  it("aggregates across every loan transferred to a servicer without exposing any loan id or borrower address", async () => {
    const effectiveDate = new Date("2026-02-01T00:00:00.000Z");
    mockLoanServicingTransfer.findMany.mockResolvedValue([
      {
        effectiveDate,
        completedAt: effectiveDate,
        missedPaymentsAtTransfer: 1,
        loanApplication: { missedPayments: 3, applicant: { stellarAddress: "G_LOAN_A" } },
      },
      {
        effectiveDate,
        completedAt: effectiveDate,
        missedPaymentsAtTransfer: 0,
        loanApplication: { missedPayments: 0, applicant: { stellarAddress: "G_LOAN_B" } },
      },
    ]);
    mockBorrower.findUnique
      .mockResolvedValueOnce({ id: "borrower-a" })
      .mockResolvedValueOnce({ id: "borrower-b" });
    mockLoanRepayment.findMany
      .mockResolvedValueOnce([
        { createdAt: new Date("2026-02-10T00:00:00.000Z") },
        { createdAt: new Date("2026-02-20T00:00:00.000Z") },
      ])
      .mockResolvedValueOnce([]);

    const summary = await getServicerPerformanceSummary("Beta Servicing");

    expect(summary).toEqual({
      servicer: "Beta Servicing",
      loanCount: 2,
      totalMissedPaymentsAfter: 2, // (3-1) + (0-0)
      totalRepaymentsAfter: 2,
      averageDaysBetweenRepaymentsAfter: 10,
    });
    expect(JSON.stringify(summary)).not.toMatch(/G_LOAN_|borrower-/);
  });

  it("reports zero loans for a servicer with no completed transfers", async () => {
    mockLoanServicingTransfer.findMany.mockResolvedValue([]);
    expect(await getServicerPerformanceSummary("Nobody Servicing")).toEqual({
      servicer: "Nobody Servicing",
      loanCount: 0,
      totalMissedPaymentsAfter: 0,
      totalRepaymentsAfter: 0,
      averageDaysBetweenRepaymentsAfter: null,
    });
  });
});
