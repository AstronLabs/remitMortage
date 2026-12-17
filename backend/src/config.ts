// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/** Environment configuration with validation. */

import fs from "fs";
import path from "path";

export type StellarNetwork = "testnet" | "mainnet" | "futurenet" | "standalone";

const NETWORK_PASSPHRASE_DEFAULTS: Record<StellarNetwork, string> = {
  testnet: "Test SDF Network ; September 2015",
  mainnet: "Public Global Stellar Network ; September 2015",
  futurenet: "Test SDF Future Network ; October 2022",
  standalone: "Standalone Network ; February 2017",
};

export interface Config {
  port: number;
  stellarNetwork: StellarNetwork;
  networkPassphrase: string;
  horizonUrl: string;
  sorobanRpcUrl: string;
  sorobanRpcUrls: string[];
  escrowContractId: string;
  lendingPoolContractId: string;
  usdcTokenId: string;
  pinataApiKey: string;
  pinataSecretApiKey: string;
  /** Secondary IPFS provider API key for redundancy (e.g., NFT.storage or Web3.storage). */
  secondaryIpfsProvider: "nft.storage" | "web3.storage" | null;
  /** Secondary IPFS provider API key. */
  secondaryIpfsApiKey: string | null;
  smtpHost: string;
  smtpPort: number;
  smtpUser: string;
  smtpPass: string;
  smtpFrom: string;
  /** SendGrid API key used by the event-driven email alerting service. */
  sendgridApiKey: string;
  /** Verified sender address for SendGrid alert emails. */
  sendgridFrom: string;
  /**
   * Shared secret the email provider's bounce/complaint webhook must present
   * (`x-webhook-token` header or `token` query param). The webhook rejects
   * every request while this is empty.
   */
  emailWebhookSecret: string;
  /** Map of on-chain borrower address -> alert recipient email address. */
  alertRecipients: Record<string, string>;
  /** Fallback recipient used when a borrower address has no mapped email. */
  alertDefaultRecipient: string;
  webhookSecret: string;
  /** Recipient notified when a webhook signing key auto-rotates. Rotation still runs if unset. */
  webhookRotationNotifyEmail: string;
  /**
   * Maximum accepted difference (ms) between a webhook's signed timestamp and
   * the receiver's clock. Requests outside this window are rejected even with
   * a valid signature (issue #991). Defaults to 5 minutes.
   */
  webhookSignatureToleranceMs: number;
  allowedOrigins: string[];
  adminApiKey: string;
  /**
   * Wallet addresses (lowercased) eligible to approve a four-eyes approval
   * request (issue #841), in addition to the single ADMIN_WALLET_ADDRESS.
   * A request's own requester is never an eligible approver for it even if
   * their address is in this list. Two or more distinct admin identities
   * must be configured across ADMIN_WALLET_ADDRESS + this list for any
   * four-eyes request to ever be approvable.
   */
  fourEyesApproverAddresses: string[];
  /** How long a pending four-eyes request stays approvable before it expires. */
  fourEyesApprovalExpiryHours: number;
  redisUrl: string | null;
  redisClusterEnabled: boolean;
  redisClusterNodes: string[];
  remittanceCacheTtl: number;
  /** KMS-managed Key Encryption Keys, keyed by rotation version (e.g. "v1", "v2"). */
  kmsKeyVersions: Record<string, string>;
  /** The key version used to wrap newly-generated data keys. Existing files keep unwrapping with the version they were sealed under. */
  kmsActiveKeyVersion: string;
  /** Signing secret for temporary IAM-style KYC document decryption tokens. */
  kycOperatorSecret: string;
  /** Secret used to sign output verification proofs. */
  backendSigningSecret: string;
  /** Private key for the Irys bundler node to pay for Arweave uploads. */
  irysPrivateKey: string;
  /** Network token used for Irys payments (e.g. "matic", "ethereum"). */
  irysNetworkToken: string;
  /** Lifetime (seconds) of a temporary KYC decryption access token. */
  kycAccessTokenTtlSeconds: number;
  /** Maximum base fee for Stellar transactions (in stroops). */
  maxStellarBaseFee: number;
  /** Maximum base fee for EVM transactions (in wei). */
  maxEvmBaseFee: number;
  /** Maximum base fee for Solana transactions (in lamports). */
  maxSolanaBaseFee: number;
  /**
   * Incoming webhook URL (Slack or Discord) used to alert operators when a
   * Soroban RPC node becomes unhealthy or recovers. Null disables alerting.
   */
  alertWebhookUrl: string | null;
  /**
   * Maximum number of ledgers a node may lag behind the best-observed node
   * before it is flagged as suffering a sync delay.
   */
  rpcSyncLagThreshold: number;
  /**
   * Minimum retained ledger window (latest − oldest) a node must expose before
   * it is flagged for insufficient ledger history. 0 disables the check.
   */
  rpcMinLedgerRetention: number;
  /** Interval (ms) between background Soroban RPC health probes. */
  rpcHealthCheckIntervalMs: number;
  /** Per-status SLA window in hours for loan applications. */
  applicationSlaHours: Record<string, number>;
  /**
   * Hours an application may sit in a single review stage before the
   * stuck-stage alert fires. Overridable per scan from the admin endpoint.
   */
  reviewStageStuckThresholdHours: number;
  /** Fallback recipient email for ops SLA alerts. */
  opsFallbackAlertEmail: string;
  /** Incoming Slack webhook URL for ops SLA alerts. */
  opsSlackWebhookUrl: string | null;
  /** Recipient email for compliance and referential integrity audit alerts. */
  complianceAlertEmail: string;
  /** Incoming Slack webhook URL for compliance and referential integrity audit alerts. */
  complianceSlackWebhookUrl: string | null;
  /** Number of days expired session/refresh tokens are retained before being purged. */
  sessionTokenRetentionDays: number;
  /** Max time (ms) a session stays valid without any authenticated request (idle timeout). */
  sessionIdleTimeoutMs: number;
  /** Hard upper bound (ms) on total session lifetime regardless of activity. */
  sessionMaxLifetimeMs: number;
  /** Compliance-reviewed retention window for soft-deleted borrower profiles. */
  borrowerRecordRetentionDays: number;
  /** Compliance-reviewed retention window for soft-deleted loan applications. */
  loanRecordRetentionDays: number;
  /** Days a computed score's data-lineage record is kept before it is purged. */
  scoreLineageRetentionDays: number;
  /** Days of inactivity before a Draft loan application is flagged as stale and the applicant notified. */
  draftStaleThresholdDays: number;
  /** Days after a stale notice before an unresumed Draft is soft-deleted (expired). */
  draftStaleExpiryGraceDays: number;
  /** Days before a KYC document's expiry that the first ("far") reminder goes out. */
  kycExpiryReminderFarDays: number;
  /** Days before a KYC document's expiry that the second, more urgent ("near") reminder goes out. */
  kycExpiryReminderNearDays: number;
  /** When true, registration requires a valid unused invite code (soft-launch gating). */
  inviteCodeRequired: boolean;
  /** When true, new applications are auto-assigned to an active reviewer (issue #621). */
  assignmentQueueEnabled: boolean;
  /** Duration (ms) above which a database operation is captured as a slow query (issue #583). */
  slowQueryThresholdMs: number;
  /**
   * Payroll/income verification provider endpoint (issue #802). Null leaves
   * the Null provider active — every employer is reported not covered and
   * applicants fall back to manual document review.
   */
  payrollVerificationApiUrl: string | null;
  /** Bearer token sent to the payroll verification provider. */
  payrollVerificationApiKey: string | null;
  sanctionsProviderUrl: string | null;
  sanctionsProviderApiKey: string | null;
  /** ISO 3166-1 alpha-2 country codes from which API access is blocked (issue #1029). */
  restrictedCountries: string[];
  /** CIDR IP ranges that bypass the country restriction for internal tooling (issue #1029). */
  countryOverrideIpRanges: string[];
  /** Backup KYC provider endpoint. Null leaves failover disabled. */
  kycBackupProviderUrl: string | null;
  /** Bearer token sent to the backup KYC provider. */
  kycBackupProviderApiKey: string | null;
  /** Consecutive primary KYC provider failures before failover activates. */
  kycFailoverThreshold: number;
  /** Per-call timeout (ms) for each KYC provider. */
  kycProviderTimeoutMs: number;
  /** How long (ms) to stay on the backup before probing the primary again. */
  kycFailoverCooldownMs: number;
  /** Alert again when failover is still active after this long (ms). */
  kycFailoverAlertAfterMs: number;
  /**
   * Postal address verification/standardization provider endpoint (issue
   * #791). Null leaves the Null provider active — every submitted address
   * is then saved as-is and flagged UNVERIFIED for manual review.
   */
  addressVerificationApiUrl: string | null;
  /** Bearer token sent to the address verification provider. */
  addressVerificationApiKey: string | null;
  /** Per-call timeout (ms) for the address verification provider. */
  addressVerificationTimeoutMs: number;
  /** HMAC key for applicant tax ID hashes used in duplicate detection. */
  taxIdHashSecret: string;
  /** Webhook delivery p95 latency (ms) above which an endpoint is flagged (issue #619). */
  webhookLatencySlaMs: number;
  /** Default rolling window (minutes) for the webhook latency report. */
  webhookLatencyWindowMinutes: number;
  /** Raw white-label tenant records from TENANT_BRANDING (validated in services/tenant.ts). */
  tenantBranding: unknown[];
  /** Whether the usage analytics pipeline records events (ANALYTICS_ENABLED !== "false"). */
  analyticsEnabled: boolean;
  /** Consecutive fully-failed dispatch cycles before a webhook subscription is auto-paused. */
  webhookAutoDisableFailureThreshold: number;
  /** How long (ms) a subscription must be failing continuously before it is auto-paused. */
  webhookAutoDisableStaleAfterMs: number;
  /** Optional email notified when a webhook subscription is auto-paused. */
  webhookAutoDisableNotifyEmail: string | null;
  /** Maximum serialized size (bytes) of one outbound webhook delivery body before it is paginated (issue #1100). */
  webhookMaxPayloadSize: number;
  /**
   * Recipient notified when an admin session is rejected by device binding
   * (issue #886) — a copied cookie, a revoked device, a replayed signature.
   * Empty disables the email; the audit entry is written either way.
   */
  adminAlertEmail: string;
}

