// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import express from "express";
import request from "supertest";
import {
  clearSubscriptionRetryConfig,
  computeRetryScheduleMs,
  computeSubscriptionBackoffMs,
  DEFAULT_WEBHOOK_RETRY_PLATFORM_LIMITS,
  getSubscriptionRetryConfig,
  getWebhookRetryPlatformLimits,
  resetAllSubscriptionRetryConfigs,
  resetWebhookRetryPlatformLimits,
  resolveSubscriptionRetryPolicy,
  setSubscriptionRetryConfig,
  setWebhookRetryPlatformLimits,
  validateSubscriptionRetryConfig,
} from "../services/webhookRetryPolicy.js";

const createMock = jest.fn();
const findManyMock = jest.fn();
const findUniqueMock = jest.fn();
const addWebhookJobMock = jest.fn();

jest.mock("../services/db.js", () => ({
  prisma: {
    webhookSubscription: {
      create: (...args: unknown[]) => createMock(...args),
      findMany: (...args: unknown[]) => findManyMock(...args),
      findUnique: (...args: unknown[]) => findUniqueMock(...args),
    },
  },
}));

jest.mock("../services/queueService.js", () => ({
  queueService: {
    addWebhookJob: (...args: unknown[]) => addWebhookJobMock(...args),
  },
}));

jest.mock("../middleware/auth.js", () => ({
  requireAdmin: (req: any, res: any, next: any) => {
    if (req.headers["x-test-admin"] === "true") {
      req.user = { walletAddress: "GADMINAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA" };
      return next();
    }
    return res.status(403).json({ error: "forbidden" });
  },
  authMiddleware: (req: any, _res: any, next: any) => {
    const wallet = req.headers["x-test-wallet"];
    if (typeof wallet === "string" && wallet.length > 0) {
      req.user = { walletAddress: wallet };
    }
    next();
  },
}));

import { createSubscription, dispatchEvent } from "../services/webhook.js";
import { webhooksRouter } from "../routes/webhooks.js";

const TEST_KEY = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const ADMIN_ADDR = "GADMINAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
const OWNER_ADDR = "GOWNERAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
const OTHER_ADDR = "GOTHERAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

