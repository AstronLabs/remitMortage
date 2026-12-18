// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Phone number verification by one-time SMS code (issue #1175).
 *
 * A phone number is unverified until the applicant confirms a code sent to it.
 * SMS reminders and step-up codes only go to a verified number. Code requests
 * are rate-limited per number so the endpoint cannot be used to flood a phone.
 */

import { createHmac, randomInt, timingSafeEqual } from "node:crypto";
import { prisma } from "./db.js";
import logger from "../utils/logger.js";

export const PHONE_CODE_TTL_MS = 10 * 60 * 1000;
export const PHONE_CODE_MAX_ATTEMPTS = 5;
export const PHONE_CODE_RESEND_INTERVAL_MS = 60 * 1000;
export const PHONE_CODE_MAX_REQUESTS_PER_WINDOW = 3;
export const PHONE_CODE_REQUEST_WINDOW_MS = 60 * 60 * 1000;

const E164 = /^\+[1-9]\d{7,14}$/;

export type PhoneVerificationErrorCode =
  | "invalid_phone"
  | "rate_limited"
  | "no_pending_code"
  | "code_expired"
  | "invalid_code"
  | "too_many_attempts";

export class PhoneVerificationError extends Error {
  constructor(
    public readonly code: PhoneVerificationErrorCode,
    message: string,
    public readonly retryAfterSeconds?: number
  ) {
    super(message);
    this.name = "PhoneVerificationError";
  }
}

/** Strips formatting and requires E.164 (`+` and 8-15 digits). */
export function normalizePhone(raw: unknown): string {
  const phone = typeof raw === "string" ? raw.replace(/[\s().-]/g, "") : "";
  if (!E164.test(phone)) {
    throw new PhoneVerificationError("invalid_phone", "phone must be in international format, e.g. +14155550123");
  }
  return phone;
}

/** True only for a number that completed code verification and has not changed since. */
export function isPhoneVerified(
  preference: { phone?: string | null; verifiedPhone?: string | null; phoneVerifiedAt?: Date | null } | null | undefined
): boolean {
  return Boolean(
    preference?.phone &&
      preference.phoneVerifiedAt &&
      preference.verifiedPhone === preference.phone
  );
}

function hashCode(phone: string, code: string): string {
  const secret = process.env.JWT_SECRET || "default_jwt_secret";
  return createHmac("sha256", secret).update(`${phone}:${code}`).digest("hex");
}

/**
 * Sends a one-time code by SMS. Never logs the message body, since the body
 * is the secret. Simulated provider, same as the notification SMS dispatcher.
 */
export async function sendOneTimeCodeSms(recipient: string, content: string): Promise<boolean> {
  void content;
  logger.info(`[SMS Dispatcher] Sending one-time code to ${recipient.slice(0, 3)}***${recipient.slice(-2)}`);
  return true;
}

/**
 * Issues and sends a verification code. Throws `rate_limited` when the number
 * was asked for too recently or too often, whoever is asking.
 */
export async function requestPhoneVerification(
  stellarAddress: string,
  rawPhone: unknown,
  now: Date = new Date()
): Promise<{ expiresAt: Date }> {
  const phone = normalizePhone(rawPhone);

  const recent = await prisma.phoneVerification.findMany({
    where: { phone, createdAt: { gt: new Date(now.getTime() - PHONE_CODE_REQUEST_WINDOW_MS) } },
    orderBy: { createdAt: "desc" },
    select: { createdAt: true },
  });
  if (recent.length > 0) {
    const sinceLast = now.getTime() - recent[0].createdAt.getTime();
    if (sinceLast < PHONE_CODE_RESEND_INTERVAL_MS) {
      throw new PhoneVerificationError(
        "rate_limited",
        "A code was sent to this number moments ago",
        Math.ceil((PHONE_CODE_RESEND_INTERVAL_MS - sinceLast) / 1000)
      );
    }
  }
  if (recent.length >= PHONE_CODE_MAX_REQUESTS_PER_WINDOW) {
    const oldest = recent[PHONE_CODE_MAX_REQUESTS_PER_WINDOW - 1].createdAt.getTime();
    throw new PhoneVerificationError(
      "rate_limited",
      "Too many verification codes requested for this number",
      Math.ceil((oldest + PHONE_CODE_REQUEST_WINDOW_MS - now.getTime()) / 1000)
    );
  }

  const code = randomInt(0, 1_000_000).toString().padStart(6, "0");
  const expiresAt = new Date(now.getTime() + PHONE_CODE_TTL_MS);
  await prisma.phoneVerification.create({
    data: { stellarAddress, phone, codeHash: hashCode(phone, code), expiresAt, createdAt: now },
  });
  await sendOneTimeCodeSms(phone, `Your RemitMortgage verification code is ${code}. It expires in 10 minutes.`);
  return { expiresAt };
}

/** Confirms the latest code for this number and marks the number verified. */
export async function confirmPhoneVerification(
  stellarAddress: string,
  rawPhone: unknown,
  code: unknown,
  now: Date = new Date()
): Promise<{ phone: string; verifiedAt: Date }> {
  const phone = normalizePhone(rawPhone);

  const pending = await prisma.phoneVerification.findFirst({
    where: { stellarAddress, phone, consumedAt: null },
    orderBy: { createdAt: "desc" },
  });
  if (!pending) {
    throw new PhoneVerificationError("no_pending_code", "No verification code was requested for this number");
  }
  if (now.getTime() > pending.expiresAt.getTime()) {
    throw new PhoneVerificationError("code_expired", "The verification code has expired; request a new one");
  }
  if (pending.attempts >= PHONE_CODE_MAX_ATTEMPTS) {
    throw new PhoneVerificationError("too_many_attempts", "Too many incorrect attempts; request a new code");
  }

  const supplied = Buffer.from(hashCode(phone, typeof code === "string" ? code.trim() : ""));
  const expected = Buffer.from(pending.codeHash);
  if (supplied.length !== expected.length || !timingSafeEqual(supplied, expected)) {
    await prisma.phoneVerification.update({ where: { id: pending.id }, data: { attempts: { increment: 1 } } });
    throw new PhoneVerificationError("invalid_code", "The verification code is incorrect");
  }

  await prisma.phoneVerification.update({ where: { id: pending.id }, data: { consumedAt: now } });

  const applicant = await prisma.applicant.upsert({
    where: { stellarAddress },
    update: {},
    create: { stellarAddress },
  });
  await prisma.notificationPreference.upsert({
    where: { applicantId: applicant.id },
    update: { phone, verifiedPhone: phone, phoneVerifiedAt: now },
    create: { applicantId: applicant.id, phone, verifiedPhone: phone, phoneVerifiedAt: now },
  });
  return { phone, verifiedAt: now };
}

/**
 * Sends a step-up code by SMS, but only to a verified number. Returns false
 * (and sends nothing) when the applicant has no verified phone.
 */
export async function sendStepUpCodeSms(stellarAddress: string, code: string): Promise<boolean> {
  const applicant = await prisma.applicant.findUnique({
    where: { stellarAddress },
    select: { notificationPreference: true },
  });
  const preference = applicant?.notificationPreference;
  if (!preference?.phone || !isPhoneVerified(preference)) return false;
  return sendOneTimeCodeSms(preference.phone, `Your RemitMortgage sign-in code is ${code}.`);
}
