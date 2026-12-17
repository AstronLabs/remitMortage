// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { runKycExpiryReminderJob } from "../jobs/kycExpiryReminder.js";
import { prisma } from "../services/db.js";
import { sendEmail } from "../services/email.js";

jest.mock("../services/db.js", () => ({
  prisma: {
    kycDocument: {
      updateMany: jest.fn(),
      findMany: jest.fn(),
      update: jest.fn(),
    },
  },
}));

jest.mock("../services/email.js", () => ({
  getBrandedHtml: jest.fn((_subject: string, body: string) => body),
  sendEmail: jest.fn(),
}));

jest.mock("../config.js", () => ({
  loadConfig: jest.fn(() => ({
    kycExpiryReminderFarDays: 30,
    kycExpiryReminderNearDays: 7,
  })),
}));

function kycDoc(overrides: Record<string, unknown> = {}) {
  return {
    id: "doc_1",
    documentId: "storage_key_1",
    applicantId: "applicant_1",
    originalName: "passport.pdf",
    expiresAt: new Date(Date.now() + 20 * 24 * 60 * 60 * 1000),
    applicant: { stellarAddress: "GABCDEF" },
    ...overrides,
  };
}

describe("KYC expiry reminder job (#1095)", () => {
  beforeEach(() => {
    jest.clearAllMocks();
    (prisma.kycDocument.updateMany as jest.Mock).mockResolvedValue({ count: 0 });
    (prisma.kycDocument.update as jest.Mock).mockResolvedValue({});
    (sendEmail as jest.Mock).mockResolvedValue(true);
  });

  it("sends the far reminder only to documents inside the configured far window", async () => {
    (prisma.kycDocument.findMany as jest.Mock)
      .mockResolvedValueOnce([kycDoc()]) // far-window query
      .mockResolvedValueOnce([]); // near-window query

    const summary = await runKycExpiryReminderJob();

    expect(summary.reminded).toBe(1);
    expect(sendEmail).toHaveBeenCalledTimes(1);

    const farWhere = (prisma.kycDocument.findMany as jest.Mock).mock.calls[0]![0].where;
    const farWindowDays = Math.round(
      (farWhere.expiresAt.lte.getTime() - Date.now()) / (1000 * 60 * 60 * 24)
    );
    expect(farWindowDays).toBe(30);
  });

  it("uses an admin-configured threshold rather than a hardcoded 30/7", async () => {
    (jest.requireMock("../config.js").loadConfig as jest.Mock).mockReturnValue({
      kycExpiryReminderFarDays: 45,
      kycExpiryReminderNearDays: 3,
    });
    (prisma.kycDocument.findMany as jest.Mock)
      .mockResolvedValueOnce([])
      .mockResolvedValueOnce([]);

    await runKycExpiryReminderJob();

    const farWhere = (prisma.kycDocument.findMany as jest.Mock).mock.calls[0]![0].where;
    const nearWhere = (prisma.kycDocument.findMany as jest.Mock).mock.calls[1]![0].where;
    const farWindowDays = Math.round(
      (farWhere.expiresAt.lte.getTime() - Date.now()) / (1000 * 60 * 60 * 24)
    );
    const nearWindowDays = Math.round(
      (nearWhere.expiresAt.lte.getTime() - Date.now()) / (1000 * 60 * 60 * 24)
    );
    expect(farWindowDays).toBe(45);
    expect(nearWindowDays).toBe(3);
  });

  it("never queries for documents with no expiry field: the where clause always scopes to a non-null window", async () => {
    (prisma.kycDocument.findMany as jest.Mock)
      .mockResolvedValueOnce([])
      .mockResolvedValueOnce([]);

    await runKycExpiryReminderJob();

    for (const call of (prisma.kycDocument.findMany as jest.Mock).mock.calls) {
      const where = call[0].where;
      // A null expiresAt can never satisfy a gte/lte range, so a document
      // type with no expiry field is never matched by either reminder query.
      expect(where.expiresAt).toEqual(
        expect.objectContaining({ gte: expect.any(Date), lte: expect.any(Date) })
      );
    }
  });

  it("excludes documents whose near reminder was already sent, via the where clause", async () => {
    (prisma.kycDocument.findMany as jest.Mock)
      .mockResolvedValueOnce([]) // far window: nothing due
      .mockResolvedValueOnce([]); // near window: service already filters out reminderSent7d: true

    await runKycExpiryReminderJob();

    const nearWhere = (prisma.kycDocument.findMany as jest.Mock).mock.calls[1]![0].where;
    expect(nearWhere.reminderSent7d).toBe(false);
  });
});
