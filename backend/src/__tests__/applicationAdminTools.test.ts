import express from "express";
import request from "supertest";
import { randomBytes } from "node:crypto";
import { Keypair } from "@stellar/stellar-sdk";
import { prisma } from "../services/db.js";
import { encrypt } from "../utils/crypto.js";
import { adminRouter } from "../routes/admin.js";
import { webhooksRouter } from "../routes/webhooks.js";
import { loanRouter } from "../routes/loan.js";
import { createApplication } from "../services/loanStore.js";
import { saveApplicationProgress } from "../services/applicationProgress.js";
import { channelFrom, acquisitionReport } from "../services/acquisition.js";

jest.mock("../services/db.js", () => ({
  prisma: {
    adminAssignment: { findUnique: jest.fn(), upsert: jest.fn() },
    adminRole: { createMany: jest.fn(), findUnique: jest.fn(), findMany: jest.fn() },
    webhookSubscription: { findFirst: jest.fn(), updateMany: jest.fn() },
    applicant: { upsert: jest.fn() },
    loanApplication: { create: jest.fn(), findFirst: jest.fn(), groupBy: jest.fn() },
    applicationProgress: { findUnique: jest.fn(), delete: jest.fn(), upsert: jest.fn(), groupBy: jest.fn() },
    loanReference: { create: jest.fn(), updateMany: jest.fn() },
    $transaction: (ops: Promise<unknown>[]) => Promise.all(ops),
  },
}));
jest.mock("../services/rateSheet.js", () => ({ priceNewOffer: jest.fn() }));
jest.mock("../services/loanHistory.js", () => ({ recordLoanCreation: jest.fn() }));
jest.mock("../services/loanReviewStages.js", () => ({ recordStageEnter: jest.fn() }));
jest.mock("../services/assignmentQueue.js", () => ({ autoAssignApplicationReviewer: jest.fn() }));
jest.mock("../services/jwtKeyRing.js", () => ({
  verifySessionToken: (walletAddress: string) => ({ walletAddress, network: "testnet" }),
}));
jest.mock("../middleware/tenantRateLimit.js", () => ({
  tenantRateLimitMiddleware: (_req: unknown, _res: unknown, next: () => void) => next(),
}));
jest.mock("../config.js", () => ({ loadConfig: () => ({ adminApiKey: "test-only" }) }));
jest.mock("../middleware/auth.js", () => ({
  ...jest.requireActual("../middleware/auth.js"),
  authMiddleware: (_req: unknown, _res: unknown, next: () => void) => next(),
}));

const owner = Keypair.random().publicKey();
const admin = Keypair.random().publicKey();
process.env.ADMIN_WALLET_ADDRESS = admin;
process.env.ENCRYPTION_KEY = randomBytes(32).toString("hex");
const app = express();
app.use(express.json());
app.use((req, _res, next) => {
  Object.assign(req, { user: { walletAddress: req.headers.authorization?.slice(7) ?? owner } });
  next();
});
app.use("/api/admin", adminRouter);
app.use("/api/loan", loanRouter);
app.use("/api/webhooks", webhooksRouter);
const auth = { Authorization: "Bearer " + admin };
const delegated = { Authorization: "Bearer " + owner };

it("preserves the first channel on subsequent saves and groups submissions and approvals by source", async () => {
  const channel = channelFrom({}, { ref: "Partner" });
  expect(channel).toBe("partner");
  expect(channelFrom({}, { utm_source: "Ads" })).toBe("ads");
  expect(channelFrom({}, { channel: ["bad"] })).toBeNull();
  prisma.applicationProgress.upsert.mockImplementation(({ create }: any) => ({ ...create, updatedAt: new Date() }));
  await saveApplicationProgress(owner, { step: 1, totalSteps: 2, data: {} }, channel!);
  const { create, update } = prisma.applicationProgress.upsert.mock.calls[0][0];
  expect(create.acquisitionChannel).toBe("partner");
  expect(update).not.toHaveProperty("acquisitionChannel");
  prisma.applicationProgress.groupBy.mockResolvedValue([{ acquisitionChannel: channel, _count: 2 }]);
  prisma.loanApplication.groupBy.mockResolvedValue([
    { acquisitionChannel: channel, status: "Repaying", _count: 1 },
    { acquisitionChannel: channel, status: "Rejected", _count: 1 },
    { acquisitionChannel: "ads", status: "Pending", _count: 1 },
  ]);
  expect(await acquisitionReport()).toEqual([
    { channel, started: 4, completed: 2, approved: 1, completionRate: 0.5, approvalRate: 0.25 },
    { channel: "ads", started: 1, completed: 1, approved: 0, completionRate: 1, approvalRate: 0 },
  ]);
});

