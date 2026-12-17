// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Applicant accessibility preference (issue #1202): the applicant records it,
 * staff see it, and it never reaches scoring or underwriting.
 */

import express from "express";
import request from "supertest";
import { applicantFactory } from "../test-utils/factories/index.js";
import {
  applicantSnapshotFromRecord,
  evaluateApplicantAgainstRules,
  type AutoRejectionRuleRecord,
} from "../services/autoRejectionRules.js";

jest.mock("../utils/crypto.js", () => ({
  encrypt: (value: string) => `enc:${value}`,
  decrypt: (value: string) => value.replace(/^enc:/, ""),
}));

jest.mock("../middleware/auth.js", () => ({
  authMiddleware: (req: any, res: any, next: () => void) => {
    const wallet = req.headers["x-wallet"];
    if (!wallet) return res.sendStatus(401);
    req.user = { walletAddress: wallet, network: "stellar" };
    next();
  },
  requireAdmin: (req: any, res: any, next: () => void) => {
    if (req.headers.authorization !== "staff") return res.sendStatus(403);
    req.user = { walletAddress: "reviewer", network: "stellar" };
    req.adminAuth = { via: "session" };
    next();
  },
}));

jest.mock("../services/communicationPreferences.js", () => ({
  COMMUNICATION_CATEGORIES: [],
  COMMUNICATION_CHANNELS: [],
  getCommunicationPreferences: jest.fn(),
  updateCommunicationPreferences: jest.fn(),
}));

const mockRows: Array<{ id: string; wallet: string; accessibilityPreference: string | null }> = [];

jest.mock("../services/db.js", () => ({
  getUserDataExport: jest.fn(),
  processUserDataDeletion: jest.fn(),
  prisma: {
    applicant: {
      findFirst: jest.fn(async ({ where }: any) => {
        const row = mockRows.find((r) => (where.id ? r.id === where.id : r.wallet === where.stellarAddress));
        return row ? { id: row.id, accessibilityPreference: row.accessibilityPreference } : null;
      }),
      update: jest.fn(async ({ where, data }: any) => {
        const row = mockRows.find((r) => r.id === where.id)!;
        Object.assign(row, data);
        return row;
      }),
    },
    applicantNote: { findMany: jest.fn(async () => []), create: jest.fn() },
  },
}));

import { userRouter } from "../routes/user.js";
import { applicantNotesRouter } from "../routes/applicantNotes.js";

const app = express();
app.use(express.json());
app.use("/api/user", userRouter);
app.use("/api/admin/applicants", applicantNotesRouter);

const applicant = applicantFactory.build();
const WALLET = applicant.stellarAddress;

beforeEach(() => {
  mockRows.length = 0;
  mockRows.push({ id: applicant.id, wallet: WALLET, accessibilityPreference: null });
});

describe("recording and surfacing the preference", () => {
  it("is visible to staff once the applicant records it, and stored encrypted", async () => {
    const saved = await request(app)
      .put("/api/user/accessibility-preference")
      .set("x-wallet", WALLET)
      .send({ accessibilityPreference: "  Please always connect me with a person, not the automated flow.  " })
      .expect(200);
    expect(saved.body.accessibilityPreference).toBe("Please always connect me with a person, not the automated flow.");
    expect(mockRows[0].accessibilityPreference).toBe("enc:Please always connect me with a person, not the automated flow.");

    const staff = await request(app)
      .get(`/api/admin/applicants/${applicant.id}/accessibility-preference`)
      .set("Authorization", "staff")
      .expect(200);
    expect(staff.body).toEqual({
      applicantId: applicant.id,
      accessibilityPreference: "Please always connect me with a person, not the automated flow.",
    });

    const own = await request(app).get("/api/user/accessibility-preference").set("x-wallet", WALLET).expect(200);
    expect(own.body.accessibilityPreference).toBe("Please always connect me with a person, not the automated flow.");
  });

  it("is optional: blank clears it and staff see null", async () => {
    mockRows[0].accessibilityPreference = "enc:Extra time on calls";
    await request(app)
      .put("/api/user/accessibility-preference")
      .set("x-wallet", WALLET)
      .send({ accessibilityPreference: "   " })
      .expect(200);
    expect(mockRows[0].accessibilityPreference).toBeNull();
    const staff = await request(app)
      .get(`/api/admin/applicants/${applicant.id}/accessibility-preference`)
      .set("Authorization", "staff")
      .expect(200);
    expect(staff.body.accessibilityPreference).toBeNull();
  });

  it("rejects bad input and unknown applicants", async () => {
    await request(app)
      .put("/api/user/accessibility-preference")
      .set("x-wallet", WALLET)
      .send({ accessibilityPreference: "x".repeat(501) })
      .expect(400);
    await request(app)
      .put("/api/user/accessibility-preference")
      .set("x-wallet", WALLET)
      .send({ accessibilityPreference: 42 })
      .expect(400);
    await request(app)
      .put("/api/user/accessibility-preference")
      .set("x-wallet", "GUNKNOWN")
      .send({ accessibilityPreference: "Large print" })
      .expect(404);
    await request(app)
      .get("/api/admin/applicants/missing/accessibility-preference")
      .set("Authorization", "staff")
      .expect(404);
  });

  it("is staff-only on the admin route", async () => {
    await request(app).get(`/api/admin/applicants/${applicant.id}/accessibility-preference`).expect(403);
  });
});

describe("never influences scoring or underwriting", () => {
  const rules: AutoRejectionRuleRecord[] = [
    { id: "r1", name: "Minimum score", ruleType: "MIN_CREDIT_SCORE", config: { minCreditScore: 600 }, active: true, priority: 1 },
    { id: "r2", name: "Max DTI", ruleType: "MAX_DEBT_TO_INCOME", config: { maxRatio: 0.4 }, active: true, priority: 2 },
  ];

  it.each([
    ["approved profile", { creditScore: 720, monthlyIncome: "9000" }],
    ["rejected profile", { creditScore: 520, monthlyIncome: "1000" }],
  ])("gives the same decision with, without, or with a blank preference (%s)", (_label, overrides) => {
    const base = applicantFactory.build(overrides);
    const withPreference = { ...base, accessibilityPreference: "Needs extra time and a human contact" };
    const blank = { ...base, accessibilityPreference: null };

    const snapshots = [base, withPreference, blank].map((record) => applicantSnapshotFromRecord(record));
    expect(snapshots[1]).toEqual(snapshots[0]);
    expect(snapshots[2]).toEqual(snapshots[0]);
    expect(Object.keys(snapshots[1])).not.toContain("accessibilityPreference");

    const decisions = snapshots.map((snapshot) => evaluateApplicantAgainstRules(rules, snapshot, 50_000));
    expect(decisions[1]).toEqual(decisions[0]);
    expect(decisions[2]).toEqual(decisions[0]);
  });
});
