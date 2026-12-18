// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { act, render, screen, waitFor } from "@testing-library/react";
import ExportJobsList, { type ExportJob } from "../ExportJobsList";

const TS = "2026-12-01T10:00:00.000Z";

function job(overrides: Partial<ExportJob>): ExportJob {
  return {
    id: "job-1",
    kind: "loan_applications",
    status: "QUEUED",
    progress: null,
    error: null,
    createdAt: TS,
    startedAt: null,
    completedAt: null,
    ...overrides,
  };
}

function mockJobs(...responses: ExportJob[][]) {
  let call = 0;
  const fn = jest.fn(async () => {
    const jobs = responses[Math.min(call++, responses.length - 1)];
    return { ok: true, status: 200, json: async () => ({ jobs }) } as Response;
  });
  global.fetch = fn as unknown as typeof fetch;
  return fn;
}

afterEach(() => {
  jest.useRealTimers();
  jest.restoreAllMocks();
});

it("shows each status accurately, with progress for a running job", async () => {
  mockJobs([
    job({ id: "q", status: "QUEUED" }),
    job({ id: "r", status: "RUNNING", progress: { processedRows: 500, totalRows: 2000, percent: 25 } }),
    job({ id: "c", status: "COMPLETE", completedAt: TS }),
    job({ id: "f", status: "FAILED", error: "statement timeout" }),
  ]);
  render(<ExportJobsList />);

  expect(await screen.findByTestId("export-job-q")).toHaveTextContent("Queued");
  expect(screen.getByTestId("export-job-q")).toHaveTextContent("Waiting to start");
  expect(screen.getByTestId("export-job-r")).toHaveTextContent("Running");
  expect(screen.getByTestId("export-job-r")).toHaveTextContent("25% (500 of 2000 rows)");
  expect(screen.getByRole("progressbar")).toHaveAttribute("value", "25");
  expect(screen.getByTestId("export-job-c")).toHaveTextContent("Complete");
  expect(screen.getByTestId("export-job-f")).toHaveTextContent("Failed");
  expect(screen.getByTestId("export-job-f")).toHaveTextContent("statement timeout");
});

it("shows running progress as a row count when the total is unknown", async () => {
  mockJobs([job({ status: "RUNNING", progress: { processedRows: 120, totalRows: null, percent: null } })]);
  render(<ExportJobsList />);
  expect(await screen.findByText("120 rows so far")).toBeInTheDocument();
});

it("refreshes while a job is active and stops once it finishes", async () => {
  jest.useFakeTimers();
  const fetchMock = mockJobs(
    [job({ status: "RUNNING", progress: { processedRows: 10, totalRows: 40, percent: 25 } })],
    [job({ status: "COMPLETE", completedAt: TS })]
  );
  render(<ExportJobsList pollIntervalMs={1000} />);
  await waitFor(() => expect(screen.getByTestId("export-job-job-1")).toHaveAttribute("data-status", "running"));
  await act(async () => {
    jest.advanceTimersByTime(1000);
  });
  await waitFor(() => expect(screen.getByTestId("export-job-job-1")).toHaveAttribute("data-status", "complete"));
  const calls = fetchMock.mock.calls.length;
  await act(async () => {
    jest.advanceTimersByTime(5000);
  });
  expect(fetchMock.mock.calls.length).toBe(calls);
});

it("shows an empty state", async () => {
  mockJobs([]);
  render(<ExportJobsList />);
  expect(await screen.findByTestId("export-jobs-empty")).toBeInTheDocument();
});
