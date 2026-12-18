// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Multi-scenario loan offers (issue #1176): every scenario matches what the
 * single-scenario endpoint returns for the same inputs, and a request over the
 * scenario cap is rejected.
 */

import express from "express";
import request from "supertest";

const WALLET = "GOFFERAPPLICANT";
let creditScore: number | null = 720;
let rateSheet: { id: string; rates: unknown } | null;
const resolveSheet = jest.fn();

jest.mock("../utils/logger.js", () => ({
  __esModule: true,
  default: { info: jest.fn(), warn: jest.fn(), error: jest.fn(), debug: jest.fn() },
}));

jest.mock("../services/db.js", () => ({
  LOAN_INTEREST_RATE_DEFAULT_BPS: 800,
  prisma: {
    applicant: {
      findFirst: jest.fn(async () => ({ creditScore })),
    },
    interestRateSheetVersion: {
      findFirst: jest.fn(async () => {
        resolveSheet();
        return rateSheet;
      }),
    },
  },
}));

// The loan router pulls in the whole application; only the offer routes matter here.
jest.mock("../security/requireResourceOwnership.js", () => ({ requireLoanOwnership: jest.fn() }));

import { loanRouter } from "../routes/loan.js";
import { MAX_OFFER_SCENARIOS, computeOffer } from "../services/loanOffer.js";

const app = express();
app.use(express.json());
app.use((req: any, _res, next) => {
  if (req.headers["x-wallet"]) req.user = { walletAddress: req.headers["x-wallet"] };
  next();
});
app.use("/api/loan", loanRouter);

const SHEET = {
  id: "sheet-v3",
  rates: {
    baseRateBps: 900,
    creditScoreTiers: [
      { minCreditScore: 700, rateBps: 650 },
      { minCreditScore: 600, rateBps: 750 },
    ],
  },
};

const scenarios = [
  { propertyPrice: 300_000, downPayment: 60_000, termMonths: 360 },
  { propertyPrice: 300_000, downPayment: 90_000, termMonths: 360 },
  { propertyPrice: 300_000, downPayment: 60_000, termMonths: 180 },
  { propertyPrice: 450_000, downPayment: 0, termMonths: 240 },
];

const single = (body: unknown) => request(app).post("/api/loan/offers/scenario").set("x-wallet", WALLET).send(body as object);
const multi = (body: unknown) => request(app).post("/api/loan/offers/scenarios").set("x-wallet", WALLET).send(body as object);

beforeEach(() => {
  creditScore = 720;
  rateSheet = SHEET;
  resolveSheet.mockClear();
});

describe("scenario consistency", () => {
  it("returns, for every scenario, exactly what the single-scenario endpoint returns", async () => {
    const res = await multi({ scenarios }).expect(200);
    expect(res.body.offers).toHaveLength(scenarios.length);

    for (const [i, scenario] of scenarios.entries()) {
      const alone = await single(scenario).expect(200);
      expect(res.body.offers[i]).toEqual(alone.body.offer);
    }
  });

  it("matches the single endpoint with no rate sheet and no credit score too", async () => {
    rateSheet = null;
    creditScore = null;
    const res = await multi({ scenarios }).expect(200);
    for (const [i, scenario] of scenarios.entries()) {
      const alone = await single(scenario).expect(200);
      expect(res.body.offers[i]).toEqual(alone.body.offer);
      expect(alone.body.offer).toMatchObject({ interestRateBps: 800, rateSheetVersionId: null });
    }
  });

  it("returns offers in request order, priced from the applicant's rate tier", async () => {
    const res = await multi({ scenarios }).expect(200);
    expect(res.body.offers.map((o: any) => [o.downPayment, o.termMonths])).toEqual(
      scenarios.map((s) => [s.downPayment, s.termMonths])
    );
    for (const offer of res.body.offers) {
      expect(offer).toMatchObject({ interestRateBps: 650, rateSheetVersionId: "sheet-v3" });
    }
  });

  it("prices all scenarios from one rate sheet lookup", async () => {
    await multi({ scenarios }).expect(200);
    expect(resolveSheet).toHaveBeenCalledTimes(1);
  });

  it("computes a standard amortised payment", () => {
    const offer = computeOffer(
      { propertyPrice: 300_000, downPayment: 60_000, termMonths: 360 },
      { interestRateBps: 600, rateSheetVersionId: "v" }
    );
    expect(offer.principal).toBe(240_000);
    expect(offer.monthlyPayment).toBe(1438.92);
    expect(offer.ltvBps).toBe(8000);
    expect(offer.totalInterest).toBeCloseTo(offer.totalRepayable - 240_000, 2);

    const interestFree = computeOffer(
      { propertyPrice: 12_000, downPayment: 0, termMonths: 12 },
      { interestRateBps: 0, rateSheetVersionId: null }
    );
    expect(interestFree).toMatchObject({ monthlyPayment: 1000, totalInterest: 0 });
  });
});

describe("scenario cap", () => {
  const many = (n: number) => Array.from({ length: n }, () => scenarios[0]);

  it("accepts exactly the cap", async () => {
    const res = await multi({ scenarios: many(MAX_OFFER_SCENARIOS) }).expect(200);
    expect(res.body.offers).toHaveLength(MAX_OFFER_SCENARIOS);
  });

  it("rejects a request with more scenarios than the cap, computing nothing", async () => {
    const res = await multi({ scenarios: many(MAX_OFFER_SCENARIOS + 1) }).expect(400);
    expect(res.body).toMatchObject({ error: "too_many_scenarios", maxScenarios: MAX_OFFER_SCENARIOS });
    expect(resolveSheet).not.toHaveBeenCalled();
  });
});

describe("validation", () => {
  it.each([
    ["no scenarios key", {}],
    ["an empty list", { scenarios: [] }],
    ["a non-array", { scenarios: "nope" }],
  ])("rejects %s", async (_label, body) => {
    const res = await multi(body).expect(400);
    expect(res.body.error).toBe("missing_field");
  });

  it.each([
    ["a zero price", { propertyPrice: 0, downPayment: 0, termMonths: 12 }],
    ["a negative down payment", { propertyPrice: 100, downPayment: -1, termMonths: 12 }],
    ["a down payment covering the whole price", { propertyPrice: 100, downPayment: 100, termMonths: 12 }],
    ["a fractional term", { propertyPrice: 100, downPayment: 10, termMonths: 12.5 }],
    ["a term over the maximum", { propertyPrice: 100, downPayment: 10, termMonths: 481 }],
    ["a string price", { propertyPrice: "100", downPayment: 10, termMonths: 12 }],
  ])("rejects %s, naming the offending scenario", async (_label, bad) => {
    const res = await multi({ scenarios: [scenarios[0], bad] }).expect(400);
    expect(res.body.error).toBe("invalid_scenario");
    expect(res.body.message).toContain("scenarios[1]");
    await single(bad).expect(400);
  });

  it("requires an authenticated applicant", async () => {
    await request(app).post("/api/loan/offers/scenarios").send({ scenarios }).expect(401);
    await request(app).post("/api/loan/offers/scenario").send(scenarios[0]).expect(401);
  });
});
