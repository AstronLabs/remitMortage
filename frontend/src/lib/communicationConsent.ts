// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Marketing vs. transactional communication consent (issue #1293).
 *
 * The two are different legal bases and are stored as two independent flags:
 * changing one must never read or write the other.
 *
 * Platform policy this mirrors (see `backend/src/routes/user.ts`):
 *  - Security alerts always keep their email channel; the backend rejects any
 *    attempt to disable it. Turning the transactional toggle off therefore
 *    stops optional service messages, but never security/legal notices.
 *  - Consent is opt-in by default for anything promotional, so marketing
 *    defaults to OFF; transactional defaults to ON.
 */

export type ConsentKey = "marketing" | "transactional";

export interface CommunicationConsent {
  marketing: boolean;
  transactional: boolean;
}

export const DEFAULT_COMMUNICATION_CONSENT: CommunicationConsent = {
  marketing: false,
  transactional: true,
};

/** Wire names used in the notification preference payloads. */
export const CONSENT_FIELDS: Record<ConsentKey, "marketingConsent" | "transactionalConsent"> = {
  marketing: "marketingConsent",
  transactional: "transactionalConsent",
};

export interface ConsentCategoryCopy {
  label: string;
  summary: string;
  includes: string[];
  excludes: string[];
}

export const CONSENT_COPY: Record<ConsentKey, ConsentCategoryCopy> = {
  transactional: {
    label: "Transactional messages",
    summary: "Messages about your own account and loan activity.",
    includes: [
      "Down-payment (escrow) progress and target alerts",
      "Missed-payment warnings and loan approval or status updates",
      "Construction milestone and disbursement updates",
      "Governance proposal alerts you are eligible to vote on",
      "Security alerts such as new-device sign-ins",
    ],
    excludes: ["Promotions, offers, product news or surveys"],
  },
  marketing: {
    label: "Marketing messages",
    summary: "Optional messages about RemitMortgage that are not about your own account.",
    includes: [
      "Product announcements and new feature news",
      "Promotions, offers and referral campaigns",
      "Surveys and feedback requests",
    ],
    excludes: ["Anything about your own loan, escrow, payments or account security"],
  },
};

/** Always sent, whatever the transactional toggle says. */
export const REQUIRED_MESSAGES_NOTE =
  "Security alerts (for example a new-device sign-in) and notices we are legally required to send you are always delivered by email and cannot be turned off.";

function asBool(value: unknown, fallback: boolean): boolean {
  return typeof value === "boolean" ? value : fallback;
}

/** Reads consent from a stored preference record, defaulting any missing flag. */
export function resolveCommunicationConsent(
  stored?: { marketingConsent?: unknown; transactionalConsent?: unknown } | null
): CommunicationConsent {
  return {
    marketing: asBool(stored?.marketingConsent, DEFAULT_COMMUNICATION_CONSENT.marketing),
    transactional: asBool(stored?.transactionalConsent, DEFAULT_COMMUNICATION_CONSENT.transactional),
  };
}

/** Sets exactly one consent flag; the other is carried over untouched. */
export function setCommunicationConsent(
  current: CommunicationConsent,
  key: ConsentKey,
  enabled: boolean
): CommunicationConsent {
  return { ...current, [key]: enabled };
}

/** Wire payload for the two flags. */
export function consentPayload(consent: CommunicationConsent) {
  return {
    marketingConsent: consent.marketing,
    transactionalConsent: consent.transactional,
  };
}
