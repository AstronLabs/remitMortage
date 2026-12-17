"use client";
// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { useEffect, useState } from "react";

export const EXPORT_JOBS_POLL_MS = 5_000;

export type ExportJobStatus = "QUEUED" | "RUNNING" | "COMPLETE" | "FAILED";

export interface ExportJob {
  id: string;
  kind: string;
  status: ExportJobStatus;
  progress: { processedRows: number; totalRows: number | null; percent: number | null } | null;
  error: string | null;
  createdAt: string;
  startedAt: string | null;
  completedAt: string | null;
}

const STATUS_TEXT: Record<ExportJobStatus, string> = {
  QUEUED: "Queued",
  RUNNING: "Running",
  COMPLETE: "Complete",
  FAILED: "Failed",
};

function progressText(job: ExportJob): string | null {
  if (job.status !== "RUNNING" || !job.progress) return null;
  const { processedRows, totalRows, percent } = job.progress;
  if (percent !== null && totalRows !== null) return `${percent}% (${processedRows} of ${totalRows} rows)`;
  return `${processedRows} rows so far`;
}

/** The calling admin's jobs, or null when the request failed. Never throws. */
async function fetchExportJobs(): Promise<ExportJob[] | null> {
  try {
    const response = await fetch("/api/admin/export-jobs", { credentials: "include" });
    if (!response.ok) return null;
    const data = await response.json();
    return Array.isArray(data.jobs) ? data.jobs : [];
  } catch {
    return null;
  }
}

/**
 * The signed-in admin's own export requests with their current status
 * (issue #1199). Refreshes while any job is queued or running.
 */
export default function ExportJobsList({ pollIntervalMs = EXPORT_JOBS_POLL_MS }: { pollIntervalMs?: number }) {
  const [jobs, setJobs] = useState<ExportJob[] | null>(null);
  const [failed, setFailed] = useState(false);

  const active = !!jobs?.some((job) => job.status === "QUEUED" || job.status === "RUNNING");

  useEffect(() => {
    let cancelled = false;
    fetchExportJobs().then((result) => {
      if (cancelled) return;
      if (result) setJobs(result);
      setFailed(result === null);
    });
    return () => {
      cancelled = true;
    };
  }, []);

  // Poll only while a job is queued or running.
  useEffect(() => {
    if (!active) return;
    let cancelled = false;
    const timer = setInterval(() => {
      fetchExportJobs().then((result) => {
        if (cancelled) return;
        if (result) setJobs(result);
        setFailed(result === null);
      });
    }, pollIntervalMs);
    return () => {
      cancelled = true;
      clearInterval(timer);
    };
  }, [active, pollIntervalMs]);

  if (failed && !jobs) {
    return <p role="alert">Export status is unavailable right now. Try again shortly.</p>;
  }
  if (!jobs) return <p role="status">Loading your exports...</p>;
  if (jobs.length === 0) return <p data-testid="export-jobs-empty">You have not requested any exports yet.</p>;

  return (
    <table className="w-full text-left text-sm" data-testid="export-jobs">
      <caption className="sr-only">Your export requests</caption>
      <thead>
        <tr>
          <th scope="col">Export</th>
          <th scope="col">Requested</th>
          <th scope="col">Status</th>
          <th scope="col">Details</th>
        </tr>
      </thead>
      <tbody>
        {jobs.map((job) => (
          <tr key={job.id} data-testid={`export-job-${job.id}`} data-status={job.status.toLowerCase()}>
            <td>{job.kind.replace(/_/g, " ")}</td>
            <td>
              <time dateTime={job.createdAt}>{new Date(job.createdAt).toLocaleString()}</time>
            </td>
            <td>{STATUS_TEXT[job.status]}</td>
            <td>
              {job.status === "RUNNING" && job.progress?.percent != null && (
                <progress max={100} value={job.progress.percent} aria-label={`${job.kind} progress`} className="mr-2" />
              )}
              {progressText(job) ??
                (job.status === "FAILED"
                  ? job.error ?? "The export failed."
                  : job.status === "COMPLETE" && job.completedAt
                    ? `Finished ${new Date(job.completedAt).toLocaleString()}`
                    : job.status === "QUEUED"
                      ? "Waiting to start"
                      : "")}
            </td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}
