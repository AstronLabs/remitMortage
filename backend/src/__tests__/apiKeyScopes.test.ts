// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Fine-grained API key scopes (issue #1094).
 *
 * Runs the real `requireScopedApiKey` middleware and the admin scope-change
 * route against a mocked key table, so a scope change is read exactly the
 * way production reads it: fresh from the database on every request, no
 * reissue required.
 */

jest.mock("../services/db.js", () => ({
  prisma: {
    apiKey: {
      findUnique: jest.fn(),
      update: jest.fn(),
    },
  },
}));

jest.mock("../middleware/auth.js", () => ({
  requireAdmin: (_req: unknown, _res: unknown, next: () => void) => next(),
}));

import express from "express";
import request from "supertest";
import { prisma } from "../services/db.js";
import { requireScopedApiKey } from "../middleware/apiKeyAuth.js";
import { apiKeysRouter } from "../routes/apiKeys.js";
import { isValidApiKeyScope, firstInvalidApiKeyScope } from "../services/apiKeyScopes.js";

const findUnique = prisma.apiKey.findUnique as jest.Mock;
const update = prisma.apiKey.update as jest.Mock;

/** Key rows keyed by token; mutate `scopes` to simulate an admin scope change. */
const keys: Record<string, { id: string; key: string; scopes: string[]; revoked: boolean }> = {};

function buildApp() {
  const app = express();
  app.use(express.json());
  app.get("/data", requireScopedApiKey("export:transactions"), (_req, res) => {
    res.json({ ok: true });
  });
  app.use("/api/admin/api-keys", apiKeysRouter);
  return app;
}

function call(app: express.Express, token: string) {
  return request(app).get("/data").set("Authorization", `Bearer ${token}`);
}

beforeEach(() => {
  findUnique.mockReset();
  update.mockReset();
  findUnique.mockImplementation(async ({ where }: { where: { key: string } }) => {
    const row = keys[where.key];
    return row ? { ...row } : null;
  });
  for (const token of Object.keys(keys)) delete keys[token];
  keys["tok-scoped"] = { id: "key-1", key: "tok-scoped", scopes: ["export:transactions"], revoked: false };
  keys["tok-unscoped"] = { id: "key-2", key: "tok-unscoped", scopes: [], revoked: false };
  keys["tok-wildcard"] = { id: "key-3", key: "tok-wildcard", scopes: ["*"], revoked: false };
});

describe("API key scope enforcement", () => {
  it("allows a key that holds the required scope", async () => {
    const app = buildApp();
    const res = await call(app, "tok-scoped");
    expect(res.status).toBe(200);
  });

  it("rejects a key lacking the required scope", async () => {
    const app = buildApp();
    const res = await call(app, "tok-unscoped");
    expect(res.status).toBe(403);
    expect(res.body.error).toBe("forbidden");
  });

  it("allows a wildcard-scoped key through any scope check", async () => {
    const app = buildApp();
    const res = await call(app, "tok-wildcard");
    expect(res.status).toBe(200);
  });

  it("a scope change takes effect on the very next request, with no reissue", async () => {
    const app = buildApp();
    expect((await call(app, "tok-unscoped")).status).toBe(403);

    // The admin grants the scope — same key, same token, just a DB update.
    keys["tok-unscoped"]!.scopes = ["export:transactions"];

    expect((await call(app, "tok-unscoped")).status).toBe(200);
  });
});

describe("API key scope validation", () => {
  it("recognizes the defined scope and rejects an unknown one", () => {
    expect(isValidApiKeyScope("export:transactions")).toBe(true);
    expect(isValidApiKeyScope("export:applications")).toBe(false);
    expect(isValidApiKeyScope("*")).toBe(false);
    expect(firstInvalidApiKeyScope(["export:transactions", "bogus:scope"])).toBe("bogus:scope");
    expect(firstInvalidApiKeyScope(["export:transactions"])).toBeNull();
  });

  it("rejects creating a key with an unrecognized scope", async () => {
    const app = buildApp();
    const res = await request(app)
      .post("/api/admin/api-keys")
      .send({ name: "test key", scopes: ["export:transactions", "bogus:scope"] });

    expect(res.status).toBe(400);
    expect(res.body.error).toBe("invalid_scope");
  });

  it("rejects changing a key's scopes to include an unrecognized scope", async () => {
    const app = buildApp();
    const res = await request(app)
      .patch("/api/admin/api-keys/key-1/scopes")
      .send({ scopes: ["bogus:scope"] });

    expect(res.status).toBe(400);
    expect(res.body.error).toBe("invalid_scope");
    expect(update).not.toHaveBeenCalled();
  });

  it("updates a key's scopes when they are all recognized", async () => {
    update.mockResolvedValue({ id: "key-1", scopes: ["export:transactions"], revoked: false });

    const app = buildApp();
    const res = await request(app)
      .patch("/api/admin/api-keys/key-1/scopes")
      .send({ scopes: ["export:transactions"] });

    expect(res.status).toBe(200);
    expect(update).toHaveBeenCalledWith({
      where: { id: "key-1" },
      data: { scopes: ["export:transactions"] },
    });
  });
});
