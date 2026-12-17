// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Audit trail for internal admin-tool actions taken on a user's behalf
 * (issue #1097) — distinct from `impersonation.ts`'s read-only "view as
 * user" sessions, this covers an admin actually *doing* something on a
 * user's account, such as adjusting a notification preference for them.
 */

import { prisma } from "./db.js";
import { logAudit } from "./audit.js";
import {
  updateCommunicationPreferences,
  type CommunicationPreferenceMatrix,
  type CommunicationPreferenceUpdate,
} from "./communicationPreferences.js";

export const ON_BEHALF_OF_ACTION = "admin_on_behalf_of_action";

/** Known, concrete on-behalf-of actions an admin tool can perform. Kept as a
 * fixed list (rather than an arbitrary free-text action name) so every entry
 * in the audit trail corresponds to a real, reviewable effect. */
export type OnBehalfOfActionType = "UPDATE_COMMUNICATION_PREFERENCE";

export interface OnBehalfOfActionRecord {
  id: string;
  adminAddress: string;
  targetAddress: string;
  actionType: string;
  reason: string;
  createdAt: string;
}

/**
 * Performs one of the known on-behalf-of actions and records the audit entry
 * in the same step, so an action can never be taken without one. Throws
 * before doing anything if `reason` is blank.
 */
export async function performOnBehalfOfAction(params: {
  adminAddress: string;
  targetAddress: string;
  actionType: OnBehalfOfActionType;
  reason: string;
  ipAddress?: string | null;
  payload?: unknown;
}): Promise<CommunicationPreferenceMatrix> {
  const { adminAddress, targetAddress, actionType, reason, ipAddress, payload } = params;

  const trimmedReason = typeof reason === "string" ? reason.trim() : "";
  if (!trimmedReason) {
    throw new Error("A reason is required for an on-behalf-of action");
  }

  let result: CommunicationPreferenceMatrix;
  switch (actionType) {
    case "UPDATE_COMMUNICATION_PREFERENCE":
      result = await updateCommunicationPreferences(
        targetAddress,
        (payload ?? []) as CommunicationPreferenceUpdate[]
      );
      break;
    default:
      throw new Error(`Unknown on-behalf-of action type: ${actionType}`);
  }

  await logAudit({
    action: ON_BEHALF_OF_ACTION,
    actorAddress: adminAddress,
    ipAddress: ipAddress ?? undefined,
    metadata: { targetAddress, actionType, reason: trimmedReason },
  });

  return result;
}

/** Returns the on-behalf-of actions taken affecting a given user's own account. */
export async function getOnBehalfOfActionsForUser(
  targetAddress: string
): Promise<OnBehalfOfActionRecord[]> {
  const rows = await prisma.auditLog.findMany({
    where: {
      action: ON_BEHALF_OF_ACTION,
      metadata: { path: ["targetAddress"], equals: targetAddress },
    },
    orderBy: { createdAt: "desc" },
  });

  return rows.map((row) => {
    const metadata = (row.metadata ?? {}) as Record<string, unknown>;
    return {
      id: row.id,
      adminAddress: row.actorAddress ?? "",
      targetAddress,
      actionType: String(metadata.actionType ?? ""),
      reason: String(metadata.reason ?? ""),
      createdAt: row.createdAt.toISOString(),
    };
  });
}
