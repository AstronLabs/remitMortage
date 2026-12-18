import {
  clearJobHealthState,
  getJobHealthDashboard,
  recordJobRun,
  registerScheduledJob,
} from "../services/scheduledJobHealth.js";

describe("Scheduled job health dashboard", () => {
  beforeEach(() => {
    clearJobHealthState();
  });

  it("tracks last run outcome and fires alert at failure streak threshold", () => {
    registerScheduledJob("repaymentAudit", {
      expectedIntervalMs: 60_000,
      failureThreshold: 2,
    });

    const t1 = new Date("2026-12-18T00:00:00.000Z");
    recordJobRun("repaymentAudit", "failure", t1);
    expect(getJobHealthDashboard(new Date("2026-12-18T00:00:10.000Z")).alerts).toHaveLength(0);

    recordJobRun("repaymentAudit", "failure", new Date("2026-12-18T00:00:20.000Z"));
    const dash = getJobHealthDashboard(new Date("2026-12-18T00:00:30.000Z"));
    expect(dash.jobs[0].lastOutcome).toBe("failure");
    expect(dash.jobs[0].consecutiveFailures).toBe(2);
    expect(dash.alerts).toEqual(
      expect.arrayContaining([
        expect.objectContaining({ jobName: "repaymentAudit", type: "failure_streak" }),
      ]),
    );
  });

  it("fires missed-run alert when expected interval is exceeded", () => {
    registerScheduledJob("escrowReconciliation", {
      expectedIntervalMs: 60_000,
      failureThreshold: 3,
    });

    const dash = getJobHealthDashboard(new Date("2026-12-18T00:05:00.000Z"));
    expect(dash.alerts).toEqual(
      expect.arrayContaining([
        expect.objectContaining({ jobName: "escrowReconciliation", type: "missed_run" }),
      ]),
    );
  });
});
