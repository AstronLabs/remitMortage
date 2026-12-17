import { createHash, createHmac, randomBytes } from "node:crypto";
import express from "express";
import request from "supertest";
import { payloadLimits } from "../middleware/payloadLimits.js";
import { requireAnyApiKey, requireScopedApiKey } from "../middleware/apiKeyAuth.js";

jest.mock("../services/db.js", () => ({
  prisma: { apiKey: { findUnique: async () => ({ id: "test", key: "token", scopes: ["read"] }) } },
}));

const secret = randomBytes(32).toString("hex");
const body = '{ "test": true }';
const app = express();
app.use(payloadLimits());
app.post("/usage", requireAnyApiKey(), (_req, res) => res.sendStatus(204));
app.post("/export", requireScopedApiKey("read"), (_req, res) => res.sendStatus(204));

beforeEach(() => {
  process.env.API_SIGNING_SECRETS = JSON.stringify({ test: secret });
  process.env.API_SIGNATURE_TOLERANCE_MS = "10000";
});

test.each(["/usage", "/export"])("signed key on %s", async path => {
  const send = () => request(app).post(path).set("Authorization", "Bearer token").type("json");
  function signed(time = Date.now()) {
    const hash = createHash("sha256").update(body).digest("hex");
    const signature = createHmac("sha256", secret)
      .update(["POST", path, hash, time].join("\n")).digest("hex");
    return send().set("X-API-Signature", signature).set("X-API-Timestamp", String(time));
  }
  await signed().send(body).expect(204);
  await signed().send("{}").expect(403);
  await signed().query({ extra: "1" }).send(body).expect(403);
  await signed(Date.now() - 20000).send(body).expect(403);
  await signed(Date.now() + 20000).send(body).expect(403);
  await send().send(body).expect(403);
  delete process.env.API_SIGNING_SECRETS;
  await send().send(body).expect(204);
  await signed().send(body).expect(403);
});
