// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import {
  CorrectionError,
  decideCorrection,
  proposeCorrection,
  resetCorrectionRequests,
  type ApplicationRecord,
  type CorrectionDeps,
} from "../services/dataCorrectionRequests";

function harness() {
  const apps = new Map<string, ApplicationRecord>([
    ["app1", { id: "app1", applicantId: "alice", data: { fullName: "Alcie", income: 5000 } }],
    ["app2", { id: "app2", applicantId: "bob", data: { fullName: "Bob", income: 4000 } }],
  ]);
  const notices: Array<[string, string]> = [];
  const deps: CorrectionDeps = {
    getApplication: (id) => apps.get(id) ?? null,
    updateField: (id, field, value) => {
      apps.get(id)!.data[field] = value;
    },
    notify: (who, msg) => notices.push([who, msg]),
  };
  return { apps, notices, deps };
}

beforeEach(() => resetCorrectionRequests());

describe("applicant data corrections", () => {
  it("queues a proposal without changing stored data", () => {
    const { apps, deps } = harness();
    const req = proposeCorrection(deps, "alice", "app1", "fullName", "Alice");
    expect(req.status).toBe("PENDING");
    expect(apps.get("app1")!.data.fullName).toBe("Alcie");
  });

  it("applies the value on approval and notifies the applicant", () => {
    const { apps, notices, deps } = harness();
    const req = proposeCorrection(deps, "alice", "app1", "fullName", "Alice");
    decideCorrection(deps, req.id, "admin1", "APPROVED");
    expect(apps.get("app1")!.data.fullName).toBe("Alice");
    expect(notices[0][0]).toBe("alice");
  });

  it("keeps the original value on rejection, with a reason", () => {
    const { apps, notices, deps } = harness();
    const req = proposeCorrection(deps, "alice", "app1", "income", "9000");
    decideCorrection(deps, req.id, "admin1", "REJECTED", "Payslip shows 5000");
    expect(apps.get("app1")!.data.income).toBe(5000);
    expect(notices[0][1]).toContain("Payslip shows 5000");
  });

  it("refuses a correction to another applicant's record", () => {
    const { deps } = harness();
    expect(() => proposeCorrection(deps, "alice", "app2", "fullName", "Mallory")).toThrow(CorrectionError);
  });
});