/** Parses APPLICATION_SLA_HOURS (a JSON map of status -> SLA hours). */
function parseApplicationSlaHours(raw: string | undefined): Record<string, number> {
  const defaults: Record<string, number> = {
    Pending: 48,
    Disbursing: 24,
  };
  if (!raw) return defaults;
  try {
    const parsed = JSON.parse(raw);
    if (parsed && typeof parsed === "object" && !Array.isArray(parsed)) {
      return { ...defaults, ...parsed };
    }
  } catch {
    // fallback
  }
  return defaults;
}

/** Parses KMS_KEY_VERSIONS (a JSON map of version -> 64-hex-char key) with a dev-safe fallback. */
function parseKmsKeyVersions(raw: string | undefined): Record<string, string> {
  const devDefault = { v1: "0".repeat(64) };
  if (!raw) return devDefault;
  try {
    const parsed = JSON.parse(raw);
    if (parsed && typeof parsed === "object" && !Array.isArray(parsed)) {
      return parsed as Record<string, string>;
    }
  } catch {
    // fall through to the dev default below
  }
  return devDefault;
}

/** Parses TENANT_BRANDING (a JSON array of tenant branding records). */
function parseTenantBranding(raw: string | undefined): unknown[] {
  if (!raw) return [];
  try {
    const parsed = JSON.parse(raw);
    if (Array.isArray(parsed)) return parsed;
  } catch {
    // malformed input falls back to no extra tenants
  }
  return [];
}

