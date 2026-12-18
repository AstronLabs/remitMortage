// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { prisma } from "./db.js";
import logger from "../utils/logger.js";

const SERVICER_STATUSES = new Set(["Approved", "Disbursing", "Repaying", "Completed"]);
const REQUEST_TIMEOUT_MS = 10_000;

export interface ExternalServicerEventInput {
  id: string;
  loanId: string;
  servicer: string;
  fromStatus: string;
  toStatus: string;
  occurredAt?: string;
}

export interface ExternalServicerSyncResult {
  applied: number;
  conflicts: number;
  duplicates: number;
  ignored: number;
}

export class ExternalServicerSyncError extends Error {}

function isUniqueConstraintError(error: unknown): boolean {
  return (
    typeof error === "object" &&
    error !== null &&
    "code" in error &&
    (error as { code?: unknown }).code === "P2002"
  );
}

function parseEvent(value: unknown): ExternalServicerEventInput {
  if (!value || typeof value !== "object" || Array.isArray(value)) {
    throw new ExternalServicerSyncError("Servicer API returned an invalid event.");
  }
  const event = value as Record<string, unknown>;
  if (
    typeof event.id !== "string" ||
    event.id.trim() === "" ||
    event.id.length > 200 ||
    typeof event.loanId !== "string" ||
    event.loanId.trim() === "" ||
    typeof event.servicer !== "string" ||
    event.servicer.trim() === "" ||
    event.servicer.length > 200 ||
    typeof event.fromStatus !== "string" ||
    !SERVICER_STATUSES.has(event.fromStatus) ||
    typeof event.toStatus !== "string" ||
    !SERVICER_STATUSES.has(event.toStatus) ||
    event.fromStatus === event.toStatus
  ) {
    throw new ExternalServicerSyncError("Servicer API returned an event with invalid fields.");
  }
  if (event.occurredAt !== undefined && (
    typeof event.occurredAt !== "string" || Number.isNaN(Date.parse(event.occurredAt))
  )) {
    throw new ExternalServicerSyncError("Servicer API returned an invalid event timestamp.");
  }
  return {
    id: event.id,
    loanId: event.loanId,
    servicer: event.servicer,
    fromStatus: event.fromStatus,
    toStatus: event.toStatus,
    occurredAt: event.occurredAt as string | undefined,
  };
}

/**
 * The configured endpoint receives `?loanIds=id1,id2` and returns
 * `{ events: [{ id, loanId, servicer, fromStatus, toStatus, occurredAt? }] }`.
 */
async function fetchEvents(loanIds: string[]): Promise<unknown[]> {
  const endpoint = process.env.EXTERNAL_SERVICER_EVENTS_URL?.trim();
  const token = process.env.EXTERNAL_SERVICER_API_TOKEN?.trim();
  if (!endpoint && !token) return [];
  if (!endpoint || !token) {
    throw new ExternalServicerSyncError(
      "Both EXTERNAL_SERVICER_EVENTS_URL and EXTERNAL_SERVICER_API_TOKEN must be configured."
    );
  }

  let url: URL;
  try {
    url = new URL(endpoint);
  } catch {
    throw new ExternalServicerSyncError("EXTERNAL_SERVICER_EVENTS_URL must be a valid URL.");
  }
  if (
    url.protocol !== "https:" &&
    !(url.protocol === "http:" && ["localhost", "127.0.0.1"].includes(url.hostname))
  ) {
    throw new ExternalServicerSyncError("The external servicer API must use HTTPS.");
  }
  url.searchParams.set("loanIds", loanIds.join(","));

  const response = await fetch(url, {
    headers: { Authorization: `Bearer ${token}`, Accept: "application/json" },
    signal: AbortSignal.timeout(REQUEST_TIMEOUT_MS),
  });
  if (!response.ok) {
    throw new ExternalServicerSyncError(
      `External servicer API returned HTTP ${response.status}.`
    );
  }
  const body: unknown = await response.json();
  if (!body || typeof body !== "object" || !Array.isArray((body as Record<string, unknown>).events)) {
    throw new ExternalServicerSyncError("External servicer API response must contain an events array.");
  }
  const events = (body as { events: unknown[] }).events;
  if (events.length > 1_000) {
    throw new ExternalServicerSyncError("External servicer API returned more than 1000 events in one poll.");
  }
  return events;
}

