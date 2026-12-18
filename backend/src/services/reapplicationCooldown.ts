// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Reapplication cooldown (issue #1200).
 *
 * After an application is rejected or withdrawn, the same wallet waits an
 * admin-configurable number of days before submitting a new one, so small
 * variations cannot be used to probe underwriting. An admin can grant a
 * specific wallet an override, which lifts the cooldown from any application
 * that ended before the override was granted.
 */

import { prisma } from "./db.js";

export const DEFAULT_REAPPLICATION_COOLDOWN_DAYS = 30;
export const MAX_REAPPLICATION_COOLDOWN_DAYS = 365;
const DAY_MS = 24 * 60 * 60 * 1000;

let cooldownDaysOverride: number | null = null;

function envCooldownDays(): number {
  const raw = Number(process.env.REAPPLICATION_COOLDOWN_DAYS);
  return Number.isInteger(raw) && raw >= 0 && raw <= MAX_REAPPLICATION_COOLDOWN_DAYS
    ? raw
    : DEFAULT_REAPPLICATION_COOLDOWN_DAYS;
}

/** Days a withdrawn or rejected applicant waits. 0 disables the cooldown. */
export function getReapplicationCooldownDays(): number {
  return cooldownDaysOverride ?? envCooldownDays();
}

export function setReapplicationCooldownDays(days: number): void {
  if (!Number.isInteger(days) || days < 0 || days > MAX_REAPPLICATION_COOLDOWN_DAYS) {
    throw new RangeError(`cooldownDays must be an integer between 0 and ${MAX_REAPPLICATION_COOLDOWN_DAYS}`);
  }
  cooldownDaysOverride = days;
}

/** Test hook: back to the environment default. */
export function resetReapplicationCooldownDays(): void {
  cooldownDaysOverride = null;
}

export type ReapplicationCooldownCheck =
  | { blocked: false }
  | { blocked: true; reapplyAfter: Date; endedApplicationId: string; endedStatus: string };

/**
 * Whether the applicant is still inside the cooldown that follows their most
 * recent rejected or withdrawn application.
 */
export async function checkReapplicationCooldown(
  applicantId: string,
  walletAddress: string,
  now: Date = new Date()
): Promise<ReapplicationCooldownCheck> {
  const days = getReapplicationCooldownDays();
  if (days === 0) return { blocked: false };

  const ended = await prisma.loanApplication.findFirst({
    where: { applicantId, deletedAt: null, status: { in: ["Rejected", "Withdrawn"] } },
    orderBy: { statusUpdatedAt: "desc" },
    select: { id: true, status: true, statusUpdatedAt: true, withdrawnAt: true },
  });
  if (!ended) return { blocked: false };

  const endedAt = ended.withdrawnAt ?? ended.statusUpdatedAt;
  const reapplyAfter = new Date(endedAt.getTime() + days * DAY_MS);
  if (now.getTime() >= reapplyAfter.getTime()) return { blocked: false };

  const override = await prisma.reapplicationCooldownOverride.findUnique({
    where: { stellarAddress: walletAddress },
  });
  if (override && override.grantedAt.getTime() >= endedAt.getTime()) return { blocked: false };

  return { blocked: true, reapplyAfter, endedApplicationId: ended.id, endedStatus: ended.status };
}

/** Lets the wallet reapply now, whatever cooldown its past applications started. */
export async function grantReapplicationOverride(walletAddress: string, grantedBy: string, reason: string) {
  const grantedAt = new Date();
  return prisma.reapplicationCooldownOverride.upsert({
    where: { stellarAddress: walletAddress },
    create: { stellarAddress: walletAddress, grantedBy, reason, grantedAt },
    update: { grantedBy, reason, grantedAt },
  });
}
