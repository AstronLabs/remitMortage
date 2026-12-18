// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { Router, type Request } from "express";
import crypto from "crypto";
import jwt from "jsonwebtoken";
import { Keypair } from "@stellar/stellar-sdk";
import logger from "../utils/logger.js";
import { analyzeRemittanceHistory } from "../services/stellar.js";
import { hashReportContent, streamVerificationPdf, VerificationReport } from "../services/pdf.js";
import { calculateCreditScore } from "../services/scoring.js";
import { buildScoreLineageRecord } from "../services/scoreLineage.js";
import { validateVerificationBody, validateWalletAddress, validateMultiChainOwnership } from "../middleware/validate.js";
import {
  verificationChallengeRateLimiter,
  verificationOwnershipRateLimiter,
} from "../middleware/rateLimit.js";
import { prisma } from "../services/db.js";
import { loadConfig } from "../config.js";

// Simple in-memory report cache for generated verification reports
const reportStore = new Map<string, VerificationReport>();
import { createChallenge, consumeChallenge } from "../services/challengeStore.js";
import { verifyEvmSignature } from "../services/evm.js";
import { verifySolanaSignature } from "../services/solana.js";
import { upsertApplicant, createVerificationResult, getNotificationPreference } from "../services/db.js";
import {
  evaluateLoginLocation,
  recordLoginLocation,
  generateStepUpCode,
  verifyStepUpCode,
  getIpGeoLocation,
  LocationCheckResult,
} from "../services/locationAnomalyService.js";
import {
  deviceFingerprintFromHeaders,
  registerLoginDevice,
} from "../services/loginDeviceNotification.js";
import { logAudit } from "../services/audit.js";
import { sendStepUpCodeSms } from "../services/phoneVerification.js";
import {
  TRUSTED_DEVICE_COOKIE,
  getTrustPeriodDays,
  isTrustedDevice,
  trustDevice,
} from "../services/trustedDevices.js";
import { sendEmail, getBrandedHtml } from "../services/email.js";

/**
 * Best-effort email for a wallet, for the login-anomaly notification below.
 * Applicants have no dedicated email field — `NotificationPreference.email`
 * is the real one when set; otherwise falls back to the same
 * `<address>@example.com` placeholder `kycExpiryReminder.ts` already uses
 * when no real address is on file.
 */
async function resolveNotificationEmail(walletAddress: string): Promise<string> {
  const preference = await getNotificationPreference(walletAddress);
  return preference?.email || `${walletAddress}@example.com`;
}

/**
 * Notifies the user of a high-risk login and records it in the audit trail.
 * Fire-and-forget from the caller's perspective — a notification failure
 * should never block the step-up flow the user is already in.
 */
async function notifyLoginAnomaly(
  walletAddress: string,
  clientIp: string,
  check: LocationCheckResult
): Promise<void> {
  await logAudit({
    action: "login.location.anomaly",
    actorAddress: walletAddress,
    ipAddress: clientIp,
    metadata: {
      reason: check.reason,
      country: check.currentLocation.country,
      previousCountry: check.previousLocation?.country,
      speedKmH: check.calculatedSpeedKmH,
    },
  });

  try {
    const email = await resolveNotificationEmail(walletAddress);
    const html = getBrandedHtml(
      "Unusual Login Detected",
      `
        <h2>Unusual Login Detected</h2>
        <p>We noticed a login to your account that doesn't match your usual
           pattern: <strong>${check.reason ?? "unfamiliar location"}</strong>.</p>
        <p>We've required an extra verification step before this session is
           allowed to proceed. If this was you, complete the step-up
           verification to continue. If it wasn't, your account has not been
           accessed — no further action is needed, but consider rotating any
           credentials you can.</p>
      `
    );
    await sendEmail(email, "Unusual Login Detected on Your Account", html);
  } catch (err) {
    logger.error("[login-anomaly] failed to send notification email", { error: err, walletAddress });
  }
}

