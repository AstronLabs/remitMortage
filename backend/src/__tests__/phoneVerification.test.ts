// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Phone number verification by one-time SMS code (issue #1175).
 */

import express from "express";
import request from "supertest";

type Row = {
  id: string;
  stellarAddress: string;
  phone: string;
  codeHash: string;
  attempts: number;
  expiresAt: Date;
  consumedAt: Date | null;
  createdAt: Date;
};

const state: {
  rows: Row[];
  prefs: Map<string, any>;
  sms: Array<{ to: string; body: string }>;
} = { rows: [], prefs: new Map(), sms: [] };

jest.mock("../services/db.js", () => ({
  prisma: {
    phoneVerification: {
      findMany: jest.fn(async ({ where }: any) =>
        state.rows
          .filter((r) => r.phone === where.phone && r.createdAt > where.createdAt.gt)
          .sort((a, b) => b.createdAt.getTime() - a.createdAt.getTime())
      ),
      findFirst: jest.fn(async ({ where }: any) =>
        state.rows
          .filter((r) => r.stellarAddress === where.stellarAddress && r.phone === where.phone && r.consumedAt === null)
          .sort((a, b) => b.createdAt.getTime() - a.createdAt.getTime())[0] ?? null
      ),
      create: jest.fn(async ({ data }: any) => {
        const row = { id: `v${state.rows.length}`, attempts: 0, consumedAt: null, ...data };
        state.rows.push(row);
        return row;
      }),
      update: jest.fn(async ({ where, data }: any) => {
        const row = state.rows.find((r) => r.id === where.id)!;
        if (data.attempts?.increment) row.attempts += data.attempts.increment;
        if (data.consumedAt) row.consumedAt = data.consumedAt;
        return row;
      }),
    },
    applicant: {
      upsert: jest.fn(async ({ where }: any) => ({ id: `id-${where.stellarAddress}` })),
      findUnique: jest.fn(async ({ where }: any) => ({
        notificationPreference: state.prefs.get(where.stellarAddress) ?? null,
      })),
    },
    notificationPreference: {
      upsert: jest.fn(async ({ where, update, create }: any) => {
        const key = where.applicantId.replace("id-", "");
        const next = { ...(state.prefs.get(key) ?? create), ...update };
        state.prefs.set(key, next);
        return next;
      }),
    },
  },
  getNotificationPreference: jest.fn(),
  upsertNotificationPreference: jest.fn(),
}));

jest.mock("node:crypto", () => ({
  ...jest.requireActual("node:crypto"),
  randomInt: () => 424242,
}));
jest.mock("../services/notification.js", () => ({ dispatchMaturityAlerts: jest.fn() }));

import {
  confirmPhoneVerification,
  isPhoneVerified,
  normalizePhone,
  PHONE_CODE_MAX_ATTEMPTS,
  PHONE_CODE_MAX_REQUESTS_PER_WINDOW,
  PHONE_CODE_REQUEST_WINDOW_MS,
  PHONE_CODE_RESEND_INTERVAL_MS,
  PHONE_CODE_TTL_MS,
  PhoneVerificationError,
  requestPhoneVerification,
  sendStepUpCodeSms,
} from "../services/phoneVerification.js";
import { notificationsRouter } from "../routes/notifications.js";
import logger from "../utils/logger.js";

const ADDRESS = "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF";
const PHONE = "+14155550123";
const T0 = new Date("2026-06-01T12:00:00Z");

/** The code the mocked generator issues, i.e. what the SMS would carry. */
function codeFor(_phone: string): string {
  return "424242";
}

beforeEach(() => {
  state.rows = [];
  state.prefs = new Map();
  jest.spyOn(logger, "info").mockImplementation((() => logger) as any);
});

afterEach(() => jest.restoreAllMocks());

describe("phone number format", () => {
  it("normalizes formatting and rejects non-E.164 numbers", () => {
    expect(normalizePhone("+1 (415) 555-0123")).toBe("+14155550123");
    expect(() => normalizePhone("4155550123")).toThrow(PhoneVerificationError);
    expect(() => normalizePhone("+0123")).toThrow(PhoneVerificationError);
    expect(() => normalizePhone(undefined)).toThrow(PhoneVerificationError);
  });
});