async function applyEvent(event: ExternalServicerEventInput): Promise<"APPLIED" | "CONFLICT" | "DUPLICATE" | "IGNORED"> {
  try {
    return await prisma.$transaction(async (tx: any) => {
      const alreadyHandled = await tx.externalServicingEvent.findUnique({
        where: { servicer_externalEventId: { servicer: event.servicer, externalEventId: event.id } },
        select: { id: true },
      });
      if (alreadyHandled) return "DUPLICATE";

      const loan = await tx.loanApplication.findFirst({
        where: {
          id: event.loanId,
          deletedAt: null,
          servicingTransfers: { some: { status: "COMPLETED" } },
        },
        select: { id: true, status: true, version: true, servicer: true },
      });
      if (!loan) return "IGNORED";

      const conflictReason = loan.servicer !== event.servicer
        ? `The loan is currently assigned to ${loan.servicer ?? "no servicer"}, not ${event.servicer}.`
        : loan.status !== event.fromStatus
          ? `Expected ${event.fromStatus}, but platform state is ${loan.status}.`
          : null;
      const update = conflictReason
        ? { count: 0 }
        : await tx.loanApplication.updateMany({
            where: {
              id: loan.id,
              servicer: event.servicer,
              status: event.fromStatus,
              version: loan.version,
            },
            data: {
              status: event.toStatus,
              statusUpdatedAt: new Date(),
              version: { increment: 1 },
            },
          });
      const outcome = update.count === 1 ? "APPLIED" : "CONFLICT";
      const reason =
        update.count === 1
          ? null
          : conflictReason ?? "Platform state changed while the external event was being applied.";

      await tx.externalServicingEvent.create({
        data: {
          servicer: event.servicer,
          externalEventId: event.id,
          loanApplicationId: loan.id,
          fromStatus: event.fromStatus,
          toStatus: event.toStatus,
          outcome,
          conflictReason: reason,
          occurredAt: event.occurredAt ? new Date(event.occurredAt) : null,
        },
      });
      return outcome;
    });
  } catch (error) {
    if (isUniqueConstraintError(error)) return "DUPLICATE";
    throw error;
  }
}

export async function applyExternalServicerEvents(
  rawEvents: unknown[]
): Promise<ExternalServicerSyncResult> {
  const result: ExternalServicerSyncResult = { applied: 0, conflicts: 0, duplicates: 0, ignored: 0 };
  for (const rawEvent of rawEvents) {
    const event = parseEvent(rawEvent);
    const outcome = await applyEvent(event);
    if (outcome === "APPLIED") result.applied += 1;
    else if (outcome === "CONFLICT") {
      result.conflicts += 1;
      logger.warn("[external-servicer-sync] external status conflicts with platform state", {
        loanId: event.loanId,
        servicer: event.servicer,
        externalEventId: event.id,
      });
    } else if (outcome === "DUPLICATE") result.duplicates += 1;
    else result.ignored += 1;
  }
  return result;
}

export async function runExternalServicerSync(): Promise<ExternalServicerSyncResult> {
  const loans = await prisma.loanApplication.findMany({
    where: {
      deletedAt: null,
      servicer: { not: null },
      servicingTransfers: { some: { status: "COMPLETED" } },
    },
    select: { id: true },
  });
  if (loans.length === 0) {
    return { applied: 0, conflicts: 0, duplicates: 0, ignored: 0 };
  }

  const events = await fetchEvents(loans.map((loan: { id: string }) => loan.id));
  const result = await applyExternalServicerEvents(events);
  if (result.applied || result.conflicts || result.duplicates) {
    logger.info("[external-servicer-sync] completed", result);
  }
  return result;
}
