// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Loan servicing transfer between originators (issue #693).
 *
 * An admin schedules a transfer with an effective date in the future. The
 * borrower and the loan's investors are notified straight away, so they hear
 * about the new servicer before it takes effect, and the borrower gets a
 * second reminder shortly before the effective date if it has not yet
 * occurred (issue #1180). The scheduler then applies due transfers, updating
 * the loan's servicer of record. Every transfer is kept in
 * LoanServicingTransfer, so prior servicers stay queryable.
 */

import { StrKey } from "@stellar/stellar-sdk";
import { prisma, createInAppNotification } from "./db.js";
import { isServicerOnboardingComplete } from "./servicerOnboarding.js";
import { logAudit } from "./audit.js";
import { getEmailTranslator } from "../i18n/emailI18n.js";
import { resolveCommunicationLanguage } from "./applicantLanguage.js";
import logger from "../utils/logger.js";

/** How many days before the effective date the borrower gets a second reminder. */
export const SERVICING_TRANSFER_REMINDER_LEAD_DAYS = 3;
const DAY_MS = 86_400_000;

/** Loan statuses that have servicing rights worth transferring. */
export const SERVICEABLE_STATUSES = ["Approved", "Disbursing", "Repaying"];

export class ServicingTransferError extends Error {
  constructor(
    public readonly code: string,
    message: string,
    public readonly httpStatus = 400
  ) {
    super(message);
  }
}

export interface InitiateServicingTransferInput {
  loanId: string;
  toServicer: unknown;
  toServicerContact: unknown;
  effectiveDate: unknown;
  reason: unknown;
  /** What changes for the borrower's payment method; omit when nothing does. */
  paymentMethodChange?: unknown;
  investorAddresses?: unknown;
  initiatedBy: string;
  ipAddress?: string;
}

function requireText(value: unknown, field: string): string {
  if (typeof value !== "string" || value.trim().length === 0) {
    throw new ServicingTransferError("missing_field", `${field} is required`);
  }
  return value.trim();
}

function optionalText(value: unknown, field: string): string | null {
  if (value === undefined || value === null) return null;
  if (typeof value !== "string") {
    throw new ServicingTransferError("invalid_field", `${field} must be a string`);
  }
  return value.trim() || null;
}

function parseInvestorAddresses(value: unknown): string[] {
  if (value === undefined || value === null) return [];
  if (!Array.isArray(value)) {
    throw new ServicingTransferError("invalid_field", "investorAddresses must be an array");
  }
  for (const address of value) {
    if (typeof address !== "string" || !StrKey.isValidEd25519PublicKey(address)) {
      throw new ServicingTransferError(
        "invalid_field",
        "investorAddresses must contain Stellar G-addresses"
      );
    }
  }
  return [...new Set(value as string[])];
}

export async function initiateServicingTransfer(input: InitiateServicingTransferInput) {
  const toServicer = requireText(input.toServicer, "toServicer");
  const toServicerContact = requireText(input.toServicerContact, "toServicerContact");
  const reason = requireText(input.reason, "reason");
  const paymentMethodChange = optionalText(input.paymentMethodChange, "paymentMethodChange");
  const investorAddresses = parseInvestorAddresses(input.investorAddresses);

  const effectiveDate = new Date(String(input.effectiveDate ?? ""));
  if (Number.isNaN(effectiveDate.getTime())) {
    throw new ServicingTransferError("invalid_field", "effectiveDate must be a valid date");
  }
  if (effectiveDate.getTime() <= Date.now()) {
    throw new ServicingTransferError(
      "invalid_field",
      "effectiveDate must be in the future so borrower and investors are notified first"
    );
  }

  const loan = await prisma.loanApplication.findFirst({
    where: { id: input.loanId, deletedAt: null },
    include: { applicant: { select: { stellarAddress: true } } },
  });
  if (!loan) {
    throw new ServicingTransferError("not_found", "Loan application not found", 404);
  }
  if (!SERVICEABLE_STATUSES.includes(loan.status)) {
    throw new ServicingTransferError(
      "loan_not_active",
      `Servicing can only be transferred for active loans (status is ${loan.status})`,
      409
    );
  }
  if (loan.servicer === toServicer) {
    throw new ServicingTransferError("same_servicer", "Loan is already serviced by toServicer", 409);
  }
  if (!isServicerOnboardingComplete(toServicer)) {
    throw new ServicingTransferError(
      "servicer_onboarding_incomplete",
      "Target servicer has not completed all required onboarding checklist steps",
      409
    );
  }

  const pending = await prisma.loanServicingTransfer.findFirst({
    where: { loanApplicationId: loan.id, status: "SCHEDULED" },
  });
  if (pending) {
    throw new ServicingTransferError(
      "transfer_already_scheduled",
      "A servicing transfer is already scheduled for this loan",
      409
    );
  }

  const transfer = await prisma.loanServicingTransfer.create({
    data: {
      loanApplicationId: loan.id,
      fromServicer: loan.servicer,
      fromServicerContact: loan.servicerContact,
      toServicer,
      toServicerContact,
      effectiveDate,
      reason,
      paymentMethodChange,
      initiatedBy: input.initiatedBy,
      // Snapshot for the servicer performance scorecard (issue #1099): this
      // loan's missed-payment count at the instant of transfer is the line
      // that splits "under the old servicer" from "under the new one."
      missedPaymentsAtTransfer: loan.missedPayments,
    },
  });

  await notifyServicingTransfer(
    {
      loanId: loan.id,
      borrowerAddress: loan.applicant.stellarAddress,
      principal: loan.principal,
      interestRateBps: loan.interestRateBps,
      transferId: transfer.id,
      toServicer,
      toServicerContact,
      effectiveDate,
      paymentMethodChange,
    },
    investorAddresses
  );

  const notified = await prisma.loanServicingTransfer.update({
    where: { id: transfer.id },
    data: { notifiedAt: new Date() },
  });

  logAudit({
    action: "LOAN_SERVICING_TRANSFER_SCHEDULED",
    actorAddress: input.initiatedBy,
    ipAddress: input.ipAddress,
    metadata: {
      loanId: loan.id,
      transferId: transfer.id,
      fromServicer: loan.servicer,
      toServicer,
      effectiveDate: effectiveDate.toISOString(),
      notifiedInvestors: investorAddresses.length,
    },
  });

  return notified;
}

interface TransferNotice {
  loanId: string;
  borrowerAddress: string;
  principal: number;
  interestRateBps: number;
  transferId: string;
  toServicer: string;
  toServicerContact: string;
  effectiveDate: Date;
  paymentMethodChange: string | null;
}

/** The "what happens to my payment method" line, in the borrower's language. */
function paymentMethodLine(t: ReturnType<typeof getEmailTranslator>, paymentMethodChange: string | null) {
  return paymentMethodChange
    ? t("servicing_transfer_payment_changed", { details: paymentMethodChange })
    : t("servicing_transfer_payment_unchanged");
}

async function notifyServicingTransfer(notice: TransferNotice, investorAddresses: string[]) {
  const date = notice.effectiveDate.toISOString().slice(0, 10);
  const terms = `principal ${notice.principal}, interest rate ${notice.interestRateBps / 100}%`;
  const metadata = {
    type: "LOAN_SERVICING_TRANSFER",
    loanId: notice.loanId,
    transferId: notice.transferId,
    toServicer: notice.toServicer,
    toServicerContact: notice.toServicerContact,
    effectiveDate: notice.effectiveDate.toISOString(),
  };

  // The borrower's notice is written in their stored language (issue #1179).
  const t = getEmailTranslator(await resolveCommunicationLanguage(notice.borrowerAddress));
  await createInAppNotification({
    walletAddress: notice.borrowerAddress,
    title: t("servicing_transfer_title"),
    message:
      t("servicing_transfer_body", {
        date,
        servicer: notice.toServicer,
        loanId: notice.loanId,
        contact: notice.toServicerContact,
        principal: notice.principal,
        rate: notice.interestRateBps / 100,
      }) +
      " " +
      paymentMethodLine(t, notice.paymentMethodChange),
    variant: "info",
    metadata: { ...metadata, role: "borrower", paymentMethodChange: notice.paymentMethodChange },
  });

  for (const walletAddress of investorAddresses.filter((a) => a !== notice.borrowerAddress)) {
    await createInAppNotification({
      walletAddress,
      title: "Servicer change for a loan you fund",
      message:
        `From ${date}, ${notice.toServicer} will service loan ${notice.loanId}. ` +
        `Contact: ${notice.toServicerContact}. Loan terms do not change (${terms}).`,
      variant: "info",
      metadata: { ...metadata, role: "investor" },
    });
  }
}

/**
 * Sends the second borrower notice for every scheduled transfer that is about
 * to take effect: its effective date is still ahead, within
 * SERVICING_TRANSFER_REMINDER_LEAD_DAYS, and no reminder has gone out yet.
 * A transfer whose first notice was itself sent inside that window is skipped
 * — the borrower has only just been told. Each transfer is reminded once.
 */
export async function sendServicingTransferReminders(now: Date = new Date()): Promise<number> {
  const windowEnd = new Date(now.getTime() + SERVICING_TRANSFER_REMINDER_LEAD_DAYS * DAY_MS);
  const upcoming = await prisma.loanServicingTransfer.findMany({
    where: {
      status: "SCHEDULED",
      reminderSentAt: null,
      effectiveDate: { gt: now, lte: windowEnd },
    },
    include: { loanApplication: { include: { applicant: { select: { stellarAddress: true } } } } },
    orderBy: { effectiveDate: "asc" },
  });

  let sent = 0;
  for (const transfer of upcoming) {
    const windowStart = new Date(transfer.effectiveDate.getTime() - SERVICING_TRANSFER_REMINDER_LEAD_DAYS * DAY_MS);
    if (transfer.notifiedAt && transfer.notifiedAt > windowStart) continue;

    const borrowerAddress = transfer.loanApplication.applicant.stellarAddress;
    const t = getEmailTranslator(await resolveCommunicationLanguage(borrowerAddress));
    await createInAppNotification({
      walletAddress: borrowerAddress,
      title: t("servicing_transfer_reminder_title"),
      message:
        t("servicing_transfer_reminder_body", {
          date: transfer.effectiveDate.toISOString().slice(0, 10),
          servicer: transfer.toServicer,
          loanId: transfer.loanApplicationId,
          contact: transfer.toServicerContact,
        }) +
        " " +
        paymentMethodLine(t, transfer.paymentMethodChange),
      variant: "warning",
      metadata: {
        type: "LOAN_SERVICING_TRANSFER_REMINDER",
        role: "borrower",
        loanId: transfer.loanApplicationId,
        transferId: transfer.id,
        toServicer: transfer.toServicer,
        toServicerContact: transfer.toServicerContact,
        effectiveDate: transfer.effectiveDate.toISOString(),
        paymentMethodChange: transfer.paymentMethodChange,
      },
    });
    await prisma.loanServicingTransfer.update({
      where: { id: transfer.id },
      data: { reminderSentAt: now },
    });
    sent += 1;
  }

  if (sent > 0) {
    logger.info(`[loan-servicing] sent ${sent} servicing transfer reminder(s)`);
  }
  return sent;
}

/**
 * Applies every scheduled transfer whose effective date has passed: the loan's
 * servicer of record is updated and the transfer is marked completed.
 */
export async function applyDueServicingTransfers(now: Date = new Date()): Promise<number> {
  const due = await prisma.loanServicingTransfer.findMany({
    where: { status: "SCHEDULED", effectiveDate: { lte: now } },
    orderBy: { effectiveDate: "asc" },
  });

  for (const transfer of due) {
    await prisma.$transaction([
      prisma.loanApplication.update({
        where: { id: transfer.loanApplicationId },
        data: { servicer: transfer.toServicer, servicerContact: transfer.toServicerContact, version: { increment: 1 } },
      }),
      prisma.loanServicingTransfer.update({
        where: { id: transfer.id },
        data: { status: "COMPLETED", completedAt: now },
      }),
    ]);

    logAudit({
      action: "LOAN_SERVICING_TRANSFER_COMPLETED",
      actorAddress: transfer.initiatedBy,
      metadata: {
        loanId: transfer.loanApplicationId,
        transferId: transfer.id,
        fromServicer: transfer.fromServicer,
        toServicer: transfer.toServicer,
      },
    });
  }

  if (due.length > 0) {
    logger.info(`[loan-servicing] applied ${due.length} servicing transfer(s)`);
  }
  return due.length;
}

/** Current servicer plus the full transfer history, oldest first. */
export async function getServicingHistory(loanId: string) {
  const loan = await prisma.loanApplication.findFirst({
    where: { id: loanId, deletedAt: null },
    select: {
      id: true,
      servicer: true,
      servicerContact: true,
      servicingTransfers: { orderBy: { createdAt: "asc" } },
    },
  });
  if (!loan) return null;

  return {
    loanId: loan.id,
    servicer: loan.servicer,
    servicerContact: loan.servicerContact,
    transfers: loan.servicingTransfers,
  };
}