/** Parses ALERT_RECIPIENTS (a JSON map of borrower address -> email address). */
function parseAlertRecipients(raw: string | undefined): Record<string, string> {
  if (!raw) return {};
  try {
    const parsed = JSON.parse(raw);
    if (parsed && typeof parsed === "object" && !Array.isArray(parsed)) {
      return parsed as Record<string, string>;
    }
  } catch {
    // malformed input falls back to an empty map
  }
  return {};
}

/**
 * Reads the documented CORS origins for the current environment from
 * config/allowed-origins.json (issue #682). This file is the single source
 * of truth checked by scripts/detect-cors-drift.sh in CI; ALLOWED_ORIGINS
 * still overrides it when explicitly set, e.g. for local overrides.
 */
function loadDocumentedAllowedOrigins(env: string): string[] {
  try {
    const resolvedPath = fs.existsSync(path.resolve(process.cwd(), "config/allowed-origins.json"))
      ? path.resolve(process.cwd(), "config/allowed-origins.json")
      : path.resolve(process.cwd(), "backend/config/allowed-origins.json");

    if (fs.existsSync(resolvedPath)) {
      const parsed = JSON.parse(fs.readFileSync(resolvedPath, "utf8"));
      const origins = parsed?.[env];
      if (Array.isArray(origins) && origins.every((o) => typeof o === "string")) {
        return origins;
      }
    }
  } catch {
    // malformed or missing file falls back to the hardcoded development default
  }
  return ["http://localhost:3000", "http://localhost:4000"];
}

