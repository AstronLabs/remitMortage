export const SUPPORTED_LANGUAGES = ["en", "es", "fr", "pt"] as const;
export type SupportedLanguage = (typeof SUPPORTED_LANGUAGES)[number];
export const DEFAULT_LANGUAGE: SupportedLanguage = "en";

export function isSupportedLanguage(lang: string | null | undefined): lang is SupportedLanguage {
  if (!lang) return false;
  return (SUPPORTED_LANGUAGES as readonly string[]).includes(lang.toLowerCase());
}

/**
 * Parses an HTTP Accept-Language header in quality-weighted order and returns
 * the first supported language, or null if none match.
 */
export function parseAcceptLanguage(header: string | null | undefined): SupportedLanguage | null {
  if (!header) return null;

  const candidates = header
    .split(",")
    .map((part) => {
      const [tagPart, ...params] = part.trim().split(";");
      const qParam = params.find((p) => p.trim().startsWith("q="));
      const q = qParam ? Number.parseFloat(qParam.trim().slice(2)) : 1;
      return {
        tag: tagPart.trim().toLowerCase(),
        q: Number.isFinite(q) ? q : 0,
      };
    })
    .filter((item) => item.tag.length > 0 && item.q > 0)
    .sort((a, b) => b.q - a.q);

  for (const { tag } of candidates) {
    const primary = tag.split("-")[0];
    if (isSupportedLanguage(primary)) {
      return primary;
    }
  }

  return null;
}

/**
 * Resolves the applicant's display language:
 * 1. Explicit persisted choice always wins.
 * 2. Otherwise auto-detect from Accept-Language header.
 * 3. Otherwise fall back to DEFAULT_LANGUAGE.
 */
export function resolveApplicantLanguage(
  acceptLanguageHeader: string | null | undefined,
  explicitPreference?: string | null,
): SupportedLanguage {
  if (isSupportedLanguage(explicitPreference)) {
    return explicitPreference.toLowerCase() as SupportedLanguage;
  }
  return parseAcceptLanguage(acceptLanguageHeader) ?? DEFAULT_LANGUAGE;
}
