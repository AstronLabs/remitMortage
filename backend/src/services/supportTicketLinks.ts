// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Support tickets linked to the loan or applicant they are about (#1091).
 *
 * A ticket may carry one reference. The referenced record must exist before
 * the link is accepted, and listing a record's tickets is gated by the same
 * access check the record itself uses (passed in as `canAccess`).
 */

export type RecordType = "loan" | "applicant";

export interface RecordRef {
  type: RecordType;
  id: string;
}

export interface SupportTicket {
  id: string;
  subject: string;
  createdBy: string;
  reference: RecordRef | null;
  createdAt: string;
}

export interface TicketLinkDeps {
  recordExists: (ref: RecordRef) => boolean;
  /** The record's own access rule: may `viewer` see this loan or applicant? */
  canAccess: (viewer: string, ref: RecordRef) => boolean;
}

export class TicketLinkError extends Error {
  constructor(
    message: string,
    public readonly status: number,
  ) {
    super(message);
    this.name = "TicketLinkError";
  }
}

const tickets = new Map<string, SupportTicket>();
let seq = 0;

export function resetSupportTickets(): void {
  tickets.clear();
  seq = 0;
}

export function createSupportTicket(
  deps: TicketLinkDeps,
  createdBy: string,
  subject: string,
  reference: RecordRef | null = null,
): SupportTicket {
  if (!subject.trim()) throw new TicketLinkError("Subject is required", 400);
  if (reference) {
    if (reference.type !== "loan" && reference.type !== "applicant") {
      throw new TicketLinkError("Reference must be a loan or applicant", 400);
    }
    if (!deps.recordExists(reference)) {
      throw new TicketLinkError(`Referenced ${reference.type} does not exist`, 404);
    }
  }
  const ticket: SupportTicket = {
    id: `tkt_${++seq}`,
    subject: subject.trim(),
    createdBy,
    reference,
    createdAt: new Date().toISOString(),
  };
  tickets.set(ticket.id, ticket);
  return ticket;
}

export function listTicketsForRecord(deps: TicketLinkDeps, viewer: string, ref: RecordRef): SupportTicket[] {
  if (!deps.canAccess(viewer, ref)) throw new TicketLinkError("Forbidden", 403);
  return [...tickets.values()].filter(
    (t) => t.reference?.type === ref.type && t.reference.id === ref.id,
  );
}