describe("Webhook subscriber custom retry backoff (#1198)", () => {
  beforeEach(() => {
    process.env.ENCRYPTION_KEY = TEST_KEY;
    process.env.ADMIN_WALLET_ADDRESS = ADMIN_ADDR;
    resetWebhookRetryPlatformLimits();
    resetAllSubscriptionRetryConfigs();
    jest.clearAllMocks();
  });

  afterEach(() => {
    delete process.env.ENCRYPTION_KEY;
    delete process.env.ADMIN_WALLET_ADDRESS;
  });

  it("falls back to platform defaults when a subscription does not configure retry behavior", () => {
    const policy = resolveSubscriptionRetryPolicy("sub-default");
    expect(policy).toEqual({
      retryCount: DEFAULT_WEBHOOK_RETRY_PLATFORM_LIMITS.defaultRetryCount,
      totalAttempts: DEFAULT_WEBHOOK_RETRY_PLATFORM_LIMITS.defaultRetryCount + 1,
      backoffMs: DEFAULT_WEBHOOK_RETRY_PLATFORM_LIMITS.defaultBackoffMs,
      isCustom: false,
    });
    expect(getSubscriptionRetryConfig("sub-default")).toBeNull();
  });

  it("honors a valid custom retry count and backoff interval within platform limits", () => {
    setWebhookRetryPlatformLimits({
      minRetryCount: 1,
      maxRetryCount: 8,
      defaultRetryCount: 4,
      minBackoffMs: 250,
      maxBackoffMs: 30_000,
      defaultBackoffMs: 1_000,
    });

    const policy = setSubscriptionRetryConfig("sub-fast", {
      retryCount: 2,
      backoffMs: 300,
    });

    expect(policy).toEqual({
      retryCount: 2,
      totalAttempts: 3,
      backoffMs: 300,
      isCustom: true,
    });
    expect(computeRetryScheduleMs(policy)).toEqual([300, 600]);
    expect(computeSubscriptionBackoffMs(policy, 0)).toBe(300);
    expect(computeSubscriptionBackoffMs(policy, 1)).toBe(600);
  });

  it("rejects out-of-bounds retryCount or backoffMs instead of silently clamping", () => {
    setWebhookRetryPlatformLimits({
      minRetryCount: 2,
      maxRetryCount: 6,
      defaultRetryCount: 4,
      minBackoffMs: 500,
      maxBackoffMs: 20_000,
      defaultBackoffMs: 1_000,
    });

    expect(() =>
      validateSubscriptionRetryConfig({ retryCount: 1 })
    ).toThrow(/between 2 and 6/);

    expect(() =>
      setSubscriptionRetryConfig("sub-bad-1", { retryCount: 7 })
    ).toThrow(/between 2 and 6/);

    expect(() =>
      setSubscriptionRetryConfig("sub-bad-2", { backoffMs: 100 })
    ).toThrow(/between 500 and 20000 ms/);

    expect(() =>
      setSubscriptionRetryConfig("sub-bad-3", { backoffIntervalMs: 25_000 })
    ).toThrow(/between 500 and 20000 ms/);

    expect(getSubscriptionRetryConfig("sub-bad-1")).toBeNull();
    expect(getSubscriptionRetryConfig("sub-bad-2")).toBeNull();
    expect(getSubscriptionRetryConfig("sub-bad-3")).toBeNull();
  });

  it("applies the subscription's custom retry policy (and default fallback) when enqueuing webhook jobs", async () => {
    createMock.mockImplementation(async ({ data }: any) => ({
      id: "sub-custom",
      ...data,
    }));

    const { retryPolicy } = await createSubscription({
      label: "Fast Subscriber",
      url: "https://partner.example.com/webhooks",
      retryCount: 2,
      backoffMs: 400,
    });

    expect(retryPolicy).toEqual({
      retryCount: 2,
      totalAttempts: 3,
      backoffMs: 400,
      isCustom: true,
    });

    findManyMock.mockResolvedValue([
      {
        id: "sub-custom",
        url: "https://partner.example.com/webhooks",
        secret: "enc",
        webhookSchemaVersion: 2,
      },
      {
        id: "sub-unconfigured",
        url: "https://default.example.com/webhooks",
        secret: "enc",
        webhookSchemaVersion: 2,
      },
    ]);
    addWebhookJobMock.mockResolvedValue({});

    dispatchEvent("deposit", {
      contractId: "CDUMMY",
      borrower: OWNER_ADDR,
      amount: "1000",
      ledger: 10,
    });
    await new Promise((r) => setTimeout(r, 20));

    expect(addWebhookJobMock).toHaveBeenCalledTimes(2);
    expect(addWebhookJobMock).toHaveBeenNthCalledWith(
      1,
      expect.objectContaining({ subscriptionId: "sub-custom" }),
      {
        attempts: 3,
        backoff: { type: "exponential", delay: 400 },
      }
    );
    expect(addWebhookJobMock).toHaveBeenNthCalledWith(
      2,
      expect.objectContaining({ subscriptionId: "sub-unconfigured" }),
      {
        attempts: 5,
        backoff: { type: "exponential", delay: 1_000 },
      }
    );
  });

  it("rejects out-of-bounds retry configuration via the HTTP subscription and retry-policy endpoints", async () => {
    const app = express();
    app.use(express.json());
    app.use("/api/webhooks", webhooksRouter);

    // Out-of-bounds during subscription creation returns 400 and does not create a row
    const badCreate = await request(app)
      .post("/api/webhooks/subscriptions")
      .set("x-test-admin", "true")
      .send({
        label: "Too Many Retries",
        url: "https://partner.example.com/hooks",
        retryCount: 99,
      });

    expect(badCreate.status).toBe(400);
    expect(badCreate.body.code).toBe("VALIDATION_ERROR");
    expect(createMock).not.toHaveBeenCalled();

    // Owner configures valid retry policy, non-owner is rejected with 403, reset restores defaults
    findUniqueMock.mockResolvedValue({
      id: "sub-1",
      label: "Owner Sub",
      url: "https://partner.example.com/hooks",
      ownerAddress: OWNER_ADDR,
      topics: ["all"],
      status: "active",
      webhookSchemaVersion: 2,
    });

    const forbiddenRes = await request(app)
      .put("/api/webhooks/subscriptions/sub-1/retry-policy")
      .set("x-test-wallet", OTHER_ADDR)
      .send({ retryCount: 3, backoffMs: 500 });
    expect(forbiddenRes.status).toBe(403);

    const okRes = await request(app)
      .put("/api/webhooks/subscriptions/sub-1/retry-policy")
      .set("x-test-wallet", OWNER_ADDR)
      .send({ retryCount: 3, backoffMs: 500 });
    expect(okRes.status).toBe(200);
    expect(okRes.body.retryPolicy).toEqual({
      retryCount: 3,
      totalAttempts: 4,
      backoffMs: 500,
      isCustom: true,
    });
    expect(okRes.body.scheduleMs).toEqual([500, 1_000, 2_000]);

    const resetRes = await request(app)
      .delete("/api/webhooks/subscriptions/sub-1/retry-policy")
      .set("x-test-wallet", OWNER_ADDR);
    expect(resetRes.status).toBe(200);
    expect(resetRes.body.retryPolicy.isCustom).toBe(false);
    expect(resetRes.body.retryPolicy.backoffMs).toBe(getWebhookRetryPlatformLimits().defaultBackoffMs);
    clearSubscriptionRetryConfig("sub-1");
  });
});
