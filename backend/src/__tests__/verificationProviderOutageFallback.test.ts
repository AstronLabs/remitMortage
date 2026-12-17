// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

const upsertApplicantMock = jest.fn();
const getApplicantMock = jest.fn();
jest.mock("../services/db.js", () => ({
  upsertApplicant: (...args: unknown[]) => upsertApplicantMock(...args),
  getApplicant: (...args: unknown[]) => getApplicantMock(...args),
}));

const requestPayrollVerificationMock = jest.fn();
jest.mock("../services/payrollVerificationProvider.js", () => ({
  requestPayrollVerification: (...args: unknown[]) => requestPayrollVerificationMock(...args),
}));

const createEmploymentVerificationMock = jest.fn();
const getLatestEmploymentVerificationMock = jest.fn();
jest.mock("../services/employmentVerificationStore.js", () => ({
  createEmploymentVerification: (...args: unknown[]) => createEmploymentVerificationMock(...args),
  getLatestEmploymentVerification: (...args: unknown[]) => getLatestEmploymentVerificationMock(...args),
}));

jest.mock("../utils/logger.js", () => ({
  __esModule: true,
  default: { info: jest.fn(), warn: jest.fn(), error: jest.fn(), debug: jest.fn() },
}));

import {
  getManualVerificationReviewItem,
  listManualVerificationQueue,
  resetVerificationFallbackState,
  resolveManualVerificationReview,
  setVerificationProviderHealthMonitor,
  VerificationProviderHealthMonitor,
  verifyIdentityWithManualFallback,
  type VerificationHealthTransition,
} from "../services/verificationProviderHealth.js";
import { verifyEmployment } from "../services/employmentVerification.js";

const APPLICANT_ADDRESS = "GAPPLICANT1111111111111111111111111111111111111111111";
const APPLICANT = { id: "applicant-1", stellarAddress: APPLICANT_ADDRESS };

describe("Automated verification provider outage manual fallback (#1196)", () => {
  beforeEach(() => {
    jest.clearAllMocks();
    resetVerificationFallbackState();
    upsertApplicantMock.mockResolvedValue(APPLICANT);
    createEmploymentVerificationMock.mockResolvedValue({});
  });

  afterEach(() => {
    resetVerificationFallbackState();
  });

  it("routes employment verification to the manual review queue during a detected outage and resumes automated verification on recovery", async () => {
    let payrollHealthy = false;
    const transitions: VerificationHealthTransition[] = [];

    const monitor = new VerificationProviderHealthMonitor({
      probers: {
        employment: async () =>
          payrollHealthy
            ? { healthy: true }
            : { healthy: false, error: "HTTP 503 Service Unavailable" },
      },
      onTransition: (event) => {
        transitions.push(event);
      },
    });
    setVerificationProviderHealthMonitor(monitor);

    // 1. Health check detects employment provider outage.
    const downCheck = await monitor.checkProviderOnce("employment");
    expect(downCheck.status).toBe("unhealthy");
    expect(monitor.isProviderOutage("employment")).toBe(true);

    // 2. Verification request during outage routes automatically to manual review instead of failing.
    const outageOutcome = await verifyEmployment(APPLICANT_ADDRESS, "Acme Corp");
    expect(outageOutcome.status).toBe("PENDING_MANUAL_REVIEW");
    expect(outageOutcome.method).toBe("MANUAL_DOCUMENT");
    expect(outageOutcome.manualReviewQueued).toBe(true);
    expect(outageOutcome.manualReviewQueueId).toBeTruthy();
    expect(requestPayrollVerificationMock).not.toHaveBeenCalled();

    const queuedItems = listManualVerificationQueue({
      provider: "employment",
      status: "PENDING_MANUAL_REVIEW",
    });
    expect(queuedItems).toHaveLength(1);
    expect(queuedItems[0].applicantAddress).toBe(APPLICANT_ADDRESS);
    expect(queuedItems[0].metadata).toEqual({ employerName: "Acme Corp" });

    // Reviewer can approve the queued manual verification item.
    const fetched = getManualVerificationReviewItem(queuedItems[0].id);
    expect(fetched?.id).toBe(queuedItems[0].id);
    const decided = resolveManualVerificationReview({
      id: queuedItems[0].id,
      decision: "APPROVED",
      reviewedBy: "reviewer-1",
      notes: "Pay stub confirmed manually",
    });
    expect(decided.status).toBe("APPROVED");

    // 3. Provider health check recovers -> automated verification resumes automatically.
    payrollHealthy = true;
    const recoveredCheck = await monitor.checkProviderOnce("employment");
    expect(recoveredCheck.status).toBe("healthy");
    expect(monitor.isProviderOutage("employment")).toBe(false);

    requestPayrollVerificationMock.mockResolvedValue({
      covered: true,
      verified: true,
      employerName: "Acme Corp",
      verifiedMonthlyIncome: 7_200,
      providerReference: "ref-123",
      providerName: "payroll_provider",
      error: null,
    });

    const recoveredOutcome = await verifyEmployment(APPLICANT_ADDRESS, "Acme Corp");
    expect(requestPayrollVerificationMock).toHaveBeenCalledTimes(1);
    expect(recoveredOutcome.status).toBe("VERIFIED");
    expect(recoveredOutcome.method).toBe("AUTOMATED_PAYROLL");
    expect(recoveredOutcome.verifiedMonthlyIncome).toBe(7_200);

    await new Promise((r) => setTimeout(r, 10));
    expect(transitions.map((t) => t.type)).toEqual(["outage_detected", "recovered"]);
  });

  it("routes identity verification to manual review during an identity provider outage and returns to automated extraction once healthy", async () => {
    let identityHealthy = false;
    const monitor = new VerificationProviderHealthMonitor({
      probers: {
        identity: async () => {
          if (!identityHealthy) {
            throw new Error("Connection refused");
          }
          return { healthy: true };
        },
      },
    });

    await monitor.checkProviderOnce("identity");
    expect(monitor.isProviderOutage("identity")).toBe(true);

    const automatedExtract = jest.fn(async () => ({
      success: true,
      fields: { name: "Ada Lovelace", idNumber: "ID998877", address: "12 St James Sq" },
      error: null,
    }));

    const fallbackOutcome = await verifyIdentityWithManualFallback({
      applicantAddress: APPLICANT_ADDRESS,
      documentId: "doc-42",
      runAutomatedExtract: automatedExtract,
      monitor,
    });

    expect(fallbackOutcome.mode).toBe("MANUAL_FALLBACK");
    expect(fallbackOutcome.status).toBe("PENDING_MANUAL_REVIEW");
    expect(fallbackOutcome.manualReviewQueueId).toBeTruthy();
    expect(automatedExtract).not.toHaveBeenCalled();

    // Once health check passes, automated identity verification resumes automatically.
    identityHealthy = true;
    await monitor.checkProviderOnce("identity");
    expect(monitor.isProviderOutage("identity")).toBe(false);

    const autoOutcome = await verifyIdentityWithManualFallback({
      applicantAddress: APPLICANT_ADDRESS,
      documentId: "doc-43",
      runAutomatedExtract: automatedExtract,
      monitor,
    });

    expect(automatedExtract).toHaveBeenCalledTimes(1);
    expect(autoOutcome.mode).toBe("AUTOMATED");
    expect(autoOutcome.status).toBe("VERIFIED");
    expect(autoOutcome.extractedFields?.name).toBe("Ada Lovelace");
  });
});
