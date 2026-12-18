// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { Keypair } from "@stellar/stellar-sdk";

const mockInvitationRows = new Map<string, any>();
const mockLoan = {
  id: "loan-1",
  status: "Draft",
  applicant: { stellarAddress: "" },
};
const mockSendGridSend = jest.fn();
const mockQueueNotification = jest.fn();

jest.mock("../services/db.js", () => {
  const findInvitation = jest.fn(async ({ where }: any) => {
    if (where.loanApplicationId) {
      return [...mockInvitationRows.values()].find((row) => row.loanApplicationId === where.loanApplicationId) ?? null;
    }
    const row = mockInvitationRows.get(where.tokenHash);
    return row ? { ...row, loanApplication: { id: mockLoan.id, status: mockLoan.status } } : null;
  });
  const createInvitation = jest.fn(async ({ data }: any) => {
    const row = { id: "invite-1", status: "INVITED", ...data };
    mockInvitationRows.set(row.tokenHash, row);
    return row;
  });
  const updateInvitation = jest.fn(async ({ where, data }: any) => {
    const row = [...mockInvitationRows.values()].find((candidate) => candidate.id === where.id)!;
    mockInvitationRows.delete(row.tokenHash);
    Object.assign(row, data);
    mockInvitationRows.set(row.tokenHash, row);
    return row;
  });
  const updateInvitationMany = jest.fn(async ({ where, data }: any) => {
    const row = [...mockInvitationRows.values()].find((candidate) =>
      candidate.id === where.id &&
      candidate.status === where.status &&
      (!where.expiresAt || candidate.expiresAt > where.expiresAt.gt)
    );
    if (!row) return { count: 0 };
    Object.assign(row, data);
    return { count: 1 };
  });
  const updateLoanMany = jest.fn(async ({ where, data }: any) => {
    if (mockLoan.id !== where.id || mockLoan.status !== where.status) return { count: 0 };
    Object.assign(mockLoan, data, { version: (mockLoan as any).version + 1 });
    return { count: 1 };
  });
  const tx = {
    coApplicantInvitation: { updateMany: updateInvitationMany },
    loanApplication: { updateMany: updateLoanMany },
    auditLog: { create: jest.fn().mockResolvedValue({}) },
  };
  return {
    prisma: {
      loanApplication: {
        findFirst: jest.fn(async ({ where }: any) => where.id === mockLoan.id ? { ...mockLoan } : null),
        updateMany: updateLoanMany,
      },
      coApplicantInvitation: {
        findUnique: findInvitation,
        create: createInvitation,
        update: updateInvitation,
        updateMany: updateInvitationMany,
      },
      $transaction: jest.fn(async (callback: any) => callback(tx)),
    },
  };
});

jest.mock("../services/sendgrid.js", () => ({
  sendGridSend: (...args: unknown[]) => mockSendGridSend(...args),
}));
jest.mock("../services/notification.js", () => ({
  queueNotification: (...args: unknown[]) => mockQueueNotification(...args),
}));

import {
  CoApplicantInvitationError,
  createCoApplicantInvitation,
  submitCoApplicantSection,
} from "../services/coApplicantInvitations.js";

const primary = Keypair.random().publicKey();
const coApplicant = Keypair.random().publicKey();

beforeEach(() => {
  mockInvitationRows.clear();
  mockLoan.status = "Draft";
  mockLoan.applicant.stellarAddress = primary;
  mockSendGridSend.mockReset().mockResolvedValue(true);
  mockQueueNotification.mockReset().mockResolvedValue({ id: "notification-1" });
  process.env.ENCRYPTION_KEY = "11".repeat(32);
});

describe("co-applicant invitation flow", () => {
  it("sends an expiring one-time email invitation and stores no raw token", async () => {
    const invitation = await createCoApplicantInvitation({
      loanApplicationId: "loan-1",
      inviterAddress: primary,
      email: "co@example.test",
    });

    expect(mockSendGridSend).toHaveBeenCalledWith(expect.objectContaining({
      to: "co@example.test",
      subject: expect.stringContaining("joint loan application"),
    }));
    expect(invitation.expiresAt.getTime()).toBeGreaterThan(Date.now());
    const stored = [...mockInvitationRows.values()][0];
    expect(stored.tokenHash).toMatch(/^[a-f0-9]{64}$/);
    expect(mockSendGridSend.mock.calls[0][0].html).not.toContain(stored.tokenHash);
  });

  it("lets a different authenticated wallet submit its own section and then releases the draft", async () => {
    await createCoApplicantInvitation({
      loanApplicationId: "loan-1",
      inviterAddress: primary,
      email: "co@example.test",
    });
    const html = mockSendGridSend.mock.calls[0][0].html as string;
    const token = html.match(/token=([a-f0-9]{64})/)?.[1];
    expect(token).toBeTruthy();
    expect(mockLoan.status).toBe("Draft");

    const result = await submitCoApplicantSection(token, coApplicant, { income: "5000" });

    expect(result).toMatchObject({ loanApplicationId: "loan-1", submittedByWallet: coApplicant });
    expect(mockLoan.status).toBe("Pending");
    const stored = [...mockInvitationRows.values()][0];
    expect(stored.status).toBe("SUBMITTED");
    expect(stored.submittedByWallet).toBe(coApplicant);
    expect(stored.sectionDataEnc).not.toContain("5000");
  });

  it("rejects the primary applicant submitting the co-applicant section", async () => {
    await createCoApplicantInvitation({
      loanApplicationId: "loan-1",
      inviterAddress: primary,
      email: "co@example.test",
    });
    const token = (mockSendGridSend.mock.calls[0][0].html as string).match(/token=([a-f0-9]{64})/)?.[1];

    await expect(submitCoApplicantSection(token, primary, { income: "5000" })).rejects.toMatchObject({
      status: 403,
      code: "separate_session_required",
    });
    expect(mockLoan.status).toBe("Draft");
  });

  it("supports phone invitations through the notification queue", async () => {
    await createCoApplicantInvitation({
      loanApplicationId: "loan-1",
      inviterAddress: primary,
      phone: "+1 (202) 555-0100",
    });
    expect(mockQueueNotification).toHaveBeenCalledWith(
      "+12025550100",
      "SMS",
      expect.stringContaining("/co-applicant/complete?token=")
    );
  });

  it("rejects a repeated submission", async () => {
    await createCoApplicantInvitation({
      loanApplicationId: "loan-1",
      inviterAddress: primary,
      email: "co@example.test",
    });
    const token = (mockSendGridSend.mock.calls[0][0].html as string).match(/token=([a-f0-9]{64})/)?.[1];
    await submitCoApplicantSection(token, coApplicant, { income: "5000" });

    await expect(submitCoApplicantSection(token, coApplicant, { income: "5500" })).rejects.toBeInstanceOf(
      CoApplicantInvitationError
    );
  });
});
