// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import express from "express";
import request from "supertest";
import {
  approveUpcomingPaymentAdjustment,
  clearUpcomingPaymentAdjustment,
  computeScheduledPaymentBreakdown,
  executeScheduledPayment,
  getUpcomingPaymentAdjustment,
  listRecordedScheduledPayments,
  previewNextScheduledPayment,
  resetPaymentPreviewState,
  type ScheduledLoanTermsInput,
} from "../services/paymentPreview.js";

const findFirstLoanMock = jest.fn();
jest.mock("../services/db.js", () => ({
  prisma: {
    loanApplication: {
      findFirst: (...args: unknown[]) => findFirstLoanMock(...args),
    },
  },
}));

const getApplicationMock = jest.fn();
jest.mock("../services/loanStore.js", () => ({
  getApplication: (...args: unknown[]) => getApplicationMock(...args),
}));

import { loanRouter } from "../routes/loan.js";

const BORROWER = "GBORROWER11111111111111111111111111111111111111111111111";
const ADMIN = "GADMIN11111111111111111111111111111111111111111111111111";
const STRANGER = "GSTRANGER11111111111111111111111111111111111111111111111";

describe("Borrower next scheduled payment preview (#1197)", () => {
  beforeEach(() => {
    process.env.ADMIN_WALLET_ADDRESS = ADMIN;
    resetPaymentPreviewState();
    jest.clearAllMocks();
  });

  afterEach(() => {
    delete process.env.ADMIN_WALLET_ADDRESS;
    resetPaymentPreviewState();
  });

  const BASE_TERMS: ScheduledLoanTermsInput = {
    loanId: "loan-preview-1",
    principal: 12_000,
    interestRateBps: 900, // 9.00% APR -> 0.75% monthly = $90.00 interest
    remainingTermMonths: 12,
    dueDate: "2027-02-01T00:00:00.000Z",
    lateFeeBalance: 0,
    servicingFee: 5,
    version: 1,
  };

  it("matches the actual recorded payment breakdown once the payment runs", () => {
    const runTimestamp = "2027-02-01T00:00:00.000Z";
    const preview = previewNextScheduledPayment(BASE_TERMS, { asOf: runTimestamp });

    expect(preview.interestAmount).toBe(90);
    expect(preview.feesAmount).toBe(5);
    expect(preview.principalAmount).toBeGreaterThan(950);
    expect(preview.totalAmount).toBe(
      Number((preview.principalAmount + preview.interestAmount + preview.feesAmount).toFixed(2))
    );

    const executed = executeScheduledPayment(BASE_TERMS, { executedAt: runTimestamp });
    expect(executed.breakdown.principalAmount).toBe(preview.principalAmount);
    expect(executed.breakdown.interestAmount).toBe(preview.interestAmount);
    expect(executed.breakdown.feesAmount).toBe(preview.feesAmount);
    expect(executed.breakdown.totalAmount).toBe(preview.totalAmount);
    expect(executed.breakdown.status).toBe(preview.status);
    expect(listRecordedScheduledPayments("loan-preview-1")).toHaveLength(1);
  });

  it("reflects an approved grace period in the preview and matches the executed payment during grace", () => {
    approveUpcomingPaymentAdjustment("loan-preview-1", {
      gracePeriodDays: 5,
      feeAdjustment: -5,
      approvedBy: ADMIN,
      reason: "Bank holiday settlement extension",
    });

    // Two days after original due date, still inside the 5-day grace window -> no overdue late fee
    const duringGrace = "2027-02-03T12:00:00.000Z";
    const preview = previewNextScheduledPayment(BASE_TERMS, { asOf: duringGrace });

    expect(preview.inGracePeriod).toBe(true);
    expect(preview.status).toBe("IN_GRACE_PERIOD");
    expect(preview.gracePeriodEndsAt).toBe("2027-02-06T00:00:00.000Z");
    expect(preview.feeDetails.assessedLateFee).toBe(0);
    // $5 servicing fee offset by -$5 approved feeAdjustment -> $0 fees
    expect(preview.feesAmount).toBe(0);

    const executed = executeScheduledPayment(BASE_TERMS, { executedAt: duringGrace });
    expect(executed.breakdown).toEqual(preview);
    expect(getUpcomingPaymentAdjustment("loan-preview-1")).toBeNull();
  });

  it("reflects an approved payment skip in the preview before the payment cycle runs", () => {
    approveUpcomingPaymentAdjustment("loan-preview-1", {
      skipApproved: true,
      approvedBy: ADMIN,
      reason: "Approved 1-month hardship deferral",
    });

    const preview = previewNextScheduledPayment(BASE_TERMS, {
      asOf: "2027-01-25T00:00:00.000Z",
    });

    expect(preview.status).toBe("SKIPPED");
    expect(preview.skipApproved).toBe(true);
    expect(preview.principalAmount).toBe(0);
    expect(preview.interestAmount).toBe(0);
    expect(preview.feesAmount).toBe(0);
    expect(preview.totalAmount).toBe(0);
    expect(preview.effectiveDueDate).toBe("2027-03-01T00:00:00.000Z");

    const executed = executeScheduledPayment(BASE_TERMS, {
      executedAt: "2027-02-01T00:00:00.000Z",
    });
    expect(executed.breakdown.status).toBe("SKIPPED");
    expect(executed.breakdown.totalAmount).toBe(0);
    expect(executed.breakdown.effectiveDueDate).toBe(preview.effectiveDueDate);
  });

  it("recomputes immediately when underlying loan terms change so the preview never goes stale", () => {
    const asOf = "2027-01-20T00:00:00.000Z";
    const beforeChange = previewNextScheduledPayment(BASE_TERMS, { asOf });

    // Underlying rate drops from 900 bps to 600 bps and a $25 late fee waiver reduces lateFeeBalance
    const updatedTerms: ScheduledLoanTermsInput = {
      ...BASE_TERMS,
      interestRateBps: 600,
      lateFeeBalance: 15,
      version: 2,
    };
    const afterChange = computeScheduledPaymentBreakdown(updatedTerms, { asOf });

    expect(afterChange.interestAmount).toBe(60);
    expect(afterChange.interestAmount).not.toBe(beforeChange.interestAmount);
    expect(afterChange.feesAmount).toBe(20); // 15 lateFeeBalance + 5 servicingFee
    expect(afterChange.termsSignature).not.toBe(beforeChange.termsSignature);
    clearUpcomingPaymentAdjustment("loan-preview-1");
  });

  it("serves the preview over GET /api/loan/:id/next-payment-preview with borrower ownership enforcement", async () => {
    const app = express();
    app.use(express.json());
    app.use((req, _res, next) => {
      const wallet = req.headers["x-wallet"];
      if (typeof wallet === "string") {
        (req as any).user = { walletAddress: wallet, network: "stellar" };
      }
      next();
    });
    app.use("/api/loan", loanRouter);

    getApplicationMock.mockResolvedValue({
      id: "loan-preview-1",
      borrowerAddress: BORROWER,
      amount: "12000",
      status: "Repaying",
    });

    let currentLoanRow = {
      id: "loan-preview-1",
      principal: 12_000,
      interestRateBps: 900,
      dueDate: new Date("2027-02-01T00:00:00.000Z"),
      gracePeriodEndsAt: null,
      lateFeeBalance: 25,
      version: 1,
      deletedAt: null,
    };
    findFirstLoanMock.mockImplementation(async () => currentLoanRow);

    // Cross-user access is blocked with 403
    const forbidden = await request(app)
      .get("/api/loan/loan-preview-1/next-payment-preview")
      .set("x-wallet", STRANGER);
    expect(forbidden.status).toBe(403);

    // Admin approves a 4-day grace period and -$10 fee credit
    const adjustRes = await request(app)
      .post("/api/loan/loan-preview-1/next-payment-adjustments")
      .set("x-wallet", ADMIN)
      .send({ gracePeriodDays: 4, feeAdjustment: -10 });
    expect(adjustRes.status).toBe(200);

    // Borrower previews upcoming payment breakdown
    const previewRes = await request(app)
      .get("/api/loan/loan-preview-1/next-payment-preview?asOf=2027-01-25T00:00:00.000Z")
      .set("x-wallet", BORROWER);
    expect(previewRes.status).toBe(200);
    expect(previewRes.body.preview).toMatchObject({
      loanId: "loan-preview-1",
      inGracePeriod: true,
      gracePeriodEndsAt: "2027-02-05T00:00:00.000Z",
      interestAmount: 90,
      feesAmount: 15, // 25 lateFeeBalance - 10 credit
    });

    // Terms change before payment runs -> next GET recomputes fresh values
    currentLoanRow = {
      ...currentLoanRow,
      interestRateBps: 600,
      version: 2,
    };
    const refreshedRes = await request(app)
      .get("/api/loan/loan-preview-1/next-payment-preview?asOf=2027-01-25T00:00:00.000Z")
      .set("x-wallet", BORROWER);
    expect(refreshedRes.status).toBe(200);
    expect(refreshedRes.body.preview.interestAmount).toBe(60);
    expect(refreshedRes.body.preview.termsSignature).not.toBe(
      previewRes.body.preview.termsSignature
    );
  });
});
