// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Applicant preferred language (issue #1179): the applicant stores it, and a
 * communication to them is rendered in it, or in the documented default ("en")
 * when none is set.
 */

import express from "express";
import request from "supertest";

jest.mock("../config.js", () => ({
  loadConfig: () => ({
    smtpHost: "localhost",
    smtpPort: 587,
    smtpUser: "",
    smtpPass: "",
    smtpFrom: "no-reply@test.com",
    kmsKeyVersions: { v1: "1".repeat(64) },
    kmsActiveKeyVersion: "v1",
  }),
}));

jest.mock("../middleware/auth.js", () => ({
  authMiddleware: (req: any, res: any, next: () => void) => {
    const wallet = req.headers["x-wallet"];
    if (!wallet) return res.sendStatus(401);
    req.user = { walletAddress: wallet, network: "stellar" };
    next();
  },
}));

jest.mock("../services/communicationPreferences.js", () => ({
  COMMUNICATION_CATEGORIES: [],
  COMMUNICATION_CHANNELS: [],
  getCommunicationPreferences: jest.fn(),
  updateCommunicationPreferences: jest.fn(),
}));

jest.mock("../services/emailSuppression.js", () => ({ isEmailSuppressed: jest.fn(async () => false) }));

const mockRows: Array<{ id: string; wallet: string; preferredLanguage: string | null }> = [];
const mockQueued: Array<{ content: string }> = [];

jest.mock("../services/db.js", () => ({
  getUserDataExport: jest.fn(),
  processUserDataDeletion: jest.fn(),
  getNotificationPreference: jest.fn(),
  prisma: {
    applicant: {
      findFirst: jest.fn(async ({ where }: any) => {
        const row = mockRows.find((r) => r.wallet === where.stellarAddress);
        return row ? { id: row.id, preferredLanguage: row.preferredLanguage } : null;
      }),
      update: jest.fn(async ({ where, data }: any) => {
        const row = mockRows.find((r) => r.id === where.id)!;
        Object.assign(row, data);
        return row;
      }),
    },
    notification: {
      create: jest.fn(async ({ data }: any) => {
        mockQueued.push({ content: data.content });
        return { id: `n-${mockQueued.length}`, ...data };
      }),
    },
  },
}));

jest.mock("../services/queueService.js", () => ({
  queueService: { addNotificationJob: jest.fn(async () => undefined) },
}));

import { userRouter } from "../routes/user.js";
import { queueNotification } from "../services/notification.js";
import { sendLoanStatusUpdate, transporter } from "../services/email.js";
import { resolveCommunicationLanguage } from "../services/applicantLanguage.js";
import { emailTranslations } from "../i18n/emailTranslations.js";

const app = express();
app.use(express.json());
app.use("/api/user", userRouter);

const WALLET = "GAPPLICANTLANGUAGE";
const OTHER_WALLET = "GNOLANGUAGESET";

let sendMail: jest.SpyInstance;

beforeEach(() => {
  mockRows.length = 0;
  mockQueued.length = 0;
  mockRows.push({ id: "a1", wallet: WALLET, preferredLanguage: null });
  mockRows.push({ id: "a2", wallet: OTHER_WALLET, preferredLanguage: null });
  sendMail = jest.spyOn(transporter, "sendMail").mockResolvedValue({} as never);
});

afterEach(() => sendMail.mockRestore());

/** Queues the loan status email for a wallet and delivers it as the worker would. */
async function queueAndDeliver(wallet: string) {
  await queueNotification(
    "borrower@example.com",
    "EMAIL",
    JSON.stringify({ template: "loan_status_update", loanId: "loan-1", status: "Approved" }),
    0,
    wallet
  );
  const payload = JSON.parse(mockQueued[0].content);
  await sendLoanStatusUpdate("borrower@example.com", payload.loanId, payload.status, payload.locale);
  return { payload, mail: sendMail.mock.calls[0][0] };
}