describe("verifying a phone number", () => {
  it("marks the number verified once the right code is confirmed", async () => {
    await requestPhoneVerification(ADDRESS, PHONE, T0);
    expect(isPhoneVerified(state.prefs.get(ADDRESS))).toBe(false);

    const code = codeFor(PHONE);
    const result = await confirmPhoneVerification(ADDRESS, PHONE, code, new Date(T0.getTime() + 1000));
    expect(result.phone).toBe(PHONE);
    expect(isPhoneVerified(state.prefs.get(ADDRESS))).toBe(true);
  });

  it("rejects an incorrect code and counts the attempt", async () => {
    await requestPhoneVerification(ADDRESS, PHONE, T0);
    const code = codeFor(PHONE);
    const wrong = code === "000000" ? "000001" : "000000";

    await expect(confirmPhoneVerification(ADDRESS, PHONE, wrong, T0)).rejects.toMatchObject({ code: "invalid_code" });
    expect(state.rows[0].attempts).toBe(1);
    expect(isPhoneVerified(state.prefs.get(ADDRESS))).toBe(false);
  });

  it("locks the code after too many incorrect attempts, even for the right code", async () => {
    await requestPhoneVerification(ADDRESS, PHONE, T0);
    const code = codeFor(PHONE);
    const wrong = code === "000000" ? "000001" : "000000";
    for (let i = 0; i < PHONE_CODE_MAX_ATTEMPTS; i++) {
      await expect(confirmPhoneVerification(ADDRESS, PHONE, wrong, T0)).rejects.toMatchObject({ code: "invalid_code" });
    }
    await expect(confirmPhoneVerification(ADDRESS, PHONE, code, T0)).rejects.toMatchObject({ code: "too_many_attempts" });
    expect(isPhoneVerified(state.prefs.get(ADDRESS))).toBe(false);
  });

  it("rejects an expired code", async () => {
    await requestPhoneVerification(ADDRESS, PHONE, T0);
    const code = codeFor(PHONE);
    await expect(
      confirmPhoneVerification(ADDRESS, PHONE, code, new Date(T0.getTime() + PHONE_CODE_TTL_MS + 1))
    ).rejects.toMatchObject({ code: "code_expired" });
    expect(isPhoneVerified(state.prefs.get(ADDRESS))).toBe(false);
  });

  it("does not accept a code twice", async () => {
    await requestPhoneVerification(ADDRESS, PHONE, T0);
    const code = codeFor(PHONE);
    await confirmPhoneVerification(ADDRESS, PHONE, code, T0);
    await expect(confirmPhoneVerification(ADDRESS, PHONE, code, T0)).rejects.toMatchObject({ code: "no_pending_code" });
  });

  it("treats a changed number as unverified again", async () => {
    await requestPhoneVerification(ADDRESS, PHONE, T0);
    await confirmPhoneVerification(ADDRESS, PHONE, codeFor(PHONE), T0);
    const pref = state.prefs.get(ADDRESS);
    expect(isPhoneVerified(pref)).toBe(true);
    expect(isPhoneVerified({ ...pref, phone: "+14155550999" })).toBe(false);
  });
});

describe("rate limiting code requests", () => {
  it("blocks a second request inside the resend interval", async () => {
    await requestPhoneVerification(ADDRESS, PHONE, T0);
    await expect(
      requestPhoneVerification(ADDRESS, PHONE, new Date(T0.getTime() + 5_000))
    ).rejects.toMatchObject({ code: "rate_limited" });
    expect(state.rows).toHaveLength(1);
  });

  it("caps requests per number per window, whoever asks", async () => {
    for (let i = 0; i < PHONE_CODE_MAX_REQUESTS_PER_WINDOW; i++) {
      await requestPhoneVerification(
        i % 2 ? "GOTHER" : ADDRESS,
        PHONE,
        new Date(T0.getTime() + i * PHONE_CODE_RESEND_INTERVAL_MS)
      );
    }
    const err = await requestPhoneVerification(
      ADDRESS,
      PHONE,
      new Date(T0.getTime() + PHONE_CODE_MAX_REQUESTS_PER_WINDOW * PHONE_CODE_RESEND_INTERVAL_MS)
    ).catch((e) => e);
    expect(err).toBeInstanceOf(PhoneVerificationError);
    expect(err.code).toBe("rate_limited");
    expect(err.retryAfterSeconds).toBeGreaterThan(0);
    expect(state.rows).toHaveLength(PHONE_CODE_MAX_REQUESTS_PER_WINDOW);
  });

  it("allows requests again once the window has passed", async () => {
    for (let i = 0; i < PHONE_CODE_MAX_REQUESTS_PER_WINDOW; i++) {
      await requestPhoneVerification(ADDRESS, PHONE, new Date(T0.getTime() + i * PHONE_CODE_RESEND_INTERVAL_MS));
    }
    await expect(
      requestPhoneVerification(ADDRESS, PHONE, new Date(T0.getTime() + PHONE_CODE_REQUEST_WINDOW_MS + 1))
    ).resolves.toBeDefined();
  });
});

describe("SMS step-up codes", () => {
  it("sends nothing to an unverified number", async () => {
    state.prefs.set(ADDRESS, { phone: PHONE, verifiedPhone: null, phoneVerifiedAt: null });
    expect(await sendStepUpCodeSms(ADDRESS, "123456")).toBe(false);
  });

  it("sends to a verified number", async () => {
    state.prefs.set(ADDRESS, { phone: PHONE, verifiedPhone: PHONE, phoneVerifiedAt: T0 });
    expect(await sendStepUpCodeSms(ADDRESS, "123456")).toBe(true);
  });
});

describe("phone verification routes", () => {
  const app = express().use(express.json()).use("/api/notifications", notificationsRouter);

  it("issues a code (202), then confirms it", async () => {
    const sent = await request(app).post("/api/notifications/phone/verification").send({ address: ADDRESS, phone: PHONE });
    expect(sent.status).toBe(202);
    const confirmed = await request(app)
      .post("/api/notifications/phone/verification/confirm")
      .send({ address: ADDRESS, phone: PHONE, code: codeFor(PHONE) });
    expect(confirmed.status).toBe(200);
    expect(confirmed.body.phone).toBe(PHONE);
  });

  it("returns 429 with Retry-After when rate limited", async () => {
    await request(app).post("/api/notifications/phone/verification").send({ address: ADDRESS, phone: PHONE });
    const again = await request(app).post("/api/notifications/phone/verification").send({ address: ADDRESS, phone: PHONE });
    expect(again.status).toBe(429);
    expect(Number(again.headers["retry-after"])).toBeGreaterThan(0);
  });

  it("returns 400 for a wrong code and a malformed number", async () => {
    await request(app).post("/api/notifications/phone/verification").send({ address: ADDRESS, phone: PHONE });
    const wrong = await request(app)
      .post("/api/notifications/phone/verification/confirm")
      .send({ address: ADDRESS, phone: PHONE, code: "abcdef" });
    expect(wrong.status).toBe(400);
    expect(wrong.body.error).toBe("invalid_code");

    const bad = await request(app).post("/api/notifications/phone/verification").send({ address: ADDRESS, phone: "123" });
    expect(bad.status).toBe(400);
    expect(bad.body.error).toBe("invalid_phone");
  });
});