/**
 * Record the successful login as a session and, when its hashed device
 * fingerprint has not been seen for this wallet, send the new-device alert
 * (issue #992). The notification service is best-effort and never throws.
 */
async function recordLoginSession(
  req: Request,
  walletAddress: string
): Promise<{ sessionId: string; newDevice: boolean }> {
  const clientIp = (req.headers["x-forwarded-for"] as string) || req.ip || "127.0.0.1";
  const location = getIpGeoLocation(clientIp);

  const result = await registerLoginDevice({
    walletAddress,
    fingerprint: deviceFingerprintFromHeaders(req.headers as Record<string, unknown>),
    userAgent: typeof req.headers["user-agent"] === "string" ? req.headers["user-agent"] : undefined,
    coarseLocation: `${location.city}, ${location.country}`,
    ipAddress: clientIp,
  });

  return { sessionId: result.sessionId, newDevice: result.newDevice };
}

export const verificationRouter = Router();

/**
 * @openapi
 * /api/verification/check:
 *   post:
 *     summary: Analyze remittance payment history
 *     tags:
 *       - Verification
 *     description: |
 *       Accepts a Stellar sender wallet and recipient address, queries Horizon for
 *       outgoing USDC payments, and returns a remittance eligibility summary.
 *       The response also includes a `reportId` and `reportHash` — the SHA-256
 *       hash of the report content — ready for on-chain anchoring in the
 *       verification registry contract.
 *     requestBody:
 *       required: true
 *       content:
 *         application/json:
 *           schema:
 *             $ref: '#/components/schemas/VerificationCheckRequest'
 *     responses:
 *       200:
 *         description: Remittance analysis completed.
 *         content:
 *           application/json:
 *             schema:
 *               allOf:
 *                 - $ref: '#/components/schemas/RemittanceAnalysis'
 *                 - type: object
 *                   required: [reportId, generatedAt, reportHash]
 *                   properties:
 *                     reportId: { type: string, format: uuid }
 *                     generatedAt: { type: string, format: date-time }
 *                     reportHash: { type: string }
 *       400:
 *         description: Required request fields are missing or malformed.
 *         content:
 *           application/json:
 *             schema:
 *               $ref: '#/components/schemas/ValidationErrorResponse'
 *       500:
 *         description: Verification service failed unexpectedly.
 *         content:
 *           application/json:
 *             schema:
 *               $ref: '#/components/schemas/ErrorResponse'
 */
verificationRouter.post("/check", validateVerificationBody, async (req, res) => {
  try {
    const { senderAddress, recipientAddress } = req.body;
    const analysis = await analyzeRemittanceHistory(senderAddress, recipientAddress, {
      invalidateCache: true,
    });

    const reportId = crypto.randomUUID();
    const generatedAt = new Date().toISOString();
    const reportHash = hashReportContent(reportId, generatedAt, analysis);

    const report: VerificationReport = { reportId, generatedAt, analysis, reportHash };
    reportStore.set(reportId, report);

    // Persist applicant and verification result — non-blocking on failure
    try {
      const { score, modelVersion, breakdown, reasons } = calculateCreditScore(analysis);
      const lineage = buildScoreLineageRecord({ analysis, score, modelVersion });
      const applicant = await upsertApplicant(senderAddress, {
        verificationStatus: analysis.eligible ? "ELIGIBLE" : "INELIGIBLE",
        creditScore: score,
      });
      await createVerificationResult({
        applicantId: applicant.id,
        reportHash,
        totalPayments: analysis.totalPayments,
        totalVolume: Number(analysis.totalAmountUSDC),
        spanMonths: analysis.spanMonths,
        eligible: analysis.eligible,
        score,
        modelVersion,
        scoreBreakdown: breakdown,
        scoreReasons: reasons,
        lineage: {
          inputs: lineage.inputs,
          computedAt: lineage.computedAt,
          expiresAt: lineage.expiresAt,
        },
      });
    } catch (dbErr) {
      console.error("DB persist error (non-fatal):", dbErr);
    }

    res.json({ ...analysis, reportId, generatedAt, reportHash });
  } catch (error) {
    logger.error("Verification error", { error });
    res.status(500).json({ error: "Verification service failed" });
  }
});

