// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Applicant preferred language for communications (issue #1179).
 *
 * The applicant sets one of the supported languages on their record. Every
 * email and in-app notice sent to them is then rendered through the existing
 * email translation catalogue (`i18n/emailI18n`) in that language. With no
 * stored preference, communications use DEFAULT_LANGUAGE ("en").
 */

import { prisma } from "./db.js";
import {
  DEFAULT_LANGUAGE,
  SUPPORTED_LANGUAGES,
  isSupportedLanguage,
  resolveApplicantLanguage,
  type SupportedLanguage,
} from "./languageDetection.js";
import logger from "../utils/logger.js";

export type ParsedPreferredLanguage =
  | { ok: true; value: SupportedLanguage | null }
  | { ok: false; message: string };

/** Null or blank clears the preference; anything else must be a supported language code. */
export function parsePreferredLanguage(raw: unknown): ParsedPreferredLanguage {
  if (raw === null || raw === undefined) return { ok: true, value: null };
  if (typeof raw !== "string") {
    return { ok: false, message: "preferredLanguage must be a string or null" };
  }
  const value = raw.trim().toLowerCase();
  if (!value) return { ok: true, value: null };
  if (!isSupportedLanguage(value)) {
    return {
      ok: false,
      message: `preferredLanguage must be one of: ${SUPPORTED_LANGUAGES.join(", ")}`,
    };
  }
  return { ok: true, value };
}

/** The applicant's stored language by wallet; null when unset, undefined when no applicant exists. */
export async function getPreferredLanguageByAddress(
  walletAddress: string
): Promise<SupportedLanguage | null | undefined> {
  const applicant = await prisma.applicant.findFirst({
    where: { stellarAddress: walletAddress, deletedAt: null },
    select: { preferredLanguage: true },
  });
  if (!applicant) return undefined;
  return isSupportedLanguage(applicant.preferredLanguage)
    ? (applicant.preferredLanguage.toLowerCase() as SupportedLanguage)
    : null;
}

/**
 * Records (or clears, with null) the applicant's own language. Returns
 * undefined when the wallet has no applicant record.
 */
export async function setPreferredLanguage(
  walletAddress: string,
  value: SupportedLanguage | null
): Promise<SupportedLanguage | null | undefined> {
  const applicant = await prisma.applicant.findFirst({
    where: { stellarAddress: walletAddress, deletedAt: null },
    select: { id: true },
  });
  if (!applicant) return undefined;
  await prisma.applicant.update({
    where: { id: applicant.id },
    data: { preferredLanguage: value },
  });
  return value;
}

/**
 * The language to render a communication to `walletAddress` in: their stored
 * preference, else DEFAULT_LANGUAGE. A lookup failure also falls back, so a
 * communication is never held up by it.
 */
export async function resolveCommunicationLanguage(
  walletAddress: string | null | undefined
): Promise<SupportedLanguage> {
  if (!walletAddress) return DEFAULT_LANGUAGE;
  try {
    const stored = await getPreferredLanguageByAddress(walletAddress);
    return resolveApplicantLanguage(null, stored);
  } catch (error) {
    logger.warn("Failed to read applicant preferred language; using default", {
      walletAddress,
      error,
    });
    return DEFAULT_LANGUAGE;
  }
}

/**
 * Stamps the applicant's language onto a JSON email payload as `locale`, so
 * the notification worker renders it in that language. A payload that
 * already names a locale, or is not a JSON object, is returned unchanged.
 */
export async function withApplicantLocale(
  content: string,
  walletAddress: string | null | undefined
): Promise<string> {
  if (!walletAddress || !content.trim().startsWith("{")) return content;
  let parsed: Record<string, unknown>;
  try {
    parsed = JSON.parse(content);
  } catch {
    return content;
  }
  if (typeof parsed.locale === "string" && parsed.locale) return content;
  return JSON.stringify({ ...parsed, locale: await resolveCommunicationLanguage(walletAddress) });
}
