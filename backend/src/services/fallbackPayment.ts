// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Fallback payment method for failed primary repayment attempts (issue #1096).
 *
 * Borrowers register a PRIMARY and optional FALLBACK payment method.
 * collectPayment attempts the primary method first; if it fails and a
 * fallback is registered, it retries once against the fallback before
 * giving up. Either way the borrower is notified which method actually
 * collected the payment, or that both attempts failed.
 */

import { prisma } from "./db.js";
import { logAudit } from "./audit.js";

export const PAYMENT_PROVIDERS = ["STELLAR_WALLET", "BANK_TRANSFER", "CARD"] as const;
export type PaymentProvider = (typeof PAYMENT_PROVIDERS)[number];

export const PAYMENT_METHOD_ROLES = ["PRIMARY", "FALLBACK"] as const;
export type PaymentMethodRole = (typeof PAYMENT_METHOD_ROLES)[number];

export class FallbackPaymentError extends Error {
  constructor(
    public readonly code: string,
    message: string,
    public readonly httpStatus = 400
  ) {
    super(message);
  }
}

export interface SetPaymentMethodInput {
  borrowerAddress: string;
  role: unknown;
  provider: unknown;
  externalRef: unknown;
}

function requireRole(value: unknown): PaymentMethodRole {
  if (typeof value !== "string" || !(PAYMENT_METHOD_ROLES as readonly string[]).includes(value)) {
    throw new FallbackPaymentError(
      "invalid_role",
      `role must be one of: ${PAYMENT_METHOD_ROLES.join(", ")}`
    );
  }
  return value as PaymentMethodRole;
}

function requireProvider(value: unknown): PaymentProvider {
  if (typeof value !== "string" || !(PAYMENT_PROVIDERS as readonly string[]).includes(value)) {
    throw new FallbackPaymentError(
      "invalid_provider",
      `provider must be one of: ${PAYMENT_PROVIDERS.join(", ")}`
    );
  }
  return value as PaymentProvider;
}

function requireExternalRef(value: unknown): string {
  if (typeof value !== "string" || value.trim().length === 0 || value.trim().length > 200) {
    throw new FallbackPaymentError(
      "invalid_external_ref",
      "externalRef is required and must be at most 200 characters"
    );
  }
  return value.trim();
}

/** Borrower registers or replaces their PRIMARY or FALLBACK payment method. */
export async function setPaymentMethod(input: SetPaymentMethodInput) {
  const role = requireRole(input.role);
  const provider = requireProvider(input.provider);
  const externalRef = requireExternalRef(input.externalRef);

  const existing = await (prisma as any).borrowerPaymentMethod.findFirst({
    where: { borrowerAddress: input.borrowerAddress, role },
  });

  const method = existing
    ? await (prisma as any).borrowerPaymentMethod.update({
        where: { id: existing.id },
        data: { provider, externalRef },
      })
    : await (prisma as any).borrowerPaymentMethod.create({
        data: { borrowerAddress: input.borrowerAddress, role, provider, externalRef },
      });

  logAudit({
    action: "PAYMENT_METHOD_SET",
    actorAddress: input.borrowerAddress,
    metadata: { role, provider },
  });

  return method;
}

export async function listPaymentMethods(borrowerAddress: string) {
  return (prisma as any).borrowerPaymentMethod.findMany({
    where: { borrowerAddress },
    orderBy: { role: "asc" },
  });
}

export interface PaymentMethodRecord {
  provider: string;
  externalRef: string;
  role: PaymentMethodRole;
}

export interface CollectPaymentDeps {
  attemptCharge: (method: PaymentMethodRecord, amount: number) => Promise<boolean>;
  notify: (borrowerAddress: string, message: string) => Promise<void>;
}

export interface CollectPaymentResult {
  succeeded: boolean;
  method: PaymentMethodRole | null;
}

/**
 * Attempts to collect `amount` from the borrower's primary payment method.
 * On failure, retries once against the registered fallback (if any) before
 * giving up. Always notifies the borrower which method ultimately collected
 * the payment, or that both attempts failed.
 */
export async function collectPayment(
  borrowerAddress: string,
  amount: number,
  deps: CollectPaymentDeps
): Promise<CollectPaymentResult> {
  const methods: PaymentMethodRecord[] = await (prisma as any).borrowerPaymentMethod.findMany({
    where: { borrowerAddress },
  });
  const primary = methods.find((m) => m.role === "PRIMARY");
  const fallback = methods.find((m) => m.role === "FALLBACK");

  if (!primary) {
    throw new FallbackPaymentError("no_payment_method", "No primary payment method is registered", 409);
  }

  const primaryOk = await deps.attemptCharge(primary, amount);
  if (primaryOk) {
    await deps.notify(borrowerAddress, "Payment collected via your primary payment method.");
    logAudit({ action: "PAYMENT_COLLECTED", actorAddress: borrowerAddress, metadata: { method: "PRIMARY", amount } });
    return { succeeded: true, method: "PRIMARY" };
  }

  if (!fallback) {
    await deps.notify(
      borrowerAddress,
      "Your primary payment method failed and no fallback is registered. Please update your payment details."
    );
    logAudit({ action: "PAYMENT_FAILED", actorAddress: borrowerAddress, metadata: { method: "PRIMARY", amount } });
    return { succeeded: false, method: null };
  }

  const fallbackOk = await deps.attemptCharge(fallback, amount);
  if (fallbackOk) {
    await deps.notify(
      borrowerAddress,
      "Your primary payment method failed. Payment collected via your fallback payment method instead."
    );
    logAudit({ action: "PAYMENT_COLLECTED", actorAddress: borrowerAddress, metadata: { method: "FALLBACK", amount } });
    return { succeeded: true, method: "FALLBACK" };
  }

  await deps.notify(
    borrowerAddress,
    "Both your primary and fallback payment methods failed. Please update your payment details."
  );
  logAudit({ action: "PAYMENT_FAILED", actorAddress: borrowerAddress, metadata: { method: "BOTH", amount } });
  return { succeeded: false, method: null };
}