/**
 * @openapi
 * /api/verification/report/{reportId}:
 *   get:
 *     summary: Download a PDF verification report
 *     description: |
 *       Streams a formatted, branded PDF report for the given report ID.
 *       The report includes the full RemittanceAnalysis result — sender/recipient
 *       addresses, payment history, eligibility verdict, and a SHA-256 hash
 *       footer for on-chain verification.
 *     tags:
 *       - Verification
 *     parameters:
 *       - in: path
 *         name: reportId
 *         required: true
 *         description: Unique report ID returned by POST /api/verification/check.
 *         schema:
 *           type: string
 *           format: uuid
 *     responses:
 *       200:
 *         description: PDF report streamed for download.
 *         content:
 *           application/pdf:
 *             schema:
 *               type: string
 *               format: binary
 *       404:
 *         description: Report not found.
 *         content:
 *           application/json:
 *             schema:
 *               $ref: '#/components/schemas/ErrorResponse'
 *       500:
 *         description: PDF generation failed unexpectedly.
 *         content:
 *           application/json:
 *             schema:
 *               $ref: '#/components/schemas/ErrorResponse'
 */
verificationRouter.get("/report/:reportId", async (req, res) => {
  try {
    const rawReportId = req.params.reportId;
    const reportId = Array.isArray(rawReportId) ? rawReportId[0] : rawReportId;
    const record = await prisma.verificationResult.findUnique({ where: { id: reportId } });

    if (!record) {
      return res.status(404).json({
        error: "report_not_found",
        message: `No report found for ID: ${reportId}`,
      });
    }

    const generated = (record as any).generatedAt ?? (record as any).analyzedAt ?? new Date();
    const report: VerificationReport = {
      reportId: record.id,
      generatedAt: new Date(generated).toISOString(),
      analysis: (record as any).analysis ?? {},
      reportHash: record.reportHash,
    };

    const filename = `remitmortgage-verification-${reportId.slice(0, 8)}.pdf`;

    res.setHeader("Content-Type", "application/pdf");
    res.setHeader(
      "Content-Disposition",
      `attachment; filename="${filename}"`
    );

    streamVerificationPdf(report, res);
  } catch (error) {
    logger.error("PDF generation error", { error });
    res.status(500).json({ error: "PDF generation failed" });
  }
});

/**
 * @openapi
 * /api/verification/score:
 *   post:
 *     summary: Calculate borrower credit score
 *     tags:
 *       - Verification
 *     description: Analyzes remittance history and calculates a 0-100 credit score with tier mapping.
 *     requestBody:
 *       required: true
 *       content:
 *         application/json:
 *           schema:
 *             $ref: '#/components/schemas/VerificationCheckRequest'
 *     responses:
 *       200:
 *         description: Scoring completed successfully.
 *       400:
 *         description: Missing fields.
 *       500:
 *         description: Scoring service failed.
 */
verificationRouter.post("/score", validateVerificationBody, async (req, res) => {
  try {
    const { senderAddress, recipientAddress } = req.body;
    const analysisResult = await analyzeRemittanceHistory(senderAddress, recipientAddress);
    const scoreResult = calculateCreditScore(analysisResult);
    res.json(scoreResult);
  } catch (error) {
    logger.error("Scoring error", { error });
    res.status(500).json({ error: "Scoring service failed" });
  }
});

/**
 * @openapi
 * /api/verification/challenge:
 *   post:
 *     summary: Issue a wallet-ownership challenge
 *     tags: [Verification]
 *     requestBody:
 *       required: true
 *       content:
 *         application/json:
 *           schema:
 *             type: object
 *             required: [walletAddress, network]
 *             properties:
 *               walletAddress:
 *                 type: string
 *               network:
 *                 type: string
 *                 enum: [stellar, ethereum, solana]
 *     responses:
 *       200:
 *         description: Challenge string to sign.
 *         content:
 *           application/json:
 *             schema:
 *               type: object
 *               required: [challenge]
 *               properties:
 *                 challenge: { type: string }
 *       400:
 *         description: Invalid or missing walletAddress / network.
 */
