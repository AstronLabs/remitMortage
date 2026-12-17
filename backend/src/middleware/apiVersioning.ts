// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * API versioning policy enforcement (issues #847, #1195). See
 * docs/API_VERSIONING_POLICY.md for the full policy and rationale.
 *
 * Convention: this API is versioned by an `Api-Version` header, not a URL
 * path prefix (there is no `/api/v1/...`). Every existing endpoint is
 * implicitly version `CURRENT_API_VERSION` ("1") — introducing path-based
 * versioning retroactively would itself be the breaking change this policy
 * exists to prevent. A client may send `Api-Version: <n>` to declare which
 * version it expects; the server always echoes the version it actually
 * served back in the `Api-Version` response header (see
 * middleware/metricsMiddleware.ts, which also tags the per-version request
 * counter from the same header on every request).
 *
 * `deprecated()` is applied per-route to mark a specific endpoint
 * deprecated: it sets the `Deprecation` and `Sunset` headers (RFC 8594 /
 * RFC 9745), emits `Link` relations for the replacement endpoint
 * (`rel="successor-version"`) and migration documentation
 * (`rel="deprecation"`), and logs every access with caller metadata so
 * remaining integrators can be identified and followed up with before sunset.
 */

import type { Request, Response, NextFunction } from "express";
import logger from "../utils/logger.js";

export const CURRENT_API_VERSION = "1";

export interface DeprecationOptions {
  /** HTTP-date or ISO 8601 date the endpoint was marked deprecated. */
  deprecatedOn: string;
  /** HTTP-date or ISO 8601 date the endpoint will stop working. Must be in the future when registered. */
  sunsetOn: string;
  /** Path or URL of the replacement endpoint, if one exists. */
  successorPath?: string;
  /** URL or path to migration documentation for this deprecated endpoint. */
  migrationDocsUrl?: string;
  /** Free-text migration note surfaced in a custom header for humans reading responses/logs. */
  note?: string;
}

export interface DeprecatedEndpointEntry extends DeprecationOptions {
  method: string;
  path: string;
}

export interface DeprecatedEndpointCallerRecord {
  callerId: string;
  walletAddress: string | null;
  apiKeyId: string | null;
  ip: string | null;
  userAgent: string | null;
  apiVersion: string;
  requestCount: number;
  lastAccessedAt: string;
}

export interface DeprecatedEndpointUsageSummary {
  method: string;
  path: string;
  deprecatedOn: string;
  sunsetOn: string;
  successorPath: string | null;
  migrationDocsUrl: string | null;
  totalHits: number;
  lastAccessedAt: string;
  callers: DeprecatedEndpointCallerRecord[];
}

/**
 * Central registry of every endpoint marked deprecated via `deprecated()`
 * below. Populated as a side effect of applying the middleware to a route —
 * this is what backs `GET /api/admin/api-versions/usage`'s deprecation
 * listing, so the set of deprecated endpoints is visible without grepping
 * the codebase.
 */
export const DEPRECATED_ENDPOINTS: DeprecatedEndpointEntry[] = [];

interface InternalEndpointUsage {
  method: string;
  path: string;
  deprecatedOn: string;
  sunsetOn: string;
  successorPath: string | null;
  migrationDocsUrl: string | null;
  totalHits: number;
  lastAccessedAt: string;
  callers: Map<string, DeprecatedEndpointCallerRecord>;
}

const deprecatedUsageStore = new Map<string, InternalEndpointUsage>();

function toHttpDate(value: string): string {
  const date = new Date(value);
  return Number.isNaN(date.getTime()) ? value : date.toUTCString();
}

function buildDeprecationLinkHeader(options: DeprecationOptions): string | null {
  const links: string[] = [];
  if (options.successorPath) {
    links.push(`<${options.successorPath}>; rel="successor-version"`);
  }
  if (options.migrationDocsUrl) {
    links.push(`<${options.migrationDocsUrl}>; rel="deprecation"`);
  }
  return links.length > 0 ? links.join(", ") : null;
}

function extractCallerContext(req: Request): {
  callerId: string;
  walletAddress: string | null;
  apiKeyId: string | null;
  ip: string | null;
  userAgent: string | null;
  apiVersion: string;
} {
  const anyReq = req as Request & {
    user?: { walletAddress?: string };
    apiKey?: { id?: string; keyPrefix?: string };
    apiKeyId?: string;
  };
  const walletAddress =
    typeof anyReq.user?.walletAddress === "string" && anyReq.user.walletAddress.length > 0
      ? anyReq.user.walletAddress
      : null;
  const apiKeyId =
    (typeof anyReq.apiKey?.id === "string" && anyReq.apiKey.id) ||
    (typeof anyReq.apiKey?.keyPrefix === "string" && anyReq.apiKey.keyPrefix) ||
    (typeof anyReq.apiKeyId === "string" && anyReq.apiKeyId) ||
    null;
  const forwarded = req.headers?.["x-forwarded-for"];
  const forwardedIp =
    typeof forwarded === "string" && forwarded.trim().length > 0
      ? forwarded.split(",")[0].trim()
      : null;
  const ip = forwardedIp ?? (typeof req.ip === "string" && req.ip.length > 0 ? req.ip : null);
  const userAgent =
    typeof req.headers?.["user-agent"] === "string" && req.headers["user-agent"].length > 0
      ? req.headers["user-agent"]
      : null;
  const declaredVersion = req.headers?.["api-version"];
  const apiVersion =
    typeof declaredVersion === "string" && declaredVersion.trim().length > 0
      ? declaredVersion.trim()
      : CURRENT_API_VERSION;

  const callerId =
    walletAddress ??
    (apiKeyId ? `apikey:${apiKeyId}` : null) ??
    (ip ? `ip:${ip}` : null) ??
    (userAgent ? `ua:${userAgent}` : "anonymous");

  return { callerId, walletAddress, apiKeyId, ip, userAgent, apiVersion };
}

