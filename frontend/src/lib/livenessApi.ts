// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Client for the identity liveness check. Requests go through the `/api/loan`
 * proxy, which forwards the session cookie.
 *
 * The backend issues a challenge naming one prompted action, the applicant
 * records a short clip performing it, and the backend answers with a pass, a
 * retry reason, or a hand-off to manual review. Anything outside those known
 * values is treated as a generic retry so the page never shows a raw error.
 */

export const LIVENESS_ACTIONS = ["TURN_HEAD_LEFT", "TURN_HEAD_RIGHT", "BLINK", "SMILE", "NOD"] as const;
export type LivenessAction = (typeof LIVENESS_ACTIONS)[number];

export const LIVENESS_RETRY_REASONS = [
  "POOR_LIGHTING",
  "FACE_NOT_VISIBLE",
  "ACTION_INCOMPLETE",
  "MULTIPLE_FACES",
  "BLURRY",
  "UNKNOWN",
] as const;
export type LivenessRetryReason = (typeof LIVENESS_RETRY_REASONS)[number];

export type LivenessResult =
  | { status: "PASSED" }
  | { status: "RETRY"; reason: LivenessRetryReason }
  | { status: "MANUAL_REVIEW" };

export interface LivenessChallenge {
  challengeId: string;
  action: LivenessAction;
}

/** Failed attempts allowed before the applicant is routed to manual review. */
export const MAX_LIVENESS_ATTEMPTS = 3;

/** What the applicant is asked to do for each prompted action. */
export const ACTION_INSTRUCTIONS: Record<LivenessAction, string> = {
  TURN_HEAD_LEFT: "Slowly turn your head to the left, then back to the centre.",
  TURN_HEAD_RIGHT: "Slowly turn your head to the right, then back to the centre.",
  BLINK: "Look at the camera and blink twice.",
  SMILE: "Look at the camera and smile.",
  NOD: "Slowly nod your head up and down once.",
};

/** Concrete guidance for each retry reason, rather than a generic failure. */
export const RETRY_GUIDANCE: Record<LivenessRetryReason, string> = {
  POOR_LIGHTING: "The picture was too dark. Move somewhere brighter or face a window or lamp, then try again.",
  FACE_NOT_VISIBLE: "We couldn't see your whole face. Keep your face inside the oval and remove anything covering it.",
  ACTION_INCOMPLETE: "We didn't see the full action. Follow the prompt from start to finish before recording stops.",
  MULTIPLE_FACES: "More than one face was in view. Make sure only you are in the frame.",
  BLURRY: "The picture was blurry. Hold your device steady and wipe the camera lens.",
  UNKNOWN: "That attempt didn't work. Check your lighting, keep your face in the oval and try again.",
};

function base(applicationId: string) {
  return `/api/loan/${encodeURIComponent(applicationId)}/identity/liveness`;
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

/** Keeps only a well-formed challenge from a backend response. */
export function pickLivenessChallenge(payload: unknown): LivenessChallenge | null {
  const p = payload as { challengeId?: unknown; action?: unknown } | null;
  if (!p || typeof p.challengeId !== "string" || !p.challengeId) return null;
  if (typeof p.action !== "string" || !(LIVENESS_ACTIONS as readonly string[]).includes(p.action)) return null;
  return { challengeId: p.challengeId, action: p.action as LivenessAction };
}

/** Normalises a backend verdict; anything unrecognised becomes a generic retry. */
export function pickLivenessResult(payload: unknown): LivenessResult {
  const p = payload as { status?: unknown; reason?: unknown } | null;
  if (p?.status === "PASSED") return { status: "PASSED" };
  if (p?.status === "MANUAL_REVIEW") return { status: "MANUAL_REVIEW" };
  const reason =
    typeof p?.reason === "string" && (LIVENESS_RETRY_REASONS as readonly string[]).includes(p.reason)
      ? (p.reason as LivenessRetryReason)
      : "UNKNOWN";
  return { status: "RETRY", reason };
}

/** A fresh challenge, or null if one could not be issued. Never throws. */
export async function requestLivenessChallenge(applicationId: string): Promise<LivenessChallenge | null> {
  try {
    const response = await fetch(`${base(applicationId)}/challenge`, {
      method: "POST",
      credentials: "include",
      headers: { "Content-Type": "application/json", ...csrfHeaders() },
      body: "{}",
    });
    if (!response.ok) return null;
    return pickLivenessChallenge(await response.json());
  } catch {
    return null;
  }
}

async function toBase64(clip: Blob): Promise<string> {
  const bytes = new Uint8Array(await clip.arrayBuffer());
  let binary = "";
  for (let i = 0; i < bytes.length; i += 0x8000) {
    binary += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  }
  return btoa(binary);
}

/** Submits a recorded clip for a challenge. A network failure counts as a generic retry. */
export async function submitLivenessCapture(
  applicationId: string,
  challengeId: string,
  clip: Blob
): Promise<LivenessResult> {
  try {
    const response = await fetch(`${base(applicationId)}/attempts`, {
      method: "POST",
      credentials: "include",
      headers: { "Content-Type": "application/json", ...csrfHeaders() },
      body: JSON.stringify({ challengeId, mimeType: clip.type || "video/webm", clip: await toBase64(clip) }),
    });
    if (!response.ok && response.status >= 500) return { status: "RETRY", reason: "UNKNOWN" };
    return pickLivenessResult(await response.json());
  } catch {
    return { status: "RETRY", reason: "UNKNOWN" };
  }
}