describe("setting the preference", () => {
  it("stores a supported language, normalised, and reports it back", async () => {
    const res = await request(app)
      .put("/api/user/language-preference")
      .set("x-wallet", WALLET)
      .send({ preferredLanguage: " ES " })
      .expect(200);
    expect(res.body).toMatchObject({ preferredLanguage: "es", effectiveLanguage: "es" });
    expect(mockRows[0].preferredLanguage).toBe("es");

    const read = await request(app).get("/api/user/language-preference").set("x-wallet", WALLET).expect(200);
    expect(read.body.preferredLanguage).toBe("es");
  });

  it("clears the preference with null or a blank value", async () => {
    mockRows[0].preferredLanguage = "fr";
    const res = await request(app)
      .put("/api/user/language-preference")
      .set("x-wallet", WALLET)
      .send({ preferredLanguage: "  " })
      .expect(200);
    expect(res.body).toMatchObject({ preferredLanguage: null, effectiveLanguage: "en" });
    expect(mockRows[0].preferredLanguage).toBeNull();
  });

  it("rejects unsupported or non-string languages and unknown applicants", async () => {
    await request(app).put("/api/user/language-preference").set("x-wallet", WALLET).send({ preferredLanguage: "de" }).expect(400);
    await request(app).put("/api/user/language-preference").set("x-wallet", WALLET).send({ preferredLanguage: 7 }).expect(400);
    await request(app).put("/api/user/language-preference").set("x-wallet", "GUNKNOWN").send({ preferredLanguage: "es" }).expect(404);
    expect(mockRows[0].preferredLanguage).toBeNull();
  });

  it("requires authentication", async () => {
    await request(app).get("/api/user/language-preference").expect(401);
  });
});

describe("rendering a communication", () => {
  it("renders in the applicant's stored language", async () => {
    mockRows[0].preferredLanguage = "es";

    const { payload, mail } = await queueAndDeliver(WALLET);

    expect(payload.locale).toBe("es");
    expect(mail.subject).toBe(emailTranslations.es.loan_status_subject.replace("{{status}}", "Approved"));
    expect(mail.subject).not.toBe(emailTranslations.en.loan_status_subject.replace("{{status}}", "Approved"));
    expect(mail.html).toContain(emailTranslations.es.loan_status_heading);
  });

  it.each(["fr", "pt"])("renders in %s too", async (language) => {
    mockRows[0].preferredLanguage = language;
    const { mail } = await queueAndDeliver(WALLET);
    expect(mail.html).toContain((emailTranslations as any)[language].loan_status_heading);
  });

  it("falls back to the default language (en) when none is stored", async () => {
    const { payload, mail } = await queueAndDeliver(OTHER_WALLET);

    expect(payload.locale).toBe("en");
    expect(mail.subject).toBe(emailTranslations.en.loan_status_subject.replace("{{status}}", "Approved"));
    expect(mail.html).toContain(emailTranslations.en.loan_status_heading);
  });

  it("falls back to the default for an unknown wallet or a stale stored value", async () => {
    expect(await resolveCommunicationLanguage("GUNKNOWN")).toBe("en");
    expect(await resolveCommunicationLanguage(undefined)).toBe("en");
    mockRows[0].preferredLanguage = "klingon";
    expect(await resolveCommunicationLanguage(WALLET)).toBe("en");
  });

  it("keeps a locale the sender set explicitly", async () => {
    mockRows[0].preferredLanguage = "es";
    await queueNotification(
      "borrower@example.com",
      "EMAIL",
      JSON.stringify({ template: "loan_status_update", loanId: "loan-1", status: "Approved", locale: "fr" }),
      0,
      WALLET
    );
    expect(JSON.parse(mockQueued[0].content).locale).toBe("fr");
  });

  it("leaves non-JSON email bodies and non-email channels untouched", async () => {
    mockRows[0].preferredLanguage = "es";
    await queueNotification("borrower@example.com", "EMAIL", "plain text body", 0, WALLET);
    await queueNotification("https://hook.example", "WEBHOOK", JSON.stringify({ event: "x" }), 0, WALLET);
    expect(mockQueued.map((q) => q.content)).toEqual(["plain text body", JSON.stringify({ event: "x" })]);
  });
});
