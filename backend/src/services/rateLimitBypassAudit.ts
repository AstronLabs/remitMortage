import logger from "../utils/logger.js";

export interface RateLimitBypassGrant {
  callerId: string;
  grantedTo: string;
  reason: string;
  baselinePerMinute: number;
  createdAt: string;
}

export interface BypassAuditRecord {
  callerId: string;
  path: string;
  timestamp: string;
  anomalous: boolean;
}

const grants = new Map<string, RateLimitBypassGrant>();
const usageTimestamps = new Map<string, number[]>();

export function registerRateLimitBypass(grant: Omit<RateLimitBypassGrant, "createdAt">): RateLimitBypassGrant {
  const entry: RateLimitBypassGrant = {
    ...grant,
    createdAt: new Date().toISOString(),
  };
  grants.set(grant.callerId, entry);
  return entry;
}

export function listRateLimitBypasses(): RateLimitBypassGrant[] {
  return Array.from(grants.values());
}

export function recordBypassUsage(callerId: string, path: string, nowMs = Date.now()): BypassAuditRecord {
  const grant = grants.get(callerId);
  const windowStart = nowMs - 60_000;
  const recent = (usageTimestamps.get(callerId) ?? []).filter((ts) => ts >= windowStart);
  recent.push(nowMs);
  usageTimestamps.set(callerId, recent);

  const baseline = grant?.baselinePerMinute ?? 10;
  const anomalous = recent.length > baseline * 2;

  logger.warn("rate_limit_bypass_used", {
    callerId,
    grantedTo: grant?.grantedTo ?? "unknown",
    reason: grant?.reason ?? "unspecified",
    path,
    recentCount: recent.length,
  });

  if (anomalous) {
    logger.error("rate_limit_bypass_anomaly", {
      callerId,
      grantedTo: grant?.grantedTo ?? "unknown",
      recentCount: recent.length,
      baselinePerMinute: baseline,
    });
  }

  return {
    callerId,
    path,
    timestamp: new Date(nowMs).toISOString(),
    anomalous,
  };
}
