// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Client for the co-applicant invitation flow (issue #1203). Requests go
 * through the `/api/loan` proxy, which forwards the caller's own session
 * cookie, so the co-applicant always acts in their own session and never in
 * the primary applicant's. Every helper returns a value instead of throwing.
 */

export const CO_APPLICANT_STATUSES = ["NOT_INVITED", "INVITED", "IN_PROGRESS", "COMPLETE"] as const;
export type CoApplicantStatus = (typeof CO_APPLICANT_STATUSES)[number];

export type InviteChannel = "email" | "phone";

export interface CoApplicantInvitation {
  status: CoApplicantStatus;
  /** Masked contact the invitation went to, e.g. "a***@example.com". */
  contact?: string;
}

export interface CoApplicantSectionData {
  fullName: string;
  relationship: string;
  monthlyIncome: string;
  employer: string;
}

export interface CoApplicantEntry {
  primaryApplicantName?: string;
  status: CoApplicantStatus;
  section: CoApplicantSectionData;
}

const EMAIL = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;
const PHONE = /^\+?[0-9 ()-]{7,20}$/;

/** An error message for the invite contact, or null when it is valid. */
export function validateInviteContact(channel: InviteChannel, value: string): string | null {
  const trimmed = value.trim();
  if (channel === "email") return EMAIL.test(trimmed) ? null : "Enter a valid email address.";
  return PHONE.test(trimmed) ? null : "Enter a valid phone number.";
}

export function emptyCoApplicantSection(): CoApplicantSectionData {
  return { fullName: "", relationship: "", monthlyIncome: "", employer: "" };
}

export function validateCoApplicantSection(
  section: CoApplicantSectionData
): Partial<Record<keyof CoApplicantSectionData, string>> {
  const errors: Partial<Record<keyof CoApplicantSectionData, string>> = {};
  if (section.fullName.trim().length < 2) errors.fullName = "Enter your full name.";
  if (section.relationship.trim().length < 2) errors.relationship = "Say how you are related to the applicant.";
  const income = Number(section.monthlyIncome);
  if (!section.monthlyIncome.trim() || !Number.isFinite(income) || income < 0) {
    errors.monthlyIncome = "Enter your monthly income as a number.";
  }
  return errors;
}

function isStatus(value: unknown): value is CoApplicantStatus {
  return typeof value === "string" && (CO_APPLICANT_STATUSES as readonly string[]).includes(value);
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

function applicationUrl(applicationId: string, suffix = "") {
  return `/api/loan/${encodeURIComponent(applicationId)}/co-applicant${suffix}`;
}

function entryUrl(token: string, suffix = "") {
  return `/api/loan/co-applicant/${encodeURIComponent(token)}${suffix}`;
}

function toInvitation(data: unknown): CoApplicantInvitation | null {
  const body = data as { status?: unknown; contact?: unknown } | null;
  if (!body || !isStatus(body.status)) return null;
  return { status: body.status, contact: typeof body.contact === "string" ? body.contact : undefined };
}

/** The co-applicant status for the primary applicant's application. */
export async function loadCoApplicantInvitation(applicationId: string): Promise<CoApplicantInvitation | null> {
  try {
    const response = await fetch(applicationUrl(applicationId), { credentials: "include" });
    if (response.status === 404) return { status: "NOT_INVITED" };
    if (!response.ok) return null;
    return toInvitation(await response.json());
  } catch {
    return null;
  }
}

/** Sends the invitation; returns the new state, or null when it failed. */
export async function sendCoApplicantInvite(
  applicationId: string,
  channel: InviteChannel,
  value: string
): Promise<CoApplicantInvitation | null> {
  try {
    const response = await fetch(applicationUrl(applicationId, "/invite"), {
      method: "POST",
      credentials: "include",
      headers: { "Content-Type": "application/json", ...csrfHeaders() },
      body: JSON.stringify({ [channel]: value.trim() }),
    });
    if (!response.ok) return null;
    return toInvitation(await response.json()) ?? { status: "INVITED" };
  } catch {
    return null;
  }
}

/** Loads the invitation the co-applicant opened from their link. */
export async function loadCoApplicantEntry(token: string): Promise<CoApplicantEntry | null> {
  try {
    const response = await fetch(entryUrl(token), { credentials: "include" });
    if (!response.ok) return null;
    const data = (await response.json()) as Partial<CoApplicantEntry> & { section?: Partial<CoApplicantSectionData> };
    if (!isStatus(data.status)) return null;
    return {
      primaryApplicantName: typeof data.primaryApplicantName === "string" ? data.primaryApplicantName : undefined,
      status: data.status,
      section: { ...emptyCoApplicantSection(), ...(data.section ?? {}) },
    };
  } catch {
    return null;
  }
}

/** Saves the co-applicant's progress; true when the backend accepted it. */
export async function saveCoApplicantSection(token: string, section: CoApplicantSectionData): Promise<boolean> {
  try {
    const response = await fetch(entryUrl(token, "/section"), {
      method: "PUT",
      credentials: "include",
      headers: { "Content-Type": "application/json", ...csrfHeaders() },
      body: JSON.stringify(section),
    });
    return response.ok;
  } catch {
    return false;
  }
}

/** Marks the co-applicant's section complete; true when accepted. */
export async function submitCoApplicantSection(token: string, section: CoApplicantSectionData): Promise<boolean> {
  try {
    const response = await fetch(entryUrl(token, "/submit"), {
      method: "POST",
      credentials: "include",
      headers: { "Content-Type": "application/json", ...csrfHeaders() },
      body: JSON.stringify(section),
    });
    return response.ok;
  } catch {
    return false;
  }
}
