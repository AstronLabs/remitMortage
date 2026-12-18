// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Loan offer scenarios (issue #1176).
 *
 * An offer is the monthly payment and total cost of one loan structure — a
 * property price, a down payment and a term — priced at the rate the applicant
 * would get from the rate sheet in effect now. The multi-scenario endpoint
 * exists so a client can compare structures in one round trip; it must never
 * disagree with the single-scenario endpoint. They therefore share this one
 * path: `quoteScenario` is `quoteScenarios` with a list of one, and both price
 * every scenario with `computeOffer`.
 */

import { prisma, LOAN_INTEREST_RATE_DEFAULT_BPS } from "./db.js";
import { priceNewOffer } from "./rateSheet.js";

/** Most scenarios one request may compare. */
export const MAX_OFFER_SCENARIOS = 10;
export const MAX_TERM_MONTHS = 480;

export interface OfferScenarioInput {
  /** Purchase price of the property. */
  propertyPrice: number;
  /** Paid up front by the borrower; the rest is borrowed. */
  downPayment: number;
  termMonths: number;
}

export interface LoanOffer extends OfferScenarioInput {
  principal: number;
  interestRateBps: number;
  /** Rate sheet version that priced the offer; null when no sheet exists yet. */
  rateSheetVersionId: string | null;
  monthlyPayment: number;
  totalRepayable: number;
  totalInterest: number;
  /** Loan-to-value, in basis points of the property price. */
  ltvBps: number;
}

export interface OfferPricing {
  interestRateBps: number;
  rateSheetVersionId: string | null;
}

export class OfferScenarioError extends Error {
  constructor(
    public readonly code: "invalid_scenario" | "too_many_scenarios" | "missing_field",
    message: string,
    public readonly httpStatus = 400
  ) {
    super(message);
  }
}

function roundCents(amount: number): number {
  return Math.round((amount + Number.EPSILON) * 100) / 100;
}

function describe(index: number | null): string {
  return index === null ? "scenario" : `scenarios[${index}]`;
}

/** Validates one scenario; `index` is only used to say which one was bad. */
export function parseScenario(raw: unknown, index: number | null = null): OfferScenarioInput {
  const where = describe(index);
  if (typeof raw !== "object" || raw === null || Array.isArray(raw)) {
    throw new OfferScenarioError("invalid_scenario", `${where} must be an object`);
  }
  const { propertyPrice, downPayment, termMonths } = raw as Record<string, unknown>;

  if (typeof propertyPrice !== "number" || !Number.isFinite(propertyPrice) || propertyPrice <= 0) {
    throw new OfferScenarioError("invalid_scenario", `${where}.propertyPrice must be a positive number`);
  }
  if (typeof downPayment !== "number" || !Number.isFinite(downPayment) || downPayment < 0) {
    throw new OfferScenarioError("invalid_scenario", `${where}.downPayment must be a number of zero or more`);
  }
  if (downPayment >= propertyPrice) {
    throw new OfferScenarioError("invalid_scenario", `${where}.downPayment must be less than propertyPrice`);
  }
  if (
    typeof termMonths !== "number" ||
    !Number.isInteger(termMonths) ||
    termMonths < 1 ||
    termMonths > MAX_TERM_MONTHS
  ) {
    throw new OfferScenarioError(
      "invalid_scenario",
      `${where}.termMonths must be a whole number from 1 to ${MAX_TERM_MONTHS}`
    );
  }
  return { propertyPrice, downPayment, termMonths };
}

/** Validates a request's scenario list, including the per-request cap. */
export function parseScenarioList(raw: unknown): OfferScenarioInput[] {
  if (!Array.isArray(raw) || raw.length === 0) {
    throw new OfferScenarioError("missing_field", "scenarios must be a non-empty array");
  }
  if (raw.length > MAX_OFFER_SCENARIOS) {
    throw new OfferScenarioError(
      "too_many_scenarios",
      `At most ${MAX_OFFER_SCENARIOS} scenarios may be compared per request (received ${raw.length})`
    );
  }
  return raw.map((scenario, index) => parseScenario(scenario, index));
}

/** Prices one scenario. Pure: the same scenario and pricing always give the same offer. */
export function computeOffer(scenario: OfferScenarioInput, pricing: OfferPricing): LoanOffer {
  const principal = roundCents(scenario.propertyPrice - scenario.downPayment);
  const monthlyRate = pricing.interestRateBps / 10_000 / 12;
  const monthlyPayment = roundCents(
    monthlyRate === 0
      ? principal / scenario.termMonths
      : (principal * monthlyRate) / (1 - Math.pow(1 + monthlyRate, -scenario.termMonths))
  );
  const totalRepayable = roundCents(monthlyPayment * scenario.termMonths);
  return {
    propertyPrice: scenario.propertyPrice,
    downPayment: scenario.downPayment,
    termMonths: scenario.termMonths,
    principal,
    interestRateBps: pricing.interestRateBps,
    rateSheetVersionId: pricing.rateSheetVersionId,
    monthlyPayment,
    totalRepayable,
    totalInterest: roundCents(totalRepayable - principal),
    ltvBps: Math.round((principal / scenario.propertyPrice) * 10_000),
  };
}

/** The rate this applicant is offered right now: their credit tier on the live rate sheet. */
async function resolveOfferPricing(walletAddress: string): Promise<OfferPricing> {
  const applicant = await prisma.applicant.findFirst({
    where: { stellarAddress: walletAddress, deletedAt: null },
    select: { creditScore: true },
  });
  const pricing = await priceNewOffer(applicant?.creditScore, new Date());
  return pricing ?? { interestRateBps: LOAN_INTEREST_RATE_DEFAULT_BPS, rateSheetVersionId: null };
}

/**
 * Offers for every scenario, in request order. The applicant's rate is
 * resolved once, so all scenarios in a response are priced from the same rate
 * sheet version and cannot disagree because it changed mid-request.
 */
export async function quoteScenarios(
  walletAddress: string,
  scenarios: OfferScenarioInput[]
): Promise<LoanOffer[]> {
  const pricing = await resolveOfferPricing(walletAddress);
  return scenarios.map((scenario) => computeOffer(scenario, pricing));
}

/** The single-scenario offer: exactly what `quoteScenarios` returns for a list of one. */
export async function quoteScenario(
  walletAddress: string,
  scenario: OfferScenarioInput
): Promise<LoanOffer> {
  const [offer] = await quoteScenarios(walletAddress, [scenario]);
  return offer;
}