it("moves the original channel to the submitted loan even if a later campaign is supplied", async () => {
  prisma.applicant.upsert.mockResolvedValue({ id: "a" });
  prisma.applicationProgress.findUnique.mockResolvedValue({ acquisitionChannel: "first" });
  prisma.loanApplication.create.mockImplementation(({ data }: any) => ({
    ...data, applicant: { stellarAddress: owner }, createdAt: new Date(),
  }));
  const transaction = jest.spyOn(prisma, "$transaction").mockImplementationOnce((fn: any) => fn(prisma));
  try {
    await createApplication(owner, "100", undefined, { channel: "later", useProgress: true });
    expect(prisma.loanApplication.create.mock.calls[0][0].data.acquisitionChannel).toBe("first");
    expect(prisma.applicationProgress.delete).toHaveBeenCalledWith({ where: { stellarAddress: owner } });
  } finally {
    transaction.mockRestore();
  }
});

it("lets the fixed admin create and assign a role and denies ungranted actions", async () => {
  const role = { name: "reporter", permissions: ["GET /api/admin/reports/acquisition"] };
  prisma.adminRole.createMany.mockResolvedValue({ count: 1 });
  prisma.adminRole.findUnique.mockResolvedValue(role);
  await request(app).post("/api/admin/roles").set(auth).send({ name: "bad", permissions: ["*"] }).expect(400);
  await request(app).post("/api/admin/roles").set(auth).send(role).expect(201);
  await request(app).put("/api/admin/roles/" + owner).set(auth).send({ roleName: role.name }).expect(204);
  expect(prisma.adminAssignment.upsert.mock.calls[0][0].create).toEqual({ wallet: owner, roleName: role.name });
  prisma.adminAssignment.findUnique.mockResolvedValue({ role });
  prisma.applicationProgress.groupBy.mockResolvedValue([]);
  prisma.loanApplication.groupBy.mockResolvedValue([]);
  await request(app).get("/api/admin/reports/acquisition").set(delegated).expect(200);
  await request(app).get("/api/admin/loans/l/references").set(delegated).expect(403);
  await request(app).post("/api/admin/roles").set(delegated).send(role).expect(403);
  await request(app).get("/api/admin/roles").set(auth).expect(200);
  await request(app).get("/api/admin/roles").set("Authorization", "Bearer test-only").expect(200);
});

it("stores encrypted references and returns only the recorded outcome on the loan", async () => {
  const loan = { id: "l", status: "Pending", applicant: { stellarAddress: owner }, createdAt: new Date(), principal: 1 };
  prisma.loanApplication.findFirst.mockResolvedValue(loan);
  prisma.loanReference.create.mockResolvedValue({ id: "r", outcome: "pending" });
  await request(app).post("/api/loan/l/references").send({ name: "Example", contact: "fake@example.test" }).expect(201);
  expect(JSON.stringify(prisma.loanReference.create.mock.calls)).not.toContain("fake@example.test");
  prisma.loanReference.updateMany.mockResolvedValue({ count: 1 });
  await request(app).patch("/api/admin/loans/l/references/r").set(auth).send({ outcome: "verified" }).expect(200);
  const mutation = prisma.loanReference.updateMany.mock.calls[0][0];
  expect(mutation.where).toMatchObject({ id: "r", loanId: "l" });
  prisma.loanApplication.findFirst.mockResolvedValue({ ...loan, references: [{ ...mutation.data, contact: "fake@example.test" }] });
  const result = await request(app).get("/api/loan/l").set(auth).expect(200);
  expect(result.body.referenceOutcomes).toEqual(["verified"]);
  expect(result.text).not.toContain("fake@example.test");
});

it("sends a signed synthetic event only to the owned URL and throttles repeats", async () => {
  const url = "https://example.test/registered";
  const post = jest.spyOn(global, "fetch").mockResolvedValue(new Response("ok"));
  try {
    const sub = prisma.webhookSubscription;
    sub.findFirst.mockResolvedValueOnce(null).mockResolvedValue({ url, secret: encrypt("test") });
    sub.updateMany.mockResolvedValueOnce({ count: 1 }).mockResolvedValueOnce({ count: 0 });
    const send = () => request(app).post("/api/webhooks/subscriptions/s/test").send({ url: "https://other.test" });
    await send().expect(404);
    expect(sub.findFirst.mock.calls[0][0].where).toEqual({ id: "s", ownerAddress: owner, status: "active" });
    await send().expect(204);
    await send().expect(429);
    expect(post).toHaveBeenCalledTimes(1);
    expect(post.mock.calls[0][0]).toBe(url);
    const options = post.mock.calls[0][1]!;
    expect(options.redirect).toBe("error");
    expect(options.headers).toHaveProperty("X-Webhook-Signature");
    expect(JSON.parse(String(options.body))).toMatchObject({ synthetic: true, test: true, topic: "webhook.test" });
  } finally {
    post.mockRestore();
  }
});
