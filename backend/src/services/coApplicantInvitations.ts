// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { createHash, randomBytes } from "crypto";
import { StrKey } from "@stellar/stellar-sdk";
import { prisma } from "./db.js";
import { encrypt } from "../utils/crypto.js";
import { sendGridSend } from "./sendgrid.js";
import { queueNotification } from "./notification.js";

const INVITATION_TTL_MS = 7 * 24 * 60 * 60 * 1000;

export class CoApplicantInvitationError extends Error {
  constructor(
    public readonly code: string,
    message: string,
    public readonly status: number
  ) {
    super(message);
  }
}

export interface CreateCoApplicantInvitationInput {
  loanApplicationId: string;
  inviterAddress: string;
  email?: unknown;
  phone?: unknown;
  now?: Date;
}

function normalizeContact(input: CreateCoApplicantInvitationInput): {
  contactType: "EMAIL" | "PHONE";
  contact: string;
} {
  if (input.email !== undefined && input.phone !== undefined) {
    throw new CoApplicantInvitationError("invalid_contact", "Provide either email or phone, not both", 400);
  }
  if (input.email !== undefined) {
    if (typeof input.email !== "string" || input.email.length > 254) {
      throw new CoApplicantInvitationError("invalid_contact", "email must be a valid email address", 400);
    }
    const email = input.email.trim().toLowerCase();
    if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email)) {
      throw new CoApplicantInvitationError("invalid_contact", "email must be a valid email address", 400);
    }
    return { contactType: "EMAIL", contact: email };
  }
  if (input.phone !== undefined) {
    if (typeof input.phone !== "string") {
      throw new CoApplicantInvitationError("invalid_contact", "phone must be a valid international number", 400);
    }
    const phone = input.phone.replace(/[()\s.-]/g, "");
    if (!/^\+[1-9]\d{6,14}$/.test(phone)) {
      throw new CoApplicantInvitationError("invalid_contact", "phone must be a valid international number", 400);
    }
    return { contactType: "PHONE", contact: phone };
  }
  throw new CoApplicantInvitationError("invalid_contact", "email or phone is required", 400);
}

function escapeHtml(value: string): string {
  return value.replace(/[&<>"']/g, (character) => ({
    "&": "&amp;",
    "<": "&lt;",
    ">": "&gt;",
    "\"": "&quot;",
    "'": "&#39;",
  })[character] as string);
}

export async function createCoApplicantInvitation(
  input: CreateCoApplicantInvitationInput
): Promise<{ id: string; expiresAt: Date }> {
  const { contactType, contact } = normalizeContact(input);
  const loan = await prisma.loanApplication.findFirst({
    where: { id: input.loanApplicationId, deletedAt: null },
    include: { applicant: { select: { stellarAddress: true } } },
  });
  if (!loan) {
    throw new CoApplicantInvitationError("loan_not_found", "Loan application not found", 404);
  }
  if (loan.applicant.stellarAddress !== input.inviterAddress) {
    throw new CoApplicantInvitationError("not_application_owner", "Only the primary applicant can invite a co-applicant", 403);
  }
  if (loan.status !== "Draft") {
    throw new CoApplicantInvitationError("application_not_draft", "Joint applications must remain a draft until the co-applicant submits", 409);
  }

  const now = input.now ?? new Date();
  const expiresAt = new Date(now.getTime() + INVITATION_TTL_MS);
  const token = randomBytes(32).toString("hex");
  const tokenHash = createHash("sha256").update(token).digest("hex");
  const prior = await prisma.coApplicantInvitation.findUnique({
    where: { loanApplicationId: input.loanApplicationId },
    select: { id: true, status: true },
  });
  if (prior?.status === "SUBMITTED") {
    throw new CoApplicantInvitationError("co_applicant_already_submitted", "The co-applicant section has already been submitted", 409);
  }

  const invitation = prior
    ? await prisma.coApplicantInvitation.update({
        where: { id: prior.id },
        data: {
          contactType,
          contactEnc: encrypt(contact),
          tokenHash,
          status: "INVITED",
          invitedByAddress: input.inviterAddress,
          submittedByWallet: null,
          sectionDataEnc: null,
          expiresAt,
          submittedAt: null,
        },
        select: { id: true, expiresAt: true },
      })
    : await prisma.coApplicantInvitation.create({
        data: {
          loanApplicationId: input.loanApplicationId,
          contactType,
          contactEnc: encrypt(contact),
          tokenHash,
          invitedByAddress: input.inviterAddress,
          expiresAt,
        },
        select: { id: true, expiresAt: true },
      });

  const frontendBaseUrl = process.env.FRONTEND_BASE_URL || "http://localhost:3000";
  const invitationUrl = `${frontendBaseUrl.replace(/\/+$/, "")}/co-applicant/complete?token=${token}`;
  const sent = contactType === "EMAIL"
    ? await sendGridSend({
        to: contact,
        subject: "Invitation to complete a joint loan application",
        html: `<p>You have been invited to complete your own section of a joint loan application.</p><p><a href="${escapeHtml(invitationUrl)}">Complete your section</a></p><p>This link expires in 7 days and can only be used once.</p>`,
      })
    : await queueNotification(
        contact,
        "SMS",
        `You are invited to complete your own section of a joint loan application: ${invitationUrl} (expires in 7 days).`
      ).then(() => true);

  if (!sent) {
    throw new CoApplicantInvitationError("invitation_delivery_failed", "The invitation could not be delivered", 502);
  }
  return invitation;
}

