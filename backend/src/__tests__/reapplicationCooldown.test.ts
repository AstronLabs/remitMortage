// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Reapplication cooldown after a rejected or withdrawn application, and the
 * admin override (issue #1200).
 */

import express from "express";
import request from "supertest";
import { Keypair } from "@stellar/stellar-sdk";

const DAY = 24 * 60 * 60 * 1000;
const WALLET = Keypair.random().publicKey();

const mockState: {
  ended: { id: string; status: string; statusUpdatedAt: Date; withdrawnAt: Date | null } | null;
  overrides: Map<string, { stellarAddress: string; grantedBy: string; reason: string; grantedAt: Date }>;
} = { ended: null, overrides: new Map() };

jest.mock("../services/db.js", () => ({
  prisma: {
    applicant: {
      findFirst: jest.fn(async () => ({ id: "applicant-1" })),
      findMany: jest.fn(async () => []),
    },
    loanApplication: {
      findFirst: jest.fn(async () => mockState.ended),
      update: jest.fn(),
    },
    reapplicationCooldownOverride: {
      findUnique: jest.fn(async ({ where }: any) => mockState.overrides.get(where.stellarAddress) ?? null),
      upsert: jest.fn(async ({ where, create }: any) => {
        mockState.overrides.set(where.stellarAddress, create);
        return create;
      }),
    },
  },
}));

jest.mock("../middleware/auth.js", () => ({
  requireAdmin: (req: any, res: any, next: () => void) => {
    if (req.headers.authorization !== "staff") return res.sendStatus(403);
    req.user = { walletAddress: "admin-wallet", network: "stellar" };
    next();
  },
}));
jest.mock("../services/audit.js", () => ({ logAudit: jest.fn(async () => undefined) }));

jest.mock("../services/loanStore.js", () => ({
  createApplication: jest.fn(),
  escrowTargetMetForAmount: jest.fn(() => true),
  getApplication: jest.fn(),
  getApplicationsByBorrower: jest.fn(),
  getPendingApplications: jest.fn(),
  updateApplication: jest.fn(),
  resumeDraftApplication: jest.fn(),
  discardDraftApplication: jest.fn(),
}));
jest.mock("../jobs/kycExpiryReminder.js", () => ({ hasExpiredKycDocuments: jest.fn(async () => false) }));
jest.mock("../services/notification.js", () => ({ queueNotification: jest.fn() }));
jest.mock("../services/redis.js", () => ({ getRedisClient: () => null }));

import {
  checkReapplicationCooldown,
  getReapplicationCooldownDays,
  grantReapplicationOverride,
  resetReapplicationCooldownDays,
  setReapplicationCooldownDays,
} from "../services/reapplicationCooldown.js";
import { adminReapplicationCooldownRouter } from "../routes/adminReapplicationCooldown.js";
import { loanRouter } from "../routes/loan.js";
import { createApplication } from "../services/loanStore.js";

const app = express();
app.use(express.json());
app.use("/api/admin", adminReapplicationCooldownRouter);
app.use("/api/loan", loanRouter);

function rejectedAt(when: Date) {
  mockState.ended = { id: "loan-old", status: "Rejected", statusUpdatedAt: when, withdrawnAt: null };
}

beforeEach(() => {
  jest.clearAllMocks();
  mockState.ended = null;
  mockState.overrides.clear();
  resetReapplicationCooldownDays();
  setReapplicationCooldownDays(30);
});

describe("checkReapplicationCooldown", () => {
  it("blocks a reapplication during the cooldown and says when it ends", async () => {
    const now = new Date("2026-12-10T00:00:00.000Z");
    rejectedAt(new Date(now.getTime() - 5 * DAY));
    const result = await checkReapplicationCooldown("applicant-1", WALLET, now);
    expect(result).toMatchObject({ blocked: true, endedStatus: "Rejected" });
    expect(result.blocked && result.reapplyAfter.toISOString()).toBe(
      new Date(now.getTime() + 25 * DAY).toISOString()
    );
  });

  it("allows a reapplication once the cooldown has passed", async () => {
    const now = new Date("2026-12-10T00:00:00.000Z");
    rejectedAt(new Date(now.getTime() - 30 * DAY));
    expect(await checkReapplicationCooldown("applicant-1", WALLET, now)).toEqual({ blocked: false });
  });

  it("counts a withdrawal from the moment it was withdrawn", async () => {
    const now = new Date("2026-12-10T00:00:00.000Z");
    mockState.ended = {
      id: "loan-old",
      status: "Withdrawn",
      statusUpdatedAt: new Date(now.getTime() - 40 * DAY),
      withdrawnAt: new Date(now.getTime() - 2 * DAY),
    };
    expect(await checkReapplicationCooldown("applicant-1", WALLET, now)).toMatchObject({
      blocked: true,
      endedStatus: "Withdrawn",
    });
  });

  it("lets an admin override bypass the cooldown", async () => {
    rejectedAt(new Date(Date.now() - DAY));
    expect((await checkReapplicationCooldown("applicant-1", WALLET)).blocked).toBe(true);
    await grantReapplicationOverride(WALLET, "admin-wallet", "Rejected on a data entry error");
    expect(await checkReapplicationCooldown("applicant-1", WALLET)).toEqual({ blocked: false });
  });

  it("does not carry an old override over to a later rejection", async () => {
    mockState.overrides.set(WALLET, {
      stellarAddress: WALLET,
      grantedBy: "admin-wallet",
      reason: "earlier",
      grantedAt: new Date(Date.now() - 10 * DAY),
    });
    rejectedAt(new Date(Date.now() - DAY));
    expect((await checkReapplicationCooldown("applicant-1", WALLET)).blocked).toBe(true);
  });

  it("is off when the cooldown is set to 0 days", async () => {
    setReapplicationCooldownDays(0);
    rejectedAt(new Date());
    expect(await checkReapplicationCooldown("applicant-1", WALLET)).toEqual({ blocked: false });
  });
});

describe("POST /api/loan/apply during the cooldown", () => {
  it("is rejected with a clear message stating when the applicant may reapply", async () => {
    rejectedAt(new Date(Date.now() - DAY));
    // fixture-ok: this is the raw /apply request body, not a loan fixture.
    const response = await request(app).post("/api/loan/apply").send({ borrowerAddress: WALLET, amount: 1000 });
    expect(response.status).toBe(409);
    expect(response.body.error).toBe("reapplication_cooldown");
    expect(Date.parse(response.body.reapplyAfter)).toBeGreaterThan(Date.now());
    expect(response.body.message).toContain(`You may reapply after ${response.body.reapplyAfter}`);
    expect(createApplication).not.toHaveBeenCalled();
  });
});

describe("admin cooldown routes", () => {
  it("reads and updates the cooldown", async () => {
    await request(app).get("/api/admin/reapplication-cooldown").expect(403);
    const read = await request(app).get("/api/admin/reapplication-cooldown").set("Authorization", "staff").expect(200);
    expect(read.body).toEqual({ cooldownDays: 30, maxCooldownDays: 365 });
    await request(app)
      .put("/api/admin/reapplication-cooldown")
      .set("Authorization", "staff")
      .send({ cooldownDays: 14 })
      .expect(200, { cooldownDays: 14 });
    expect(getReapplicationCooldownDays()).toBe(14);
    await request(app)
      .put("/api/admin/reapplication-cooldown")
      .set("Authorization", "staff")
      .send({ cooldownDays: 400 })
      .expect(400);
  });

  it("grants an override for one wallet", async () => {
    rejectedAt(new Date(Date.now() - DAY));
    await request(app)
      .post(`/api/admin/applicants/${WALLET}/reapplication-override`)
      .send({ reason: "Approved exception" })
      .expect(403);
    await request(app)
      .post("/api/admin/applicants/not-a-wallet/reapplication-override")
      .set("Authorization", "staff")
      .send({ reason: "Approved exception" })
      .expect(400);
    await request(app)
      .post(`/api/admin/applicants/${WALLET}/reapplication-override`)
      .set("Authorization", "staff")
      .send({})
      .expect(400);
    const granted = await request(app)
      .post(`/api/admin/applicants/${WALLET}/reapplication-override`)
      .set("Authorization", "staff")
      .send({ reason: "Approved exception" })
      .expect(201);
    expect(granted.body).toMatchObject({ grantedBy: "admin-wallet", reason: "Approved exception" });
    expect(await checkReapplicationCooldown("applicant-1", WALLET)).toEqual({ blocked: false });
  });
});
