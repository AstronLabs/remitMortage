// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import type { Request, Response, NextFunction } from "express";
import { getRedisClient } from "../services/redis.js";
import { idempotencyKey } from "../utils/cacheKeys.js";
import logger from "../utils/logger.js";

export const DEFAULT_IDEMPOTENCY_TTL_SECONDS = 24 * 60 * 60;
export const MIN_IDEMPOTENCY_TTL_SECONDS = 60;
export const MAX_IDEMPOTENCY_TTL_SECONDS = 30 * 24 * 60 * 60;
export const MAX_IDEMPOTENCY_KEY_LENGTH = 255;

/** Marks a key whose first request has not finished yet. */
const IN_FLIGHT = "__in_flight__";

let ttlOverride: number | null = null;

function envTtlSeconds(): number {
  const raw = Number(process.env.IDEMPOTENCY_TTL_SECONDS);
  return Number.isInteger(raw) && raw >= MIN_IDEMPOTENCY_TTL_SECONDS && raw <= MAX_IDEMPOTENCY_TTL_SECONDS
    ? raw
    : DEFAULT_IDEMPOTENCY_TTL_SECONDS;
}

/** Seconds a stored idempotency key stays valid before it behaves as a fresh request. */
export function getIdempotencyTtlSeconds(): number {
  return ttlOverride ?? envTtlSeconds();
}

export function setIdempotencyTtlSeconds(seconds: number): void {
  if (
    !Number.isInteger(seconds) ||
    seconds < MIN_IDEMPOTENCY_TTL_SECONDS ||
    seconds > MAX_IDEMPOTENCY_TTL_SECONDS
  ) {
    throw new RangeError(
      `ttlSeconds must be an integer between ${MIN_IDEMPOTENCY_TTL_SECONDS} and ${MAX_IDEMPOTENCY_TTL_SECONDS}`
    );
  }
  ttlOverride = seconds;
}

/** Test hook: back to the environment default. */
export function resetIdempotencyTtlSeconds(): void {
  ttlOverride = null;
}

/**
 * Idempotency middleware for endpoints that create a resource.
 *
 * Accepts an optional `Idempotency-Key` header. The first request with a key
 * runs the handler and its 2xx response is stored. A repeat of the same key
 * (same caller, method and path) within the expiry window gets the stored
 * response back and never reaches the handler, so a retry after a timeout
 * cannot write twice. A repeat that arrives while the first is still running
 * gets 409, for the same reason. Failed (non-2xx) requests release the key so
 * the client can retry them.
 *
 * Keys expire after the admin-configurable TTL; an expired key is a new key.
 *
 * If Redis is unavailable, the middleware is a no-op so that a cache outage
 * never blocks writes.
 */
export function idempotencyMiddleware(
  req: Request,
  res: Response,
  next: NextFunction
): void {
  const key = req.headers["idempotency-key"];
  if (key === undefined) return next();

  if (typeof key !== "string" || key.length === 0 || key.length > MAX_IDEMPOTENCY_KEY_LENGTH) {
    res.status(400).json({
      error: "invalid_idempotency_key",
      message: `Idempotency-Key must be 1-${MAX_IDEMPOTENCY_KEY_LENGTH} characters`,
    });
    return;
  }

  const redis = getRedisClient();
  if (!redis) return next();

  const actor = (req as Request & { user?: { walletAddress?: string } }).user?.walletAddress ?? req.ip;
  const cacheKey = idempotencyKey(`${actor}:${req.method}:${req.baseUrl}${req.path}:${key}`);
  const ttl = getIdempotencyTtlSeconds();

  redis
    .set(cacheKey, IN_FLIGHT, "EX", ttl, "NX")
    .then(async (claimed) => {
      if (claimed === "OK") {
        interceptAndCache(res, redis, cacheKey, ttl);
        return next();
      }

      const stored = await redis.get(cacheKey);
      if (stored === null) {
        // Expired between the claim and the read: treat as a fresh request.
        interceptAndCache(res, redis, cacheKey, ttl);
        return next();
      }
      if (stored === IN_FLIGHT) {
        res.status(409).json({
          error: "idempotency_key_in_progress",
          message: "A request with this Idempotency-Key is still being processed",
        });
        return;
      }
      try {
        const parsed = JSON.parse(stored);
        res.setHeader("Idempotent-Replayed", "true");
        res.status(parsed.statusCode || 200).json(parsed.body);
      } catch {
        // Corrupted entry: overwrite it with this request's result.
        interceptAndCache(res, redis, cacheKey, ttl);
        next();
      }
    })
    .catch((err) => {
      logger.warn("Idempotency cache error, executing handler", { error: err });
      next();
    });
}

/**
 * Captures the handler's response and stores it under the key; releases the
 * key if the request does not end in a stored 2xx response.
 */
function interceptAndCache(
  res: Response,
  redis: NonNullable<ReturnType<typeof getRedisClient>>,
  cacheKey: string,
  ttl: number
): void {
  const originalJson = res.json.bind(res);
  let stored = false;

  res.json = function (body: unknown) {
    if (res.statusCode >= 200 && res.statusCode < 300) {
      stored = true;
      const payload = JSON.stringify({ statusCode: res.statusCode, body });
      redis.set(cacheKey, payload, "EX", ttl).catch((err) => {
        logger.warn("Idempotency cache write error", { error: err });
      });
    }
    return originalJson(body);
  };

  res.on("close", () => {
    if (stored) return;
    redis.del(cacheKey).catch((err) => {
      logger.warn("Idempotency key release error", { error: err });
    });
  });
}
