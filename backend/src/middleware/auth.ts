// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { Request, Response, NextFunction } from "express";
import { hasGrant, presets } from "../security/adminPermissions.js";
import jwt from "jsonwebtoken";
import { verifySessionToken } from "../services/jwtKeyRing.js";
import { loadConfig } from "../config.js";
import { IMPERSONATION_COOKIE, isImpersonationSessionActive } from "../services/impersonation.js";
import { tenantRateLimitMiddleware } from "./tenantRateLimit.js";
import { checkSession, touchSession } from "../services/userSessions.js";

export interface AuthenticatedRequest extends Request {
  user?: {
    walletAddress: string;
    network: string;
    sessionId?: string;
    /**
     * SHA-256 fingerprint of the device public key this session is bound to,
     * from the token's `dbk` claim (issue #886). Undefined on an unbound
     * session. `middleware/adminDeviceBinding.ts` is the only consumer.
     */
    deviceFingerprint?: string;
    impersonation?: {
      sessionId: string;
      adminAddress: string;
      readOnly: true;
    };
  };
  /**
   * How an admin-only route authenticated the caller. Set by
   * {@link requireAdmin}; device binding (issue #886) only applies to the
   * `session` path, since a static API key is a server-to-server credential
   * with no device to bind to.
   */
  adminAuth?: {
    via: "api_key" | "session";
    deviceFingerprint?: string;
  };
  workspaceAccess?: {
    workspaceId: string;
    role: string;
  };
}

/** The `dbk` claim of a verified session token, when it carries one. */
function deviceFingerprintOf(decoded: unknown): string | undefined {
  const claim = (decoded as { dbk?: unknown } | null)?.dbk;
  return typeof claim === "string" && claim.length > 0 ? claim : undefined;
}

/** HTTP methods that never mutate state — allowed through a read-only impersonation session. */
const SAFE_METHODS = new Set(["GET", "HEAD", "OPTIONS"]);

export async function authMiddleware(req: AuthenticatedRequest, res: Response, next: NextFunction) {
  // An active "view as user" support session takes priority over the caller's
  // own login cookie so an admin's regular session is never silently swapped
  // out — impersonation lives in its own cookie, checked first.
  const impersonationToken = req.cookies?.[IMPERSONATION_COOKIE];
  if (impersonationToken) {
    try {
      const decoded = jwt.verify(impersonationToken, process.env.JWT_SECRET || "default_jwt_secret") as {
        walletAddress: string;
        network: string;
        impersonation: { sessionId: string; adminAddress: string; readOnly: true };
      };

      const stillActive = await isImpersonationSessionActive(decoded.impersonation.sessionId);
      if (!stillActive) {
        res.status(401).json({
          error: "impersonation_session_ended",
          message: "This support session has ended or expired.",
        });
        return;
      }

      if (!SAFE_METHODS.has(req.method)) {
        res.status(403).json({
          error: "read_only_impersonation",
          message: "Mutating actions are disabled while viewing as another user.",
        });
        return;
      }

      req.user = decoded;
    } catch (err) {
      res.status(401).json({ error: "unauthorized", message: "Invalid or expired impersonation session" });
      return;
    }
    tenantRateLimitMiddleware(req, res, next);
    return;
  }

  // Accept token from HTTP-only cookie or Authorization: Bearer <token> header
  const authHeader = req.headers.authorization;
  const token =
    req.cookies?.token ||
    (authHeader?.startsWith("Bearer ") ? authHeader.slice(7) : undefined);

  if (!token) {
    res.status(401).json({ error: "unauthorized", message: "Authentication token missing" });
    return;
  }

  try {
    const decoded = verifySessionToken(token) as {
      walletAddress: string;
      network: string;
      sid?: string;
      sessionId?: string;
    };
    const sid = decoded.sid ?? decoded.sessionId;
    if (sid) {
      const { sessionIdleTimeoutMs, sessionMaxLifetimeMs } = loadConfig();
      const result = checkSession(sid, {
        idleTimeoutMs: sessionIdleTimeoutMs,
        maxLifetimeMs: sessionMaxLifetimeMs,
      });
      if (!result.active) {
        const isRevoked = result.reason === "revoked";
        const code = isRevoked ? "SESSION_REVOKED" : "SESSION_EXPIRED";
        res.status(401).json({
          error: code,
          code,
          message: isRevoked
            ? "This session has been revoked"
            : "This session has expired due to inactivity or maximum age.",
        });
        return;
      }
      touchSession(sid);
    }
    req.user = { ...decoded, sessionId: sid, deviceFingerprint: deviceFingerprintOf(decoded) };
  } catch (err) {
    res.status(401).json({ error: "unauthorized", message: "Invalid or expired token" });
    return;
  }
  tenantRateLimitMiddleware(req, res, next);
}

/** Populate a verified wallet identity when present, without requiring login. */
export function optionalAuthMiddleware(
  req: AuthenticatedRequest,
  _res: Response,
  next: NextFunction
) {
  const authHeader = req.headers.authorization;
  const token =
    req.cookies?.token ||
    (authHeader?.startsWith("Bearer ") ? authHeader.slice(7) : undefined);
  if (token) {
    try {
      req.user = verifySessionToken(token) as AuthenticatedRequest["user"];
    } catch {
      // Public endpoints remain available to anonymous callers.
    }
  }
  tenantRateLimitMiddleware(req, _res, next);
}

/**
 * Gates admin-only routes (e.g. the audit log query endpoint) behind a static
 * API key, kept separate from the wallet-based JWT flow in {@link authMiddleware}.
 */
export async function requireAdmin(req: AuthenticatedRequest, res: Response, next: NextFunction) {
  const authHeader = req.headers.authorization;
  const { adminApiKey } = loadConfig();
  const bearer = authHeader?.startsWith("Bearer ") ? authHeader.slice(7) : undefined;

  // API-key callers remain supported for admin-only endpoints that do not
  // require a wallet identity.
  if (bearer && bearer === adminApiKey && presets.api_key.includes("*")) {
    req.adminAuth = { via: "api_key" };
    tenantRateLimitMiddleware(req, res, next);
    return;
  }

  const token = req.cookies?.token || bearer;

  if (!token) {
    res.status(401).json({ error: "missing_authorization", message: "Authorization header or admin session is required" });
    return;
  }

  try {
    const decoded = verifySessionToken(token) as {
      walletAddress: string;
      network: string;
    };

    const deviceFingerprint = deviceFingerprintOf(decoded);
    req.user = { ...decoded, deviceFingerprint };
    req.adminAuth = { via: "session", deviceFingerprint };

  } catch (err) {
    res.status(401).json({ error: "unauthorized", message: "Invalid or expired token" });
    return;
  }
  const wallet = req.user.walletAddress;
  const fixed = wallet && wallet.toLowerCase() === process.env.ADMIN_WALLET_ADDRESS?.toLowerCase();
  if (!(fixed && presets.super_admin.includes("*")) && !await hasGrant(req, wallet)) {
    res.status(403).json({ error: "forbidden", message: "Admin access required" });
    return;
  }
  tenantRateLimitMiddleware(req, res, next);
}
