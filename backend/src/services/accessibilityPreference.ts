// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Applicant accessibility preference (issue #1202).
 *
 * An optional free-text accommodation (extra time, a communication format,
 * always speaking to a person) that staff see when assisting the applicant.
 * It is encrypted at rest and deliberately kept out of every scoring and
 * underwriting input: `applicantSnapshotFromRecord` and the scoring model
 * never read it.
 */

import { prisma } from "./db.js";
import { decrypt, encrypt } from "../utils/crypto.js";

export const MAX_ACCESSIBILITY_PREFERENCE_LENGTH = 500;

export type ParsedAccessibilityPreference =
  | { ok: true; value: string | null }
  | { ok: false; message: string };

/** Blank or null clears the preference; anything else must be a short string. */
export function parseAccessibilityPreference(raw: unknown): ParsedAccessibilityPreference {
  if (raw === null || raw === undefined) return { ok: true, value: null };
  if (typeof raw !== "string") {
    return { ok: false, message: "accessibilityPreference must be a string or null" };
  }
  const value = raw.trim();
  if (!value) return { ok: true, value: null };
  if (value.length > MAX_ACCESSIBILITY_PREFERENCE_LENGTH) {
    return {
      ok: false,
      message: `accessibilityPreference must be at most ${MAX_ACCESSIBILITY_PREFERENCE_LENGTH} characters`,
    };
  }
  return { ok: true, value };
}

/** Decrypts a stored preference column; null stays null. */
export function readAccessibilityPreference(stored: string | null | undefined): string | null {
  return stored ? decrypt(stored) : null;
}

/** The applicant's preference by wallet, or undefined when no applicant exists. */
export async function getAccessibilityPreferenceByAddress(
  walletAddress: string
): Promise<string | null | undefined> {
  const applicant = await prisma.applicant.findFirst({
    where: { stellarAddress: walletAddress, deletedAt: null },
    select: { accessibilityPreference: true },
  });
  if (!applicant) return undefined;
  return readAccessibilityPreference(applicant.accessibilityPreference);
}

/** The preference staff see for an applicant id, or undefined when not found. */
export async function getAccessibilityPreferenceForApplicant(
  applicantId: string
): Promise<string | null | undefined> {
  const applicant = await prisma.applicant.findFirst({
    where: { id: applicantId, deletedAt: null },
    select: { accessibilityPreference: true },
  });
  if (!applicant) return undefined;
  return readAccessibilityPreference(applicant.accessibilityPreference);
}

/**
 * Records (or clears, with null) the applicant's own preference. Returns
 * undefined when the wallet has no applicant record.
 */
export async function setAccessibilityPreference(
  walletAddress: string,
  value: string | null
): Promise<string | null | undefined> {
  const applicant = await prisma.applicant.findFirst({
    where: { stellarAddress: walletAddress, deletedAt: null },
    select: { id: true },
  });
  if (!applicant) return undefined;
  await prisma.applicant.update({
    where: { id: applicant.id },
    data: { accessibilityPreference: value === null ? null : encrypt(value) },
  });
  return value;
}
