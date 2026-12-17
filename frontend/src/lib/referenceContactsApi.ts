// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Client for the optional reference-contact underwriting step. Requests go
 * through the `/api/loan` proxy, which forwards the session cookie.
 *
 * The applicant only ever receives the verification outcome. Whatever else the
 * backend returns (notes, call summaries, who was spoken to) is dropped here so
 * it can never reach the page.
 */

export interface ReferenceContact {
  name: string;
  relationship: string;
  email: string;
  phone: string;
}

export const REFERENCE_OUTCOMES = ["PENDING", "VERIFIED", "NOT_VERIFIED"] as const;
export type ReferenceOutcome = (typeof REFERENCE_OUTCOMES)[number];

export const MAX_REFERENCE_CONTACTS = 3;

const EMAIL = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;
const PHONE = /^\+?[0-9 ()-]{7,20}$/;

export function emptyReferenceContact(): ReferenceContact {
  return { name: "", relationship: "", email: "", phone: "" };
}

/** Field errors for one contact; an empty object means the contact is valid. */
export function validateReferenceContact(contact: ReferenceContact): Partial<Record<keyof ReferenceContact, string>> {
  const errors: Partial<Record<keyof ReferenceContact, string>> = {};
  if (contact.name.trim().length < 2) errors.name = "Enter the reference's full name.";
  if (contact.relationship.trim().length < 2) errors.relationship = "Say how you know this person.";
  const email = contact.email.trim();
  const phone = contact.phone.trim();
  if (!email && !phone) errors.email = "Give an email address or a phone number.";
  if (email && !EMAIL.test(email)) errors.email = "Enter a valid email address.";
  if (phone && !PHONE.test(phone)) errors.phone = "Enter a valid phone number.";
  return errors;
}

function url(applicationId: string) {
  return `/api/loan/${encodeURIComponent(applicationId)}/reference-contacts`;
}

function csrfHeaders(): Record<string, string> {
  if (typeof document === "undefined") return {};
  const csrf = document.cookie
    .split(";")
    .map((part) => part.trim())
    .find((part) => part.startsWith("csrfToken="))
    ?.slice("csrfToken=".length);
  return csrf ? { "x-csrf-token": decodeURIComponent(csrf) } : {};
}

/** Returns true when the backend accepted the contacts. Never throws. */
export async function submitReferenceContacts(applicationId: string, contacts: ReferenceContact[]): Promise<boolean> {
  try {
    const response = await fetch(url(applicationId), {
      method: "POST",
      credentials: "include",
      headers: { "Content-Type": "application/json", ...csrfHeaders() },
      body: JSON.stringify({
        contacts: contacts.map((c) => ({
          name: c.name.trim(),
          relationship: c.relationship.trim(),
          email: c.email.trim() || undefined,
          phone: c.phone.trim() || undefined,
        })),
      }),
    });
    return response.ok;
  } catch {
    return false;
  }
}

/** Keeps only a known outcome value from a backend response. */
export function pickReferenceOutcome(payload: unknown): ReferenceOutcome | null {
  const outcome = (payload as { outcome?: unknown } | null)?.outcome;
  return typeof outcome === "string" && (REFERENCE_OUTCOMES as readonly string[]).includes(outcome)
    ? (outcome as ReferenceOutcome)
    : null;
}

/** The verification outcome, or null when none has been submitted or it cannot be read. */
export async function loadReferenceOutcome(applicationId: string): Promise<ReferenceOutcome | null> {
  try {
    const response = await fetch(url(applicationId), { credentials: "include", cache: "no-store" });
    if (!response.ok) return null;
    return pickReferenceOutcome(await response.json());
  } catch {
    return null;
  }
}
