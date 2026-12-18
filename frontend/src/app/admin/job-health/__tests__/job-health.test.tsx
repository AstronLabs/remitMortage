import React from "react";
import { fireEvent, render, screen } from "@testing-library/react";
import {
  ScheduledJobHealth,
  ScheduledJobHealthView,
} from "../page";

describe("ScheduledJobHealthView (#1289)", () => {
  const jobs: ScheduledJobHealth[] = [
    {
      name: "ledger-reconciliation",
      lastRunAt: "2026-12-17T10:00:00Z",
      outcome: "success",
      failureStreak: 0,
      missedExpectedRun: false,
      recentRuns: [
        { id: "r1", ranAt: "2026-12-17T10:00:00Z", outcome: "success", durationMs: 120 },
      ],
    },
    {
      name: "autopay-dispatch",
      lastRunAt: "2026-12-17T09:55:00Z",
      outcome: "failed",
      failureStreak: 3,
      missedExpectedRun: false,
      recentRuns: [
        {
          id: "r2",
          ranAt: "2026-12-17T09:55:00Z",
          outcome: "failed",
          durationMs: 450,
          message: "RPC timeout",
        },
      ],
    },
  ];

  it("sorts alerting jobs to the top, marks them visually, and drills into recent history", () => {
    render(<ScheduledJobHealthView jobs={jobs} />);

    const items = screen.getAllByRole("listitem");
    expect(items[0]).toHaveAttribute("data-alerting", "true");
    expect(items[0]).toHaveTextContent("autopay-dispatch");
    expect(screen.getByText("Alerting")).toBeInTheDocument();

    fireEvent.click(screen.getAllByRole("button", { name: "View history" })[0]);
    expect(screen.getByText(/RPC timeout/)).toBeInTheDocument();
  });
});
