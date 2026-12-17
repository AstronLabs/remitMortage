// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import {
  resetReportSubscriptions,
  runDueSubscriptions,
  subscribe,
  unsubscribe,
  type ReportSubscriptionDeps,
} from "../services/reportSubscriptions";

function harness(activeAdmins: Set<string>) {
  const sent: Array<{ to: string; subject: string }> = [];
  const deps: ReportSubscriptionDeps = {
    isAdminActive: (id) => activeAdmins.has(id),
    getAdminEmail: (id) => `${id}@example.com`,
    generateReport: async (type) => ({ subject: `Report: ${type}`, html: `<p>${type}</p>` }),
    sendEmail: async (to, subject) => {
      sent.push({ to, subject });
      return true;
    },
    now: () => new Date("2026-01-08T00:00:00Z"),
  };
  return { sent, deps };
}

beforeEach(() => resetReportSubscriptions());

describe("scheduled report subscriptions", () => {
  it("fires a subscribed report once its cadence arrives", async () => {
    const { sent, deps } = harness(new Set(["admin1"]));
    subscribe("admin1", "portfolio-digest", "weekly", new Date("2026-01-01T00:00:00Z"));

    const result = await runDueSubscriptions(deps);
    expect(result.sent).toHaveLength(1);
    expect(sent).toEqual([{ to: "admin1@example.com", subject: "Report: portfolio-digest" }]);
  });

  it("does not send again before the next cadence tick", async () => {
    const { sent, deps } = harness(new Set(["admin1"]));
    subscribe("admin1", "portfolio-digest", "weekly", new Date("2026-01-01T00:00:00Z"));
    await runDueSubscriptions(deps);

    sent.length = 0;
    await runDueSubscriptions(deps);
    expect(sent).toHaveLength(0);
  });

  it("stops sending once unsubscribed", async () => {
    const { sent, deps } = harness(new Set(["admin1"]));
    const sub = subscribe("admin1", "portfolio-digest", "daily", new Date("2026-01-01T00:00:00Z"));
    unsubscribe(sub.id);

    await runDueSubscriptions(deps);
    expect(sent).toHaveLength(0);
  });

  it("skips a deactivated admin without sending", async () => {
    const { sent, deps } = harness(new Set());
    subscribe("admin1", "portfolio-digest", "daily", new Date("2026-01-01T00:00:00Z"));

    const result = await runDueSubscriptions(deps);
    expect(sent).toHaveLength(0);
    expect(result.skippedDeactivated).toHaveLength(1);
  });
});