verificationRouter.post("/challenge", verificationChallengeRateLimiter, validateMultiChainOwnership, (req, res) => {
  const { walletAddress } = req.body;
  const challenge = createChallenge(walletAddress);
  res.json({ challenge });
});

/**
 * @openapi
 * /api/verification/verify-ownership:
 *   post:
 *     summary: Verify a signed wallet-ownership challenge
 *     tags: [Verification]
 *     requestBody:
 *       required: true
 *       content:
 *         application/json:
 *           schema:
 *             type: object
 *             required: [walletAddress, network, challenge, signature]
 *             properties:
 *               walletAddress:
 *                 type: string
 *               network:
 *                 type: string
 *                 enum: [stellar, ethereum, solana]
 *               challenge:
 *                 type: string
 *               signature:
 *                 type: string
 *                 description: Hex-encoded signature of the challenge.
 *     responses:
 *       200:
 *         description: Ownership verified.
 *       400:
 *         description: Missing required fields.
 *       401:
 *         description: Invalid signature.
 *       410:
 *         description: Challenge expired or already used.
 */
verificationRouter.post("/verify-ownership", verificationOwnershipRateLimiter, validateMultiChainOwnership, async (req, res) => {
  const { walletAddress, network, challenge, signature } = req.body;

  if (!challenge || !signature) {
    res.status(400).json({ error: "missing_field", message: "challenge and signature are required" });
    return;
  }

  const result = consumeChallenge(walletAddress, challenge);
  if (!result.ok) {
    res.status(410).json({ error: "challenge_invalid", reason: result.reason });
    return;
  }

  let valid = false;
  try {
    if (network === "stellar") {
      const keypair = Keypair.fromPublicKey(walletAddress);
      const messageBytes = Buffer.from(challenge, "utf8");
      const sigBytes = Buffer.from(signature, "hex");
      valid = keypair.verify(messageBytes, sigBytes);
    } else if (network === "ethereum") {
      valid = verifyEvmSignature(walletAddress, challenge, signature);
    } else if (network === "solana") {
      valid = verifySolanaSignature(walletAddress, challenge, signature);
    }
  } catch {
    valid = false;
  }

  if (!valid) {
    res.status(401).json({ error: "invalid_signature" });
    return;
  }

  const clientIp = (req.headers["x-forwarded-for"] as string) || req.ip || "127.0.0.1";
  const locationCheck = await evaluateLoginLocation(walletAddress, clientIp);

  // A device the user trusted after a previous step-up (issue #1105) skips
  // the location step-up until its trust period expires or it is revoked.
  const trustedDevice =
    locationCheck.requiresStepUp && isTrustedDevice(walletAddress, req.cookies?.[TRUSTED_DEVICE_COOKIE]);
  if (trustedDevice) {
    await logAudit({
      action: "login.stepup.skipped_trusted_device",
      actorAddress: walletAddress,
      ipAddress: clientIp,
      metadata: { reason: locationCheck.reason },
    });
  }

  if (locationCheck.requiresStepUp && !trustedDevice) {
    const stepUpCode = generateStepUpCode(walletAddress);
    // Only ever texted to a verified number; an unverified one is never used.
    await sendStepUpCodeSms(walletAddress, stepUpCode).catch((error) => {
      logger.warn("Step-up SMS delivery failed", { error });
    });
    await notifyLoginAnomaly(walletAddress, clientIp, locationCheck);
    res.status(202).json({
      verified: true,
      stepUpRequired: true,
      reason: locationCheck.reason,
      walletAddress,
      network,
      stepUpCode,
      message: "Anomalous login location detected. Step-up verification code required.",
    });
    return;
  }

  await recordLoginLocation(walletAddress, clientIp);
  const loginSession = await recordLoginSession(req, walletAddress);
  const { sessionMaxLifetimeMs } = loadConfig();

  const token = jwt.sign(
    { walletAddress, network, sid: loginSession.sessionId },
    process.env.JWT_SECRET || "default_jwt_secret",
    { expiresIn: Math.floor(sessionMaxLifetimeMs / 1000) }
  );

  res.clearCookie("session");
  res.cookie("token", token, {
    httpOnly: true,
    secure: process.env.NODE_ENV === "production",
    sameSite: "strict",
    maxAge: sessionMaxLifetimeMs,
  });

  res.json({
    verified: true,
    walletAddress,
    network,
    stepUpRequired: false,
    trustedDevice,
    newDevice: loginSession.newDevice,
  });
});

