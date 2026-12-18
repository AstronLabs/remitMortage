// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Scheduled maintenance banner (issue #1178).
 *
 * An admin schedules a message with a start and end time. Whether a banner is
 * showing is decided from the clock on every read, so it appears at its start
 * and disappears at its end with nothing to toggle. A cancelled banner is never
 * shown, even once its start time has passed.
 */

import { prisma } from "./db.js";

export const MAX_BANNER_MESSAGE_LENGTH = 500;

export class MaintenanceBannerError extends Error {
  constructor(
    readonly code: "invalid_input" | "not_found" | "not_upcoming",
    message: string
  ) {
    super(message);
  }
}

export interface BannerInput {
  message?: unknown;
  startsAt?: unknown;
  endsAt?: unknown;
}

interface ValidBanner {
  message: string;
  startsAt: Date;
  endsAt: Date;
}

function parseDate(value: unknown, field: string): Date {
  const date = typeof value === "string" || typeof value === "number" ? new Date(value) : null;
  if (!date || Number.isNaN(date.getTime())) {
    throw new MaintenanceBannerError("invalid_input", `${field} must be a valid date`);
  }
  return date;
}

function validate(input: BannerInput, now: Date, current?: ValidBanner): ValidBanner {
  const message = (input.message === undefined && current ? current.message : input.message);
  if (typeof message !== "string" || !message.trim() || message.trim().length > MAX_BANNER_MESSAGE_LENGTH) {
    throw new MaintenanceBannerError(
      "invalid_input",
      `message is required and must be at most ${MAX_BANNER_MESSAGE_LENGTH} characters`
    );
  }
  const startsAt = input.startsAt === undefined && current ? current.startsAt : parseDate(input.startsAt, "startsAt");
  const endsAt = input.endsAt === undefined && current ? current.endsAt : parseDate(input.endsAt, "endsAt");
  if (endsAt.getTime() <= startsAt.getTime()) {
    throw new MaintenanceBannerError("invalid_input", "endsAt must be after startsAt");
  }
  if (endsAt.getTime() <= now.getTime()) {
    throw new MaintenanceBannerError("invalid_input", "endsAt must be in the future");
  }
  return { message: message.trim(), startsAt, endsAt };
}

export async function scheduleBanner(input: BannerInput, createdBy: string, now: Date = new Date()) {
  return prisma.scheduledMaintenanceBanner.create({
    data: { ...validate(input, now), createdBy },
  });
}

/** Only a banner that has not started yet, and was not cancelled, can change. */
async function getUpcoming(id: string, now: Date) {
  const banner = await prisma.scheduledMaintenanceBanner.findUnique({ where: { id } });
  if (!banner) throw new MaintenanceBannerError("not_found", "Banner not found");
  if (banner.status !== "SCHEDULED" || banner.startsAt.getTime() <= now.getTime()) {
    throw new MaintenanceBannerError("not_upcoming", "Only a still-upcoming banner can be changed");
  }
  return banner;
}

export async function editBanner(id: string, input: BannerInput, now: Date = new Date()) {
  const banner = await getUpcoming(id, now);
  const data = validate(input, now, banner);
  return prisma.scheduledMaintenanceBanner.update({ where: { id }, data });
}

export async function cancelBanner(id: string, now: Date = new Date()) {
  await getUpcoming(id, now);
  return prisma.scheduledMaintenanceBanner.update({ where: { id }, data: { status: "CANCELLED" } });
}

/** Banners that are not cancelled and have not ended, soonest first. */
export async function listBanners(now: Date = new Date()) {
  return prisma.scheduledMaintenanceBanner.findMany({
    where: { endsAt: { gt: now } },
    orderBy: { startsAt: "asc" },
  });
}

/** The banner showing right now, or null. If windows overlap, the latest start wins. */
export async function getActiveBanner(now: Date = new Date()) {
  return prisma.scheduledMaintenanceBanner.findFirst({
    where: { status: "SCHEDULED", startsAt: { lte: now }, endsAt: { gt: now } },
    orderBy: { startsAt: "desc" },
    select: { id: true, message: true, startsAt: true, endsAt: true },
  });
}
