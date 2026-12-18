export type JobRunOutcome = "success" | "failure";

export interface ScheduledJobConfig {
  expectedIntervalMs: number;
  failureThreshold: number;
}

export interface ScheduledJobHealthRecord {
  jobName: string;
  lastRunAt: string | null;
  lastOutcome: JobRunOutcome | null;
  consecutiveFailures: number;
  expectedIntervalMs: number;
  failureThreshold: number;
  healthy: boolean;
}

export interface JobHealthAlert {
  jobName: string;
  type: "failure_streak" | "missed_run";
  message: string;
}

const jobConfigs = new Map<string, ScheduledJobConfig>();
const jobStates = new Map<string, ScheduledJobHealthRecord>();

export function registerScheduledJob(
  jobName: string,
  config: Partial<ScheduledJobConfig> = {},
): void {
  const existing = jobConfigs.get(jobName);
  const merged: ScheduledJobConfig = {
    expectedIntervalMs: config.expectedIntervalMs ?? existing?.expectedIntervalMs ?? 3_600_000,
    failureThreshold: config.failureThreshold ?? existing?.failureThreshold ?? 3,
  };
  jobConfigs.set(jobName, merged);
  if (!jobStates.has(jobName)) {
    jobStates.set(jobName, {
      jobName,
      lastRunAt: null,
      lastOutcome: null,
      consecutiveFailures: 0,
      expectedIntervalMs: merged.expectedIntervalMs,
      failureThreshold: merged.failureThreshold,
      healthy: true,
    });
  }
}

export function recordJobRun(
  jobName: string,
  outcome: JobRunOutcome,
  runAt: Date = new Date(),
): ScheduledJobHealthRecord {
  if (!jobConfigs.has(jobName)) {
    registerScheduledJob(jobName);
  }
  const cfg = jobConfigs.get(jobName)!;
  const prev = jobStates.get(jobName)!;
  const consecutiveFailures =
    outcome === "failure" ? prev.consecutiveFailures + 1 : 0;

  const updated: ScheduledJobHealthRecord = {
    jobName,
    lastRunAt: runAt.toISOString(),
    lastOutcome: outcome,
    consecutiveFailures,
    expectedIntervalMs: cfg.expectedIntervalMs,
    failureThreshold: cfg.failureThreshold,
    healthy: consecutiveFailures < cfg.failureThreshold,
  };
  jobStates.set(jobName, updated);
  return updated;
}

export function getJobHealthDashboard(now: Date = new Date()): {
  jobs: ScheduledJobHealthRecord[];
  alerts: JobHealthAlert[];
} {
  const jobs: ScheduledJobHealthRecord[] = [];
  const alerts: JobHealthAlert[] = [];
  const nowMs = now.getTime();

  for (const record of jobStates.values()) {
    let missedRun = false;
    if (record.lastRunAt === null) {
      missedRun = true;
    } else if (nowMs - new Date(record.lastRunAt).getTime() > record.expectedIntervalMs) {
      missedRun = true;
    }

    const streakExceeded = record.consecutiveFailures >= record.failureThreshold;
    if (streakExceeded) {
      alerts.push({
        jobName: record.jobName,
        type: "failure_streak",
        message: `${record.jobName} failed ${record.consecutiveFailures} consecutive times (threshold ${record.failureThreshold})`,
      });
    }
    if (missedRun) {
      alerts.push({
        jobName: record.jobName,
        type: "missed_run",
        message: `${record.jobName} missed its expected run interval of ${record.expectedIntervalMs}ms`,
      });
    }

    jobs.push({
      ...record,
      healthy: !streakExceeded && !missedRun,
    });
  }

  return { jobs, alerts };
}

export function clearJobHealthState(): void {
  jobConfigs.clear();
  jobStates.clear();
}