/**
 * @openapi
 * /api/verification/step-up:
 *   post:
 *     summary: Verify step-up confirmation code for anomalous logins
 *     tags: [Verification]
 *     requestBody:
 *       required: true
 *       content:
 *         application/json:
 *           schema:
 *             type: object
 *             required: [walletAddress, network, code]
 *             properties:
 *               walletAddress:
 *                 type: string
 *               network:
 *                 type: string
 *               code:
 *                 type: string
 *               trustDevice:
 *                 type: boolean
 *                 description: >-
 *                   Mark this device as trusted so later logins from it skip
 *                   step-up verification for the admin-configured trust period.
 *     responses:
 *       200:
 *         description: Step-up verification successful and session token granted.
 *       401:
 *         description: Invalid or expired confirmation code.
 */
verificationRouter.post("/step-up", async (req, res) => {
  const { walletAddress, network, code, trustDevice: shouldTrustDevice } = req.body;

  if (!walletAddress || !code) {
    res.status(400).json({ error: "missing_field", message: "walletAddress and code are required" });
    return;
  }

  const isValid = verifyStepUpCode(walletAddress, code);
  if (!isValid) {
    res.status(401).json({ error: "invalid_step_up_code", message: "Step-up code is invalid or expired" });
    return;
  }

  const clientIp = (req.headers["x-forwarded-for"] as string) || req.ip || "127.0.0.1";
  await recordLoginLocation(walletAddress, clientIp);
  await logAudit({
    action: "login.stepup.verified",
    actorAddress: walletAddress,
    ipAddress: clientIp,
  });
  const loginSession = await recordLoginSession(req, walletAddress);
  const { sessionMaxLifetimeMs } = loadConfig();

  const token = jwt.sign(
    { walletAddress, network: network || "stellar", sid: loginSession.sessionId },
    process.env.JWT_SECRET || "default_jwt_secret",
    { expiresIn: Math.floor(sessionMaxLifetimeMs / 1000) }
  );

  res.clearCookie("session");
  res.cookie("token", token, {
    httpOnly: true,
    secure: process.env.NODE_ENV === "production",
    sameSite: "strict",
    maxAge: sessionMaxLifetimeMs,
  });

  let trustedDeviceId: string | undefined;
  if (shouldTrustDevice === true) {
    const { token: deviceToken, device } = trustDevice(walletAddress, req.headers["user-agent"]);
    trustedDeviceId = device.deviceId;
    res.cookie(TRUSTED_DEVICE_COOKIE, deviceToken, {
      httpOnly: true,
      secure: process.env.NODE_ENV === "production",
      sameSite: "strict",
      maxAge: getTrustPeriodDays() * 24 * 60 * 60 * 1000,
    });
    await logAudit({
      action: "login.device.trusted",
      actorAddress: walletAddress,
      ipAddress: clientIp,
      metadata: { deviceId: device.deviceId, expiresAt: device.expiresAt },
    });
  }

  res.json({
    verified: true,
    walletAddress,
    network: network || "stellar",
    stepUpCompleted: true,
    newDevice: loginSession.newDevice,
    ...(trustedDeviceId ? { trustedDeviceId } : {}),
  });
});

