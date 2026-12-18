"use client";

import React, { useMemo, useState } from "react";

export interface JobRunRecord {
  id: string;
  ranAt: string;
  outcome: "success" | "failed";
  durationMs: number;
  message?: string;
}

export interface ScheduledJobHealth {
  name: string;
  lastRunAt: string;
  outcome: "success" | "failed";
  failureStreak: number;
  missedExpectedRun: boolean;
  recentRuns: JobRunRecord[];
}

export function isJobAlerting(job: ScheduledJobHealth): boolean {
  return job.failureStreak > 0 || job.missedExpectedRun;
}

export function sortJobsByAlertState(jobs: ScheduledJobHealth[]): ScheduledJobHealth[] {
  return [...jobs].sort((a, b) => {
    const aAlert = isJobAlerting(a) ? 1 : 0;
    const bAlert = isJobAlerting(b) ? 1 : 0;
    if (aAlert !== bAlert) return bAlert - aAlert;
    return b.failureStreak - a.failureStreak;
  });
}

export function ScheduledJobHealthView({ jobs }: { jobs: ScheduledJobHealth[] }) {
  const sorted = useMemo(() => sortJobsByAlertState(jobs), [jobs]);
  const [selectedJobName, setSelectedJobName] = useState<string | null>(null);
  const selectedJob = sorted.find((j) => j.name === selectedJobName) ?? null;

  return (
    <main className="mx-auto max-w-4xl space-y-6 p-6">
      <header>
        <h1 className="text-2xl font-bold">Scheduled Job Health</h1>
        <p className="text-sm text-neutral-500">
          Alerting jobs with active failure streaks or missed runs appear first.
        </p>
      </header>

      <ul className="space-y-3">
        {sorted.map((job) => {
          const alerting = isJobAlerting(job);
          return (
            <li
              key={job.name}
              data-alerting={alerting ? "true" : "false"}
              className={`rounded-lg border p-4 ${
                alerting ? "border-red-300 bg-red-50" : "border-neutral-200 bg-white"
              }`}
            >
              <div className="flex items-center justify-between gap-4">
                <div>
                  <div className="flex items-center gap-2">
                    <span className="font-semibold">{job.name}</span>
                    {alerting && (
                      <span className="rounded bg-red-600 px-2 py-0.5 text-xs font-medium text-white">
                        Alerting
                      </span>
                    )}
                  </div>
                  <p className="mt-1 text-xs text-neutral-600">
                    Last run: {job.lastRunAt} · Outcome: {job.outcome} · Failure streak:{" "}
                    {job.failureStreak}
                  </p>
                </div>
                <button
                  type="button"
                  onClick={() =>
                    setSelectedJobName((prev) => (prev === job.name ? null : job.name))
                  }
                  className="rounded border border-neutral-300 px-3 py-1.5 text-xs font-medium"
                >
                  {selectedJobName === job.name ? "Hide history" : "View history"}
                </button>
              </div>
            </li>
          );
        })}
      </ul>

      {selectedJob && (
        <section aria-label={`Recent history for ${selectedJob.name}`} className="rounded-lg border p-4">
          <h2 className="text-base font-semibold">Recent Runs: {selectedJob.name}</h2>
          <ul className="mt-3 space-y-2 text-xs">
            {selectedJob.recentRuns.map((run) => (
              <li key={run.id} className="flex justify-between border-b pb-2">
                <span>
                  {run.ranAt} — <strong>{run.outcome}</strong>
                  {run.message ? ` (${run.message})` : ""}
                </span>
                <span>{run.durationMs}ms</span>
              </li>
            ))}
          </ul>
        </section>
      )}
    </main>
  );
}

export default function AdminJobHealthPage() {
  return <ScheduledJobHealthView jobs={[]} />;
}
