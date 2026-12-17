// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import {
  createSupportTicket,
  listTicketsForRecord,
  resetSupportTickets,
  TicketLinkError,
  type TicketLinkDeps,
} from "../services/supportTicketLinks";

const deps: TicketLinkDeps = {
  recordExists: (ref) => (ref.type === "loan" ? ref.id === "loan1" : ref.id === "alice"),
  canAccess: (viewer, ref) => viewer === "admin" || (ref.type === "applicant" && ref.id === viewer),
};

beforeEach(() => resetSupportTickets());

describe("support ticket links", () => {
  it("creates a ticket linked to an existing loan", () => {
    const t = createSupportTicket(deps, "alice", "Payment not showing", { type: "loan", id: "loan1" });
    expect(t.reference).toEqual({ type: "loan", id: "loan1" });
  });

  it("returns a record's linked tickets", () => {
    createSupportTicket(deps, "alice", "Name typo", { type: "applicant", id: "alice" });
    createSupportTicket(deps, "alice", "Unlinked question");
    expect(listTicketsForRecord(deps, "alice", { type: "applicant", id: "alice" })).toHaveLength(1);
  });

  it("rejects a link to a record that does not exist", () => {
    expect(() => createSupportTicket(deps, "alice", "Help", { type: "loan", id: "nope" })).toThrow(TicketLinkError);
  });

  it("applies the record's own access control", () => {
    createSupportTicket(deps, "alice", "Payment", { type: "loan", id: "loan1" });
    expect(() => listTicketsForRecord(deps, "bob", { type: "loan", id: "loan1" })).toThrow("Forbidden");
    expect(listTicketsForRecord(deps, "admin", { type: "loan", id: "loan1" })).toHaveLength(1);
  });
});
