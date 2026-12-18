// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Idempotency keys on create endpoints (issue #1181).
 */

import express from "express";
import request from "supertest";

/** Minimal in-memory Redis with SET NX/EX semantics and a controllable clock. */
const fake = {
  now: 1_000_000,
  store: new Map<string, { value: string; expiresAt: number }>(),
};

const fakeRedis = {
  async set(key: string, value: string, _ex: "EX", ttl: number, nx?: "NX") {
    const live = fake.store.get(key);
    if (live && live.expiresAt > fake.now && nx === "NX") return null;
    fake.store.set(key, { value, expiresAt: fake.now + ttl * 1000 });
    return "OK";
  },
  async get(key: string) {
    const live = fake.store.get(key);
    return live && live.expiresAt > fake.now ? live.value : null;
  },
  async del(key: string) {
    fake.store.delete(key);
    return 1;
  },
};

jest.mock("../services/redis.js", () => ({ getRedisClient: () => fakeRedis }));
jest.mock("../middleware/auth.js", () => ({
  requireAdmin: (req: any, res: any, next: () => void) => {
    if (req.headers.authorization !== "staff") return res.sendStatus(403);
    req.user = { walletAddress: "admin-wallet", network: "stellar" };
    next();
  },
}));
jest.mock("../services/audit.js", () => ({ logAudit: jest.fn(async () => undefined) }));

import {
  idempotencyMiddleware,
  getIdempotencyTtlSeconds,
  resetIdempotencyTtlSeconds,
  setIdempotencyTtlSeconds,
  DEFAULT_IDEMPOTENCY_TTL_SECONDS,
} from "../middleware/idempotency.js";
import { adminIdempotencyRouter } from "../routes/adminIdempotency.js";

let writes: string[];
let failNext: boolean;

function buildApp() {
  const app = express();
  app.use(express.json());
  app.use((req: any, _res, next) => {
    req.user = { walletAddress: req.headers["x-wallet"] ?? "wallet-a" };
    next();
  });
  app.post("/things", idempotencyMiddleware, (req, res) => {
    if (failNext) {
      failNext = false;
      return res.status(500).json({ error: "boom" });
    }
    writes.push(req.body.name);
    res.status(201).json({ id: `thing-${writes.length}`, name: req.body.name });
  });
  app.post("/slow", idempotencyMiddleware, (req, res) => {
    writes.push("slow");
    setTimeout(() => res.status(201).json({ ok: true }), 50);
  });
  app.use("/api/admin", adminIdempotencyRouter);
  return app;
}

beforeEach(() => {
  fake.now = 1_000_000;
  fake.store.clear();
  writes = [];
  failNext = false;
  resetIdempotencyTtlSeconds();
  jest.spyOn(Date, "now").mockImplementation(() => fake.now);
});

afterEach(() => jest.restoreAllMocks());

describe("idempotency keys", () => {
  it("runs a request with a new key normally", async () => {
    const res = await request(buildApp()).post("/things").set("Idempotency-Key", "k1").send({ name: "a" });
    expect(res.status).toBe(201);
    expect(res.body).toEqual({ id: "thing-1", name: "a" });
    expect(res.headers["idempotent-replayed"]).toBeUndefined();
    expect(writes).toEqual(["a"]);
  });

  it("returns the original response for a repeated key without writing again", async () => {
    const app = buildApp();
    const first = await request(app).post("/things").set("Idempotency-Key", "k1").send({ name: "a" });
    const retry = await request(app).post("/things").set("Idempotency-Key", "k1").send({ name: "a" });
    expect(retry.status).toBe(201);
    expect(retry.body).toEqual(first.body);
    expect(retry.headers["idempotent-replayed"]).toBe("true");
    expect(writes).toEqual(["a"]);
  });

  it("does not share a key between callers", async () => {
    const app = buildApp();
    await request(app).post("/things").set("Idempotency-Key", "k1").set("x-wallet", "wallet-a").send({ name: "a" });
    await request(app).post("/things").set("Idempotency-Key", "k1").set("x-wallet", "wallet-b").send({ name: "b" });
    expect(writes).toEqual(["a", "b"]);
  });

  it("rejects a retry that arrives while the first request is still running", async () => {
    const app = buildApp();
    const [first, second] = await Promise.all([
      request(app).post("/slow").set("Idempotency-Key", "k1").send({}),
      new Promise<request.Response>((resolve) =>
        setTimeout(() => resolve(request(app).post("/slow").set("Idempotency-Key", "k1").send({})), 10)
      ),
    ]);
    expect(first.status).toBe(201);
    expect(second.status).toBe(409);
    expect(second.body.error).toBe("idempotency_key_in_progress");
    expect(writes).toEqual(["slow"]);
  });

  it("releases the key after a failed request so the retry runs", async () => {
    const app = buildApp();
    failNext = true;
    const failed = await request(app).post("/things").set("Idempotency-Key", "k1").send({ name: "a" });
    expect(failed.status).toBe(500);
    const retry = await request(app).post("/things").set("Idempotency-Key", "k1").send({ name: "a" });
    expect(retry.status).toBe(201);
    expect(writes).toEqual(["a"]);
  });

  it("runs requests without a key every time", async () => {
    const app = buildApp();
    await request(app).post("/things").send({ name: "a" });
    await request(app).post("/things").send({ name: "a" });
    expect(writes).toEqual(["a", "a"]);
  });

  it("rejects an oversized key", async () => {
    const res = await request(buildApp()).post("/things").set("Idempotency-Key", "x".repeat(256)).send({ name: "a" });
    expect(res.status).toBe(400);
    expect(res.body.error).toBe("invalid_idempotency_key");
    expect(writes).toEqual([]);
  });

  it("treats a key as fresh once its expiry window has passed", async () => {
    const app = buildApp();
    await request(app).post("/things").set("Idempotency-Key", "k1").send({ name: "a" });

    fake.now += (DEFAULT_IDEMPOTENCY_TTL_SECONDS - 1) * 1000;
    const within = await request(app).post("/things").set("Idempotency-Key", "k1").send({ name: "a" });
    expect(within.headers["idempotent-replayed"]).toBe("true");

    fake.now += 2 * 1000;
    const after = await request(app).post("/things").set("Idempotency-Key", "k1").send({ name: "a" });
    expect(after.status).toBe(201);
    expect(after.headers["idempotent-replayed"]).toBeUndefined();
    expect(writes).toEqual(["a", "a"]);
  });
});

describe("admin idempotency expiry", () => {
  it("applies an admin-configured window to new keys", async () => {
    const app = buildApp();
    const put = await request(app).put("/api/admin/idempotency-ttl").set("Authorization", "staff").send({ ttlSeconds: 120 });
    expect(put.status).toBe(200);
    expect(getIdempotencyTtlSeconds()).toBe(120);

    await request(app).post("/things").set("Idempotency-Key", "k1").send({ name: "a" });
    fake.now += 121 * 1000;
    await request(app).post("/things").set("Idempotency-Key", "k1").send({ name: "a" });
    expect(writes).toEqual(["a", "a"]);
  });

  it("rejects out-of-range values and non-admins", async () => {
    const app = buildApp();
    const bad = await request(app).put("/api/admin/idempotency-ttl").set("Authorization", "staff").send({ ttlSeconds: 5 });
    expect(bad.status).toBe(400);
    const denied = await request(app).put("/api/admin/idempotency-ttl").send({ ttlSeconds: 120 });
    expect(denied.status).toBe(403);
    expect(() => setIdempotencyTtlSeconds(1.5)).toThrow(RangeError);
  });
});
