// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Automated verification provider outage detection and manual review fallback
 * (issue #1196).
 *
 * Follows the existing health-check monitor pattern (`rpcHealthMonitor.ts` /
 * `routes/health.ts`): probes automated identity and employment verification
 * providers, detects outages automatically, routes incoming applicant
 * verification requests to a manual review queue while a provider is down
 * (instead of failing or hanging), and automatically resumes automated
 * verification once the provider's health check recovers.
 */

import crypto from "crypto";
import logger from "../utils/logger.js";
import { AppError } from "../errors/catalog.js";

export type VerificationProviderKind = "identity" | "employment";

export interface VerificationHealthCheckResult {
  status: "healthy" | "unhealthy";
  latencyMs: number;
  error?: string;
  checkedAt: string;
}

export type VerificationProviderProber = () => Promise<{
  healthy: boolean;
  error?: string;
}>;

export interface VerificationHealthTransition {
  provider: VerificationProviderKind;
  type: "outage_detected" | "recovered";
  detail: string;
  checkedAt: string;
}

export interface VerificationProviderHealthMonitorOptions {
  probers?: Partial<Record<VerificationProviderKind, VerificationProviderProber>>;
  onTransition?: (event: VerificationHealthTransition) => void | Promise<void>;
  timeoutMs?: number;
  failureThreshold?: number;
  now?: () => number;
}

const DEFAULT_PROBE_TIMEOUT_MS = 3_000;

function withProbeTimeout<T>(operation: Promise<T>, timeoutMs: number): Promise<T> {
  let timer: NodeJS.Timeout | undefined;
  const timeout = new Promise<never>((_, reject) => {
    timer = setTimeout(
      () => reject(new Error(`Verification provider probe timed out after ${timeoutMs}ms`)),
      timeoutMs
    );
  });
  return Promise.race([operation, timeout]).finally(() => clearTimeout(timer));
}

export class VerificationProviderHealthMonitor {
  private readonly probers: Record<VerificationProviderKind, VerificationProviderProber>;
  private readonly onTransition?: (event: VerificationHealthTransition) => void | Promise<void>;
  private readonly timeoutMs: number;
  private readonly failureThreshold: number;
  private readonly now: () => number;
  private readonly states = new Map<VerificationProviderKind, VerificationHealthCheckResult>();
  private readonly consecutiveFailures = new Map<VerificationProviderKind, number>();
  private timer: NodeJS.Timeout | null = null;

  constructor(options: VerificationProviderHealthMonitorOptions = {}) {
    const healthyDefault: VerificationProviderProber = async () => ({ healthy: true });
    this.probers = {
      identity: options.probers?.identity ?? healthyDefault,
      employment: options.probers?.employment ?? healthyDefault,
    };
    this.onTransition = options.onTransition;
    this.timeoutMs = options.timeoutMs ?? DEFAULT_PROBE_TIMEOUT_MS;
    this.failureThreshold = Math.max(1, options.failureThreshold ?? 1);
    this.now = options.now ?? Date.now;
  }

  setProber(kind: VerificationProviderKind, prober: VerificationProviderProber): void {
    this.probers[kind] = prober;
  }

  async checkProviderOnce(kind: VerificationProviderKind): Promise<VerificationHealthCheckResult> {
    const start = this.now();
    const checkedAt = new Date(start).toISOString();
    const wasOutage = this.isProviderOutage(kind);

    let next: VerificationHealthCheckResult;
    try {
      const probe = await withProbeTimeout(this.probers[kind](), this.timeoutMs);
      if (probe.healthy) {
        this.consecutiveFailures.set(kind, 0);
        next = {
          status: "healthy",
          latencyMs: Math.max(0, this.now() - start),
          checkedAt,
        };
      } else {
        const count = (this.consecutiveFailures.get(kind) ?? 0) + 1;
        this.consecutiveFailures.set(kind, count);
        next = {
          status: count >= this.failureThreshold ? "unhealthy" : "healthy",
          latencyMs: Math.max(0, this.now() - start),
          error: probe.error ?? `${kind} verification provider reported unhealthy`,
          checkedAt,
        };
      }
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      const count = (this.consecutiveFailures.get(kind) ?? 0) + 1;
      this.consecutiveFailures.set(kind, count);
      next = {
        status: count >= this.failureThreshold ? "unhealthy" : "healthy",
        latencyMs: Math.max(0, this.now() - start),
        error: message,
        checkedAt,
      };
    }

    this.states.set(kind, next);
    const isNowOutage = next.status === "unhealthy";

    if (!wasOutage && isNowOutage) {
      const detail = `Automated ${kind} verification provider outage detected (${next.error ?? "unhealthy"}); routing requests to manual review.`;
      logger.warn("[verification-health] outage detected", { provider: kind, error: next.error });
      this.emitTransition({ provider: kind, type: "outage_detected", detail, checkedAt });
    } else if (wasOutage && !isNowOutage) {
      const detail = `Automated ${kind} verification provider recovered; resuming automated verification.`;
      logger.info("[verification-health] provider recovered", { provider: kind });
      this.emitTransition({ provider: kind, type: "recovered", detail, checkedAt });
    }

    return next;
  }

  async checkAllOnce(): Promise<Record<VerificationProviderKind, VerificationHealthCheckResult>> {
    const [identity, employment] = await Promise.all([
      this.checkProviderOnce("identity"),
      this.checkProviderOnce("employment"),
    ]);
    return { identity, employment };
  }

  /** True while the specified automated provider is detected as down. */
  isProviderOutage(kind: VerificationProviderKind): boolean {
    return this.states.get(kind)?.status === "unhealthy";
  }

  getProviderHealth(kind: VerificationProviderKind): VerificationHealthCheckResult {
    return (
      this.states.get(kind) ?? {
        status: "healthy",
        latencyMs: 0,
        checkedAt: new Date(this.now()).toISOString(),
      }
    );
  }

  getAllHealth(): Record<VerificationProviderKind, VerificationHealthCheckResult> {
    return {
      identity: this.getProviderHealth("identity"),
      employment: this.getProviderHealth("employment"),
    };
  }

  start(intervalMs = 30_000): void {
    if (this.timer) return;
    void this.checkAllOnce().catch((err) => {
      logger.error("[verification-health] initial check failed", {
        error: err instanceof Error ? err.message : String(err),
      });
    });
    this.timer = setInterval(() => {
      void this.checkAllOnce().catch((err) => {
        logger.error("[verification-health] scheduled check failed", {
          error: err instanceof Error ? err.message : String(err),
        });
      });
    }, intervalMs);
    this.timer.unref?.();
  }

  stop(): void {
    if (this.timer) {
      clearInterval(this.timer);
      this.timer = null;
    }
  }

  reset(): void {
    this.stop();
    this.states.clear();
    this.consecutiveFailures.clear();
  }

  private emitTransition(event: VerificationHealthTransition): void {
    if (!this.onTransition) return;
    void Promise.resolve()
      .then(() => this.onTransition!(event))
      .catch((err) => {
        logger.error("[verification-health] transition callback failed", {
          error: err instanceof Error ? err.message : String(err),
        });
      });
  }
}

// ---------------------------------------------------------------------------
// Manual verification fallback queue
// ---------------------------------------------------------------------------

export type ManualVerificationReviewStatus =
  | "PENDING_MANUAL_REVIEW"
  | "APPROVED"
  | "REJECTED";

export interface ManualVerificationReviewItem {
  id: string;
  provider: VerificationProviderKind;
  applicantAddress: string;
  applicantId: string | null;
  reason: string;
  metadata: Record<string, unknown>;
  status: ManualVerificationReviewStatus;
  queuedAt: string;
  reviewedAt: string | null;
  reviewedBy: string | null;
  notes: string | null;
}

const manualReviewQueue = new Map<string, ManualVerificationReviewItem>();

export function enqueueManualVerificationReview(input: {
  provider: VerificationProviderKind;
  applicantAddress: string;
  applicantId?: string | null;
  reason?: string;
  metadata?: Record<string, unknown>;
  now?: Date;
}): ManualVerificationReviewItem {
  if (!input.applicantAddress || input.applicantAddress.trim() === "") {
    throw new AppError("VALIDATION_ERROR", "`applicantAddress` is required");
  }
  const queuedAt = (input.now ?? new Date()).toISOString();
  const item: ManualVerificationReviewItem = {
    id: crypto.randomUUID(),
    provider: input.provider,
    applicantAddress: input.applicantAddress.trim(),
    applicantId: input.applicantId ?? null,
    reason: input.reason ?? `${input.provider}_provider_outage`,
    metadata: { ...(input.metadata ?? {}) },
    status: "PENDING_MANUAL_REVIEW",
    queuedAt,
    reviewedAt: null,
    reviewedBy: null,
    notes: null,
  };
  manualReviewQueue.set(item.id, item);
  logger.info("[verification-fallback] routed applicant verification to manual review queue", {
    queueId: item.id,
    provider: item.provider,
    applicantAddress: item.applicantAddress,
    reason: item.reason,
  });
  return { ...item, metadata: { ...item.metadata } };
}

export function listManualVerificationQueue(filter?: {
  provider?: VerificationProviderKind;
  status?: ManualVerificationReviewStatus;
  applicantAddress?: string;
}): ManualVerificationReviewItem[] {
  const items: ManualVerificationReviewItem[] = [];
  for (const item of manualReviewQueue.values()) {
    if (filter?.provider && item.provider !== filter.provider) continue;
    if (filter?.status && item.status !== filter.status) continue;
    if (filter?.applicantAddress && item.applicantAddress !== filter.applicantAddress) continue;
    items.push({ ...item, metadata: { ...item.metadata } });
  }
  return items;
}

export function getManualVerificationReviewItem(
  id: string
): ManualVerificationReviewItem | null {
  const item = manualReviewQueue.get(id);
  return item ? { ...item, metadata: { ...item.metadata } } : null;
}

export function resolveManualVerificationReview(input: {
  id: string;
  decision: "APPROVED" | "REJECTED";
  reviewedBy: string;
  notes?: string;
  now?: Date;
}): ManualVerificationReviewItem {
  const existing = manualReviewQueue.get(input.id);
  if (!existing) {
    throw new AppError("NOT_FOUND", `Manual verification review '${input.id}' not found`);
  }
  if (existing.status !== "PENDING_MANUAL_REVIEW") {
    throw new AppError(
      "CONFLICT",
      `Manual verification review '${input.id}' is already ${existing.status}`
    );
  }
  if (input.decision !== "APPROVED" && input.decision !== "REJECTED") {
    throw new AppError("VALIDATION_ERROR", "`decision` must be APPROVED or REJECTED");
  }
  if (!input.reviewedBy || input.reviewedBy.trim() === "") {
    throw new AppError("VALIDATION_ERROR", "`reviewedBy` is required");
  }

  existing.status = input.decision;
  existing.reviewedBy = input.reviewedBy.trim();
  existing.reviewedAt = (input.now ?? new Date()).toISOString();
  existing.notes = input.notes?.trim() ?? null;
  return { ...existing, metadata: { ...existing.metadata } };
}

// ---------------------------------------------------------------------------
// Process-wide singleton & fallback runner
// ---------------------------------------------------------------------------

let sharedMonitor = new VerificationProviderHealthMonitor();

export function getVerificationProviderHealthMonitor(): VerificationProviderHealthMonitor {
  return sharedMonitor;
}

export function setVerificationProviderHealthMonitor(
  monitor: VerificationProviderHealthMonitor
): void {
  sharedMonitor.stop();
  sharedMonitor = monitor;
}

export function resetVerificationFallbackState(): void {
  sharedMonitor.reset();
  manualReviewQueue.clear();
}

export interface ExecuteWithManualFallbackInput<TAutomated, TFallback> {
  provider: VerificationProviderKind;
  applicantAddress: string;
  applicantId?: string | null;
  metadata?: Record<string, unknown>;
  monitor?: VerificationProviderHealthMonitor;
  runAutomated: () => Promise<TAutomated>;
  onManualFallback: (queueItem: ManualVerificationReviewItem) => Promise<TFallback> | TFallback;
}

/**
 * Runs `runAutomated` when the provider is healthy, or routes automatically
 * to the manual review queue when the health monitor detects an outage.
 * Once the health monitor detects recovery, subsequent calls automatically
 * return to `runAutomated`.
 */
export async function executeVerificationWithManualFallback<TAutomated, TFallback>(
  input: ExecuteWithManualFallbackInput<TAutomated, TFallback>
): Promise<TAutomated | TFallback> {
  const monitor = input.monitor ?? sharedMonitor;
  if (monitor.isProviderOutage(input.provider)) {
    const health = monitor.getProviderHealth(input.provider);
    const queueItem = enqueueManualVerificationReview({
      provider: input.provider,
      applicantAddress: input.applicantAddress,
      applicantId: input.applicantId ?? null,
      reason: health.error ?? `${input.provider}_provider_outage`,
      metadata: input.metadata,
    });
    return await input.onManualFallback(queueItem);
  }

  return await input.runAutomated();
}

export interface IdentityVerificationOutcome {
  mode: "AUTOMATED" | "MANUAL_FALLBACK";
  status: "VERIFIED" | "PENDING_MANUAL_REVIEW";
  applicantAddress: string;
  extractedFields: {
    name: string | null;
    idNumber: string | null;
    address: string | null;
  } | null;
  manualReviewQueueId: string | null;
  message: string;
}

/**
 * Identity verification path with automatic manual-review fallback during
 * detected identity-provider outages.
 */
export async function verifyIdentityWithManualFallback(input: {
  applicantAddress: string;
  applicantId?: string | null;
  documentId?: string;
  runAutomatedExtract: () => Promise<{
    success: boolean;
    fields: { name: string | null; idNumber: string | null; address: string | null };
    error: string | null;
  }>;
  monitor?: VerificationProviderHealthMonitor;
}): Promise<IdentityVerificationOutcome> {
  return executeVerificationWithManualFallback({
    provider: "identity",
    applicantAddress: input.applicantAddress,
    applicantId: input.applicantId ?? null,
    metadata: input.documentId ? { documentId: input.documentId } : undefined,
    monitor: input.monitor,
    runAutomated: async () => {
      const result = await input.runAutomatedExtract();
      if (!result.success) {
        const item = enqueueManualVerificationReview({
          provider: "identity",
          applicantAddress: input.applicantAddress,
          applicantId: input.applicantId ?? null,
          reason: result.error ?? "identity_provider_extraction_failed",
          metadata: input.documentId ? { documentId: input.documentId } : undefined,
        });
        return {
          mode: "MANUAL_FALLBACK" as const,
          status: "PENDING_MANUAL_REVIEW" as const,
          applicantAddress: input.applicantAddress,
          extractedFields: null,
          manualReviewQueueId: item.id,
          message:
            "Automated identity verification is unavailable; your document has been queued for manual review.",
        };
      }
      return {
        mode: "AUTOMATED" as const,
        status: "VERIFIED" as const,
        applicantAddress: input.applicantAddress,
        extractedFields: result.fields,
        manualReviewQueueId: null,
        message: "Identity verified automatically.",
      };
    },
    onManualFallback: (queueItem) => ({
      mode: "MANUAL_FALLBACK" as const,
      status: "PENDING_MANUAL_REVIEW" as const,
      applicantAddress: input.applicantAddress,
      extractedFields: null,
      manualReviewQueueId: queueItem.id,
      message:
        "Automated identity verification is temporarily down; your application has been routed to manual review.",
    }),
  });
}