export function loadConfig(): Config {
  return {
    port: parseInt(process.env.PORT || "4000", 10),
    stellarNetwork: (process.env.STELLAR_NETWORK as StellarNetwork) || "testnet",
    networkPassphrase:
      process.env.STELLAR_NETWORK_PASSPHRASE ||
      NETWORK_PASSPHRASE_DEFAULTS[
        (process.env.STELLAR_NETWORK as StellarNetwork) || "testnet"
      ],
    horizonUrl:
      process.env.HORIZON_URL || "https://horizon-testnet.stellar.org",
    sorobanRpcUrl:
      process.env.SOROBAN_RPC_URL || "https://soroban-testnet.stellar.org",
    sorobanRpcUrls: process.env.SOROBAN_RPC_URLS
      ? process.env.SOROBAN_RPC_URLS.split(",").map((url) => url.trim())
      : [process.env.SOROBAN_RPC_URL || "https://soroban-testnet.stellar.org"],
    escrowContractId: process.env.ESCROW_CONTRACT_ID || "",
    lendingPoolContractId: process.env.LENDING_POOL_CONTRACT_ID || "",
    usdcTokenId: process.env.USDC_TOKEN_ID || "",
    pinataApiKey: process.env.PINATA_API_KEY || "",
    pinataSecretApiKey: process.env.PINATA_SECRET_API_KEY || "",
    secondaryIpfsProvider: (process.env.SECONDARY_IPFS_PROVIDER as "nft.storage" | "web3.storage") || null,
    secondaryIpfsApiKey: process.env.SECONDARY_IPFS_API_KEY || null,
    smtpHost: process.env.SMTP_HOST || "localhost",
    smtpPort: parseInt(process.env.SMTP_PORT || "587", 10),
    smtpUser: process.env.SMTP_USER || "",
    smtpPass: process.env.SMTP_PASS || "",
    smtpFrom: process.env.SMTP_FROM || "no-reply@remitmortgage.com",
    sendgridApiKey: process.env.SENDGRID_API_KEY || "",
    sendgridFrom:
      process.env.SENDGRID_FROM ||
      process.env.SMTP_FROM ||
      "no-reply@remitmortgage.com",
    emailWebhookSecret: process.env.EMAIL_WEBHOOK_SECRET || "",
    alertRecipients: parseAlertRecipients(process.env.ALERT_RECIPIENTS),
    alertDefaultRecipient: process.env.ALERT_DEFAULT_RECIPIENT || "",
    webhookSecret: process.env.WEBHOOK_SECRET || "default_signing_secret_key",
    webhookRotationNotifyEmail: process.env.WEBHOOK_ROTATION_NOTIFY_EMAIL || "",
    webhookSignatureToleranceMs: parseInt(
      process.env.WEBHOOK_SIGNATURE_TOLERANCE_MS || String(5 * 60 * 1_000),
      10
    ),
    allowedOrigins: process.env.ALLOWED_ORIGINS
      ? process.env.ALLOWED_ORIGINS.split(",").map((origin) => origin.trim())
      : loadDocumentedAllowedOrigins(process.env.NODE_ENV || "development"),
    adminApiKey: process.env.ADMIN_API_KEY || "default_admin_api_key",
    fourEyesApproverAddresses: String(process.env.FOUR_EYES_APPROVER_ADDRESSES || "")
      .split(",")
      .map((s) => s.trim().toLowerCase())
      .filter(Boolean),
    fourEyesApprovalExpiryHours: parseInt(process.env.FOUR_EYES_APPROVAL_EXPIRY_HOURS || "24", 10),
    redisUrl: process.env.REDIS_URL || null,
    redisClusterEnabled: process.env.REDIS_CLUSTER_ENABLED === "true",
    redisClusterNodes: process.env.REDIS_CLUSTER_NODES
      ? process.env.REDIS_CLUSTER_NODES.split(",").map((n) => n.trim())
      : [],
    remittanceCacheTtl: parseInt(process.env.REMITTANCE_CACHE_TTL || "300", 10),
    kmsKeyVersions: parseKmsKeyVersions(process.env.KMS_KEY_VERSIONS),
    kmsActiveKeyVersion: process.env.KMS_ACTIVE_KEY_VERSION || "v1",
    kycOperatorSecret: process.env.KYC_OPERATOR_SECRET || "default_kyc_operator_secret",
    backendSigningSecret: process.env.BACKEND_SIGNING_SECRET || "default_backend_signing_secret",
    irysPrivateKey: process.env.IRYS_PRIVATE_KEY || "",
    irysNetworkToken: process.env.IRYS_NETWORK_TOKEN || "matic",
    kycAccessTokenTtlSeconds: parseInt(process.env.KYC_ACCESS_TOKEN_TTL || "300", 10),
    maxStellarBaseFee: parseInt(process.env.MAX_STELLAR_BASE_FEE || "100000", 10),
    maxEvmBaseFee: parseInt(process.env.MAX_EVM_BASE_FEE || "100000000000", 10),
    maxSolanaBaseFee: parseInt(process.env.MAX_SOLANA_BASE_FEE || "10000", 10),
    alertWebhookUrl: process.env.ALERT_WEBHOOK_URL || null,
    rpcSyncLagThreshold: parseInt(process.env.RPC_SYNC_LAG_THRESHOLD || "100", 10),
    rpcMinLedgerRetention: parseInt(process.env.RPC_MIN_LEDGER_RETENTION || "0", 10),
    rpcHealthCheckIntervalMs: parseInt(
      process.env.RPC_HEALTH_CHECK_INTERVAL_MS || "60000",
      10
    ),
    applicationSlaHours: parseApplicationSlaHours(process.env.APPLICATION_SLA_HOURS),
    reviewStageStuckThresholdHours: parseInt(
      process.env.REVIEW_STAGE_STUCK_THRESHOLD_HOURS || "72",
      10
    ),
    opsFallbackAlertEmail:
      process.env.OPS_FALLBACK_ALERT_EMAIL ||
      process.env.ALERT_DEFAULT_RECIPIENT ||
      "ops@remitmortgage.com",
    opsSlackWebhookUrl:
      process.env.OPS_SLACK_WEBHOOK_URL ||
      process.env.SLACK_WEBHOOK_URL ||
      process.env.ALERT_WEBHOOK_URL ||
      null,
    sessionTokenRetentionDays: parseInt(
      process.env.SESSION_TOKEN_RETENTION_DAYS ||
        process.env.RETENTION_DAYS ||
        "7",
      10
    ),
    sessionIdleTimeoutMs: parseInt(
      process.env.SESSION_IDLE_TIMEOUT_MS || "1800000",
      10
    ),
    sessionMaxLifetimeMs: parseInt(
      process.env.SESSION_MAX_LIFETIME_MS || "86400000",
      10
    ),
    borrowerRecordRetentionDays: parseInt(
      process.env.BORROWER_RECORD_RETENTION_DAYS || "2555",
      10
    ),
    loanRecordRetentionDays: parseInt(
      process.env.LOAN_RECORD_RETENTION_DAYS || "2555",
      10
    ),
    scoreLineageRetentionDays: parseInt(
      process.env.SCORE_LINEAGE_RETENTION_DAYS || "365",
      10
    ),
    draftStaleThresholdDays: parseInt(
      process.env.DRAFT_STALE_THRESHOLD_DAYS || "90",
      10
    ),
    draftStaleExpiryGraceDays: parseInt(
      process.env.DRAFT_STALE_EXPIRY_GRACE_DAYS || "7",
      10
    ),
    kycExpiryReminderFarDays: parseInt(
      process.env.KYC_EXPIRY_REMINDER_FAR_DAYS || "30",
      10
    ),
    kycExpiryReminderNearDays: parseInt(
      process.env.KYC_EXPIRY_REMINDER_NEAR_DAYS || "7",
      10
    ),
    inviteCodeRequired: process.env.INVITE_CODE_REQUIRED === "true",
    // Default on: the assignment queue is additive and best-effort.
    assignmentQueueEnabled: process.env.ASSIGNMENT_QUEUE_ENABLED !== "false",
    slowQueryThresholdMs: parseInt(process.env.SLOW_QUERY_THRESHOLD_MS || "200", 10),
    payrollVerificationApiUrl: process.env.PAYROLL_VERIFICATION_API_URL || null,
    payrollVerificationApiKey: process.env.PAYROLL_VERIFICATION_API_KEY || null,
    sanctionsProviderUrl: process.env.SANCTIONS_PROVIDER_URL || null,
    sanctionsProviderApiKey: process.env.SANCTIONS_PROVIDER_API_KEY || null,
    restrictedCountries: String(process.env.RESTRICTED_COUNTRIES || "")
      .split(",")
      .map((c) => c.trim().toUpperCase())
      .filter(Boolean),
    countryOverrideIpRanges: String(process.env.COUNTRY_OVERRIDE_IP_RANGES || "")
      .split(",")
      .map((r) => r.trim())
      .filter(Boolean),
    kycBackupProviderUrl: process.env.KYC_BACKUP_PROVIDER_URL || null,
    kycBackupProviderApiKey: process.env.KYC_BACKUP_PROVIDER_API_KEY || null,
    kycFailoverThreshold: parseInt(process.env.KYC_FAILOVER_THRESHOLD || "3", 10),
    kycProviderTimeoutMs: parseInt(process.env.KYC_PROVIDER_TIMEOUT_MS || "10000", 10),
    kycFailoverCooldownMs: parseInt(process.env.KYC_FAILOVER_COOLDOWN_MS || "60000", 10),
    kycFailoverAlertAfterMs: parseInt(process.env.KYC_FAILOVER_ALERT_AFTER_MS || "900000", 10),
    addressVerificationApiUrl: process.env.ADDRESS_VERIFICATION_API_URL || null,
    addressVerificationApiKey: process.env.ADDRESS_VERIFICATION_API_KEY || null,
    addressVerificationTimeoutMs: parseInt(process.env.ADDRESS_VERIFICATION_TIMEOUT_MS || "10000", 10),
    taxIdHashSecret: process.env.TAX_ID_HASH_SECRET || "default_tax_id_hash_secret",
    webhookLatencySlaMs: parseInt(process.env.WEBHOOK_LATENCY_SLA_MS || "5000", 10),
    webhookLatencyWindowMinutes: parseInt(process.env.WEBHOOK_LATENCY_WINDOW_MINUTES || "60", 10),
    tenantBranding: parseTenantBranding(process.env.TENANT_BRANDING),
    complianceAlertEmail:
      process.env.COMPLIANCE_ALERT_EMAIL ||
      process.env.OPS_FALLBACK_ALERT_EMAIL ||
      process.env.ALERT_DEFAULT_RECIPIENT ||
      "compliance@remitmortgage.com",
    complianceSlackWebhookUrl:
      process.env.COMPLIANCE_SLACK_WEBHOOK_URL ||
      process.env.OPS_SLACK_WEBHOOK_URL ||
      process.env.SLACK_WEBHOOK_URL ||
      null,
    analyticsEnabled: process.env.ANALYTICS_ENABLED !== "false",
    webhookAutoDisableFailureThreshold: parseInt(
      process.env.WEBHOOK_AUTO_DISABLE_FAILURE_THRESHOLD || "20",
      10
    ),
    webhookAutoDisableStaleAfterMs: parseInt(
      process.env.WEBHOOK_AUTO_DISABLE_STALE_AFTER_MS || "259200000",
      10
    ),
    webhookAutoDisableNotifyEmail: process.env.WEBHOOK_AUTO_DISABLE_NOTIFY_EMAIL || null,
    webhookMaxPayloadSize: parseInt(process.env.WEBHOOK_MAX_PAYLOAD_SIZE || "65536", 10),
    adminAlertEmail:
      process.env.ADMIN_ALERT_EMAIL ||
      process.env.OPS_FALLBACK_ALERT_EMAIL ||
      process.env.ALERT_DEFAULT_RECIPIENT ||
      "",
  };
}