function recordDeprecatedUsage(
  method: string,
  path: string,
  options: DeprecationOptions,
  caller: ReturnType<typeof extractCallerContext>,
  accessedAt: string
): void {
  const key = `${method} ${path}`;
  let entry = deprecatedUsageStore.get(key);
  if (!entry) {
    entry = {
      method,
      path,
      deprecatedOn: options.deprecatedOn,
      sunsetOn: options.sunsetOn,
      successorPath: options.successorPath ?? null,
      migrationDocsUrl: options.migrationDocsUrl ?? null,
      totalHits: 0,
      lastAccessedAt: accessedAt,
      callers: new Map(),
    };
    deprecatedUsageStore.set(key, entry);
  }

  entry.totalHits += 1;
  entry.lastAccessedAt = accessedAt;

  const existingCaller = entry.callers.get(caller.callerId);
  if (existingCaller) {
    existingCaller.requestCount += 1;
    existingCaller.lastAccessedAt = accessedAt;
    existingCaller.userAgent = caller.userAgent ?? existingCaller.userAgent;
    existingCaller.ip = caller.ip ?? existingCaller.ip;
  } else {
    entry.callers.set(caller.callerId, {
      callerId: caller.callerId,
      walletAddress: caller.walletAddress,
      apiKeyId: caller.apiKeyId,
      ip: caller.ip,
      userAgent: caller.userAgent,
      apiVersion: caller.apiVersion,
      requestCount: 1,
      lastAccessedAt: accessedAt,
    });
  }
}

export function getDeprecatedEndpointUsage(): DeprecatedEndpointUsageSummary[] {
  const out: DeprecatedEndpointUsageSummary[] = [];
  for (const entry of deprecatedUsageStore.values()) {
    out.push({
      method: entry.method,
      path: entry.path,
      deprecatedOn: entry.deprecatedOn,
      sunsetOn: entry.sunsetOn,
      successorPath: entry.successorPath,
      migrationDocsUrl: entry.migrationDocsUrl,
      totalHits: entry.totalHits,
      lastAccessedAt: entry.lastAccessedAt,
      callers: [...entry.callers.values()].map((c) => ({ ...c })),
    });
  }
  return out;
}

export function resetDeprecatedEndpointUsage(): void {
  deprecatedUsageStore.clear();
}

/**
 * Marks a route deprecated. Pass the method and the FULL mounted path
 * (including the router's own base path, since that's what's useful in a
 * visibility report) explicitly rather than inferring them from the
 * request — inferring from `req` would only populate the registry after a
 * request actually hits the route, leaving a freshly deployed deprecation
 * invisible until then. Register it like any other route middleware:
 *
 *   router.get("/old-thing", deprecated("GET", "/api/old-thing", {
 *     deprecatedOn: "2026-10-01",
 *     sunsetOn: "2027-01-01",
 *     successorPath: "/api/new-thing",
 *     migrationDocsUrl: "https://docs.remitmortgage.com/migrations/old-thing",
 *   }), handler)
 */
export function deprecated(method: string, path: string, options: DeprecationOptions) {
  const normalizedMethod = method.toUpperCase();
  DEPRECATED_ENDPOINTS.push({ ...options, method: normalizedMethod, path });

  return function deprecationMiddleware(req: Request, res: Response, next: NextFunction): void {
    const deprecationHeader = toHttpDate(options.deprecatedOn);
    const sunsetHeader = toHttpDate(options.sunsetOn);

    res.setHeader("Deprecation", deprecationHeader);
    res.setHeader("Sunset", sunsetHeader);

    const linkHeader = buildDeprecationLinkHeader(options);
    if (linkHeader) {
      res.setHeader("Link", linkHeader);
    }
    if (options.note) {
      res.setHeader("X-Deprecation-Notice", options.note);
    }

    const accessedAt = new Date().toISOString();
    const caller = extractCallerContext(req);
    recordDeprecatedUsage(normalizedMethod, path, options, caller, accessedAt);

    logger.warn("[deprecation] deprecated endpoint called", {
      method: normalizedMethod,
      path,
      deprecatedOn: options.deprecatedOn,
      sunsetOn: options.sunsetOn,
      successorPath: options.successorPath ?? null,
      migrationDocsUrl: options.migrationDocsUrl ?? null,
      callerId: caller.callerId,
      walletAddress: caller.walletAddress,
      apiKeyId: caller.apiKeyId,
      ip: caller.ip,
      userAgent: caller.userAgent,
      apiVersion: caller.apiVersion,
    });

    next();
  };
}
