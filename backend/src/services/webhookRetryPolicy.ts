// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Per-subscription webhook retry backoff configuration within platform bounds
 * (issue #1198).
 *
 * Subscribers may configure their own retry count and initial backoff interval
 * within admin-configured platform minimum and maximum limits. Any out-of-bounds
 * or malformed value is rejected with a validation error (never silently clamped),
 * and subscriptions without custom settings fall back to the platform defaults.
 */

import { AppError } from "../errors/catalog.js";

export interface WebhookRetryPlatformLimits {
  minRetryCount: number;
  maxRetryCount: number;
  defaultRetryCount: number;
  minBackoffMs: number;
  maxBackoffMs: number;
  defaultBackoffMs: number;
}

export interface SubscriptionRetryConfigInput {
  retryCount?: number;
  backoffMs?: number;
  /** Alias accepted for convenience on API payloads. */
  backoffIntervalMs?: number;
}

export interface StoredSubscriptionRetryConfig {
  retryCount?: number;
  backoffMs?: number;
}

export interface ResolvedSubscriptionRetryPolicy {
  retryCount: number;
  /** Initial delivery attempt plus `retryCount` retries. */
  totalAttempts: number;
  backoffMs: number;
  isCustom: boolean;
}

export const DEFAULT_WEBHOOK_RETRY_PLATFORM_LIMITS: Readonly<WebhookRetryPlatformLimits> =
  Object.freeze({
    minRetryCount: 1,
    maxRetryCount: 10,
    // 4 retries + 1 initial attempt = 5 total attempts (matches legacy MAX_ATTEMPTS = 5).
    defaultRetryCount: 4,
    minBackoffMs: 100,
    maxBackoffMs: 60_000,
    defaultBackoffMs: 1_000,
  });

function parseEnvInt(raw: string | undefined, fallback: number): number {
  if (raw === undefined || raw.trim() === "") return fallback;
  const parsed = Number(raw);
  return Number.isInteger(parsed) ? parsed : fallback;
}

function buildInitialLimitsFromEnv(): WebhookRetryPlatformLimits {
  return {
    minRetryCount: parseEnvInt(
      process.env.WEBHOOK_RETRY_MIN_COUNT,
      DEFAULT_WEBHOOK_RETRY_PLATFORM_LIMITS.minRetryCount
    ),
    maxRetryCount: parseEnvInt(
      process.env.WEBHOOK_RETRY_MAX_COUNT,
      DEFAULT_WEBHOOK_RETRY_PLATFORM_LIMITS.maxRetryCount
    ),
    defaultRetryCount: parseEnvInt(
      process.env.WEBHOOK_RETRY_DEFAULT_COUNT,
      DEFAULT_WEBHOOK_RETRY_PLATFORM_LIMITS.defaultRetryCount
    ),
    minBackoffMs: parseEnvInt(
      process.env.WEBHOOK_RETRY_MIN_BACKOFF_MS,
      DEFAULT_WEBHOOK_RETRY_PLATFORM_LIMITS.minBackoffMs
    ),
    maxBackoffMs: parseEnvInt(
      process.env.WEBHOOK_RETRY_MAX_BACKOFF_MS,
      DEFAULT_WEBHOOK_RETRY_PLATFORM_LIMITS.maxBackoffMs
    ),
    defaultBackoffMs: parseEnvInt(
      process.env.WEBHOOK_RETRY_DEFAULT_BACKOFF_MS,
      DEFAULT_WEBHOOK_RETRY_PLATFORM_LIMITS.defaultBackoffMs
    ),
  };
}

let platformLimits: WebhookRetryPlatformLimits = buildInitialLimitsFromEnv();
const subscriptionConfigs = new Map<string, StoredSubscriptionRetryConfig>();

function assertNonNegativeInteger(value: unknown, field: string): number {
  if (typeof value !== "number" || !Number.isFinite(value) || !Number.isInteger(value)) {
    throw new AppError("VALIDATION_ERROR", `\`${field}\` must be an integer`);
  }
  if (value < 0) {
    throw new AppError("VALIDATION_ERROR", `\`${field}\` must be >= 0`);
  }
  return value;
}

function assertPositiveInteger(value: unknown, field: string): number {
  if (typeof value !== "number" || !Number.isFinite(value) || !Number.isInteger(value) || value <= 0) {
    throw new AppError("VALIDATION_ERROR", `\`${field}\` must be a positive integer`);
  }
  return value;
}

export function getWebhookRetryPlatformLimits(): WebhookRetryPlatformLimits {
  return { ...platformLimits };
}

export function setWebhookRetryPlatformLimits(
  update: Partial<WebhookRetryPlatformLimits>
): WebhookRetryPlatformLimits {
  const candidate: WebhookRetryPlatformLimits = {
    minRetryCount:
      update.minRetryCount !== undefined
        ? assertNonNegativeInteger(update.minRetryCount, "minRetryCount")
        : platformLimits.minRetryCount,
    maxRetryCount:
      update.maxRetryCount !== undefined
        ? assertNonNegativeInteger(update.maxRetryCount, "maxRetryCount")
        : platformLimits.maxRetryCount,
    defaultRetryCount:
      update.defaultRetryCount !== undefined
        ? assertNonNegativeInteger(update.defaultRetryCount, "defaultRetryCount")
        : platformLimits.defaultRetryCount,
    minBackoffMs:
      update.minBackoffMs !== undefined
        ? assertPositiveInteger(update.minBackoffMs, "minBackoffMs")
        : platformLimits.minBackoffMs,
    maxBackoffMs:
      update.maxBackoffMs !== undefined
        ? assertPositiveInteger(update.maxBackoffMs, "maxBackoffMs")
        : platformLimits.maxBackoffMs,
    defaultBackoffMs:
      update.defaultBackoffMs !== undefined
        ? assertPositiveInteger(update.defaultBackoffMs, "defaultBackoffMs")
        : platformLimits.defaultBackoffMs,
  };

  if (candidate.minRetryCount > candidate.maxRetryCount) {
    throw new AppError(
      "VALIDATION_ERROR",
      "`minRetryCount` cannot exceed `maxRetryCount`"
    );
  }
  if (
    candidate.defaultRetryCount < candidate.minRetryCount ||
    candidate.defaultRetryCount > candidate.maxRetryCount
  ) {
    throw new AppError(
      "VALIDATION_ERROR",
      `\`defaultRetryCount\` (${candidate.defaultRetryCount}) must fall within [${candidate.minRetryCount}, ${candidate.maxRetryCount}]`
    );
  }
  if (candidate.minBackoffMs > candidate.maxBackoffMs) {
    throw new AppError(
      "VALIDATION_ERROR",
      "`minBackoffMs` cannot exceed `maxBackoffMs`"
    );
  }
  if (
    candidate.defaultBackoffMs < candidate.minBackoffMs ||
    candidate.defaultBackoffMs > candidate.maxBackoffMs
  ) {
    throw new AppError(
      "VALIDATION_ERROR",
      `\`defaultBackoffMs\` (${candidate.defaultBackoffMs}) must fall within [${candidate.minBackoffMs}, ${candidate.maxBackoffMs}]`
    );
  }

  platformLimits = candidate;
  return { ...platformLimits };
}

export function resetWebhookRetryPlatformLimits(): WebhookRetryPlatformLimits {
  platformLimits = buildInitialLimitsFromEnv();
  return { ...platformLimits };
}

/**
 * Validate a subscriber's requested retry configuration against platform limits.
 * Rejects out-of-bounds values with `AppError("VALIDATION_ERROR", ...)` rather
 * than silently clamping or ignoring them.
 */
export function validateSubscriptionRetryConfig(
  input: SubscriptionRetryConfigInput | undefined | null,
  limits: WebhookRetryPlatformLimits = platformLimits
): StoredSubscriptionRetryConfig {
  if (!input) return {};

  if (
    input.backoffMs !== undefined &&
    input.backoffIntervalMs !== undefined &&
    input.backoffMs !== input.backoffIntervalMs
  ) {
    throw new AppError(
      "VALIDATION_ERROR",
      "`backoffMs` and `backoffIntervalMs` cannot specify conflicting values"
    );
  }

  const rawBackoff = input.backoffMs ?? input.backoffIntervalMs;
  const validated: StoredSubscriptionRetryConfig = {};

  if (input.retryCount !== undefined) {
    if (
      typeof input.retryCount !== "number" ||
      !Number.isFinite(input.retryCount) ||
      !Number.isInteger(input.retryCount)
    ) {
      throw new AppError("VALIDATION_ERROR", "`retryCount` must be an integer");
    }
    if (
      input.retryCount < limits.minRetryCount ||
      input.retryCount > limits.maxRetryCount
    ) {
      throw new AppError(
        "VALIDATION_ERROR",
        `\`retryCount\` must be between ${limits.minRetryCount} and ${limits.maxRetryCount} (got ${input.retryCount})`
      );
    }
    validated.retryCount = input.retryCount;
  }

  if (rawBackoff !== undefined) {
    if (
      typeof rawBackoff !== "number" ||
      !Number.isFinite(rawBackoff) ||
      !Number.isInteger(rawBackoff)
    ) {
      throw new AppError("VALIDATION_ERROR", "`backoffMs` must be an integer");
    }
    if (rawBackoff < limits.minBackoffMs || rawBackoff > limits.maxBackoffMs) {
      throw new AppError(
        "VALIDATION_ERROR",
        `\`backoffMs\` must be between ${limits.minBackoffMs} and ${limits.maxBackoffMs} ms (got ${rawBackoff})`
      );
    }
    validated.backoffMs = rawBackoff;
  }

  return validated;
}

export function setSubscriptionRetryConfig(
  subscriptionId: string,
  input: SubscriptionRetryConfigInput
): ResolvedSubscriptionRetryPolicy {
  if (!subscriptionId || subscriptionId.trim() === "") {
    throw new AppError("VALIDATION_ERROR", "`subscriptionId` is required");
  }
  const validated = validateSubscriptionRetryConfig(input);
  if (validated.retryCount === undefined && validated.backoffMs === undefined) {
    subscriptionConfigs.delete(subscriptionId);
  } else {
    const existing = subscriptionConfigs.get(subscriptionId) ?? {};
    subscriptionConfigs.set(subscriptionId, {
      ...existing,
      ...validated,
    });
  }
  return resolveSubscriptionRetryPolicy(subscriptionId);
}

export function getSubscriptionRetryConfig(
  subscriptionId: string
): StoredSubscriptionRetryConfig | null {
  const cfg = subscriptionConfigs.get(subscriptionId);
  return cfg ? { ...cfg } : null;
}

export function clearSubscriptionRetryConfig(
  subscriptionId: string
): ResolvedSubscriptionRetryPolicy {
  subscriptionConfigs.delete(subscriptionId);
  return resolveSubscriptionRetryPolicy(subscriptionId);
}

export function resetAllSubscriptionRetryConfigs(): void {
  subscriptionConfigs.clear();
}

/**
 * Resolve the effective retry policy for a subscription.
 * Honors custom `retryCount` and/or `backoffMs` when configured, falling back
 * to the platform default for any unconfigured field.
 */
export function resolveSubscriptionRetryPolicy(
  subscriptionId: string,
  inlineConfig?: SubscriptionRetryConfigInput | null
): ResolvedSubscriptionRetryPolicy {
  const limits = platformLimits;
  const stored = subscriptionConfigs.get(subscriptionId);
  const inlineValidated = inlineConfig
    ? validateSubscriptionRetryConfig(inlineConfig, limits)
    : undefined;

  const customRetryCount = inlineValidated?.retryCount ?? stored?.retryCount;
  const customBackoffMs = inlineValidated?.backoffMs ?? stored?.backoffMs;

  const retryCount = customRetryCount ?? limits.defaultRetryCount;
  const backoffMs = customBackoffMs ?? limits.defaultBackoffMs;
  const isCustom = customRetryCount !== undefined || customBackoffMs !== undefined;

  return {
    retryCount,
    totalAttempts: retryCount + 1,
    backoffMs,
    isCustom,
  };
}

/**
 * Compute backoff delay (ms) for a 0-based retry index (`retryIndex = 0` is the
 * delay after the initial attempt fails).
 */
export function computeSubscriptionBackoffMs(
  policy: Pick<ResolvedSubscriptionRetryPolicy, "backoffMs">,
  retryIndex: number,
  options?: {
    jitter?: boolean;
    random?: () => number;
    maxCapMs?: number;
  }
): number {
  const maxCapMs = options?.maxCapMs ?? Math.max(platformLimits.maxBackoffMs, policy.backoffMs);
  const base = Math.min(policy.backoffMs * 2 ** Math.max(0, retryIndex), maxCapMs);
  if (!options?.jitter) {
    return base;
  }
  const rand = options.random ?? Math.random;
  return Math.floor(rand() * base);
}

/**
 * Compute the deterministic exponential backoff wait schedule (one entry per
 * retry attempt) for a resolved subscription retry policy.
 */
export function computeRetryScheduleMs(
  policy: Pick<ResolvedSubscriptionRetryPolicy, "retryCount" | "backoffMs">
): number[] {
  const schedule: number[] = [];
  for (let i = 0; i < policy.retryCount; i++) {
    schedule.push(computeSubscriptionBackoffMs(policy, i, { jitter: false }));
  }
  return schedule;
}
