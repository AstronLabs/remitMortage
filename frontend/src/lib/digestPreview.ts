// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import type { NotificationFrequency } from "@/components/NotificationFrequencyControl";

export type DigestCategory = "deposits" | "milestones" | "governance" | "security";

export interface DigestNotificationItem {
  id: string;
  category: DigestCategory;
  title: string;
  message: string;
  queuedAt: string; // ISO-8601 timestamp
}

export interface DigestScheduleConfig {
  /** User's configured daily digest send time in 24-hour HH:MM format (UTC). */
  sendTimeUtc: string;
  /** Frequency configured per category. Security alerts are always immediate. */
  categoryFrequencies: {
    deposits: NotificationFrequency;
    milestones: NotificationFrequency;
    governance: NotificationFrequency;
  };
}

export interface DigestPreviewPayload {
  scheduledSendAt: string;
  sendTimeUtc: string;
  items: DigestNotificationItem[];
}

export const DEFAULT_DIGEST_SCHEDULE: DigestScheduleConfig = {
  sendTimeUtc: "09:00",
  categoryFrequencies: {
    deposits: "DAILY_DIGEST",
    milestones: "DAILY_DIGEST",
    governance: "DAILY_DIGEST",
  },
};

const TIME_PATTERN = /^([01]\d|2[0-3]):([0-5]\d)$/;

export function isValidDigestTime(value: string): boolean {
  return TIME_PATTERN.test(value);
}

/**
 * Determines whether a notification belongs in the user's digest queue.
 * Security alerts are always delivered immediately and never batched.
 */
export function isDigestEligible(
  category: DigestCategory,
  frequencies: DigestScheduleConfig["categoryFrequencies"]
): boolean {
  if (category === "security") return false;
  return frequencies[category] !== "IMMEDIATE";
}

/**
 * Computes the next scheduled digest send timestamp (ISO-8601 UTC) matching the
 * user's configured `HH:MM` UTC send time relative to `now`.
 */
export function computeNextDigestSendAt(sendTimeUtc: string, now: Date = new Date()): string {
  const match = TIME_PATTERN.exec(sendTimeUtc);
  const hours = match ? Number(match[1]) : 9;
  const minutes = match ? Number(match[2]) : 0;

  const candidate = new Date(
    Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), now.getUTCDate(), hours, minutes, 0, 0)
  );
  if (candidate.getTime() <= now.getTime()) {
    candidate.setUTCDate(candidate.getUTCDate() + 1);
  }
  return candidate.toISOString();
}

/**
 * Builds the exact digest payload that will be sent at the next scheduled run.
 * Both the live preview UI and the digest sender consume this function so the
 * preview always matches what the digest will contain.
 */
export function buildDigestPreview(
  queuedItems: DigestNotificationItem[],
  schedule: DigestScheduleConfig,
  now: Date = new Date()
): DigestPreviewPayload {
  const eligible = queuedItems
    .filter((item) => isDigestEligible(item.category, schedule.categoryFrequencies))
    .slice()
    .sort((a, b) => new Date(a.queuedAt).getTime() - new Date(b.queuedAt).getTime());

  return {
    scheduledSendAt: computeNextDigestSendAt(schedule.sendTimeUtc, now),
    sendTimeUtc: schedule.sendTimeUtc,
    items: eligible,
  };
}

export const DIGEST_QUEUE_EVENT = "remitmortgage:digest-queued";

/** Emits a live browser event when a new digest-eligible notification is queued. */
export function emitDigestNotificationQueued(item: DigestNotificationItem): void {
  if (typeof window === "undefined") return;
  window.dispatchEvent(new CustomEvent<DigestNotificationItem>(DIGEST_QUEUE_EVENT, { detail: item }));
}