export async function submitCoApplicantSection(
  rawToken: unknown,
  walletAddress: string,
  section: unknown,
  now: Date = new Date()
): Promise<{ loanApplicationId: string; submittedByWallet: string; submittedAt: Date }> {
  if (typeof rawToken !== "string" || !/^[0-9a-f]{64}$/i.test(rawToken)) {
    throw new CoApplicantInvitationError("invalid_invitation", "Invitation token is invalid or expired", 404);
  }
  if (!StrKey.isValidEd25519PublicKey(walletAddress)) {
    throw new CoApplicantInvitationError("invalid_wallet", "Authenticated wallet address is invalid", 400);
  }
  if (
    !section ||
    typeof section !== "object" ||
    Array.isArray(section) ||
    Object.keys(section).length === 0 ||
    Buffer.byteLength(JSON.stringify(section), "utf8") > 32_768
  ) {
    throw new CoApplicantInvitationError("invalid_section", "section must be a non-empty object no larger than 32 KB", 400);
  }

  const tokenHash = createHash("sha256").update(rawToken).digest("hex");
  const invitation = await prisma.coApplicantInvitation.findUnique({
    where: { tokenHash },
    include: { loanApplication: { select: { id: true, status: true } } },
  });
  if (!invitation) {
    throw new CoApplicantInvitationError("invalid_invitation", "Invitation token is invalid or expired", 404);
  }
  if (invitation.expiresAt <= now) {
    await prisma.coApplicantInvitation.updateMany({
      where: { id: invitation.id, status: "INVITED" },
      data: { status: "EXPIRED" },
    });
    throw new CoApplicantInvitationError("invitation_expired", "Invitation token is invalid or expired", 410);
  }
  if (invitation.status !== "INVITED" || invitation.loanApplication.status !== "Draft") {
    throw new CoApplicantInvitationError("invitation_unavailable", "Invitation has already been used or the application is no longer a draft", 409);
  }
  if (walletAddress === invitation.invitedByAddress) {
    throw new CoApplicantInvitationError("separate_session_required", "The primary applicant cannot submit the co-applicant section", 403);
  }

  const submittedAt = now;
  await prisma.$transaction(async (tx: any) => {
    const claimed = await tx.coApplicantInvitation.updateMany({
      where: { id: invitation.id, status: "INVITED", expiresAt: { gt: now } },
      data: {
        status: "SUBMITTED",
        submittedByWallet: walletAddress,
        sectionDataEnc: encrypt(JSON.stringify(section)),
        submittedAt,
      },
    });
    if (claimed.count !== 1) {
      throw new CoApplicantInvitationError("invitation_unavailable", "Invitation has already been used or expired", 409);
    }
    const completed = await tx.loanApplication.updateMany({
      where: { id: invitation.loanApplicationId, status: "Draft" },
      data: { status: "Pending", statusUpdatedAt: submittedAt, version: { increment: 1 } },
    });
    if (completed.count !== 1) {
      throw new CoApplicantInvitationError("application_not_draft", "Loan application is no longer a draft", 409);
    }
    await tx.auditLog.create({
      data: {
        action: "loan_application.co_applicant_submitted",
        actorAddress: walletAddress,
        metadata: {
          loanApplicationId: invitation.loanApplicationId,
          invitationId: invitation.id,
          previousStatus: "Draft",
          newStatus: "Pending",
          submittedAt: submittedAt.toISOString(),
        },
      },
    });
  });

  return {
    loanApplicationId: invitation.loanApplicationId,
    submittedByWallet: walletAddress,
    submittedAt,
  };
}
