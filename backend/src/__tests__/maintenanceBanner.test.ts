// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/** Scheduled maintenance banner (issue #1178). */

import express from "express";
import request from "supertest";

interface Row {
  id: string;
  message: string;
  startsAt: Date;
  endsAt: Date;
  status: string;
  createdBy: string;
}
const rows = new Map<string, Row>();
let seq = 0;

jest.mock("../services/db.js", () => ({
  prisma: {
    scheduledMaintenanceBanner: {
      create: jest.fn(async ({ data }: any) => {
        const row = { id: `b${++seq}`, status: "SCHEDULED", ...data };
        rows.set(row.id, row);
        return row;
      }),
      findUnique: jest.fn(async ({ where }: any) => rows.get(where.id) ?? null),
      update: jest.fn(async ({ where, data }: any) => {
        const row = { ...rows.get(where.id)!, ...data };
        rows.set(where.id, row);
        return row;
      }),
      findMany: jest.fn(async ({ where }: any) =>
        [...rows.values()].filter((r) => r.endsAt > where.endsAt.gt).sort((a, b) => +a.startsAt - +b.startsAt)
      ),
      findFirst: jest.fn(async ({ where }: any) =>
        [...rows.values()]
          .filter((r) => r.status === where.status && r.startsAt <= where.startsAt.lte && r.endsAt > where.endsAt.gt)
          .sort((a, b) => +b.startsAt - +a.startsAt)[0] ?? null
      ),
    },
  },
}));
jest.mock("../middleware/auth.js", () => ({
  requireAdmin: (req: any, res: any, next: () => void) => {
    if (req.headers.authorization !== "staff") return res.sendStatus(403);
    req.user = { walletAddress: "admin-wallet" };
    next();
  },
}));
jest.mock("../services/audit.js", () => ({ logAudit: jest.fn(async () => undefined) }));

import { maintenanceBannerAdminRouter, maintenanceBannerPublicRouter } from "../routes/maintenanceBanner.js";
import { cancelBanner, editBanner, getActiveBanner, scheduleBanner } from "../services/maintenanceBanner.js";

const app = express();
app.use(express.json());
app.use("/api/admin", maintenanceBannerAdminRouter);
app.use("/api/maintenance-banner", maintenanceBannerPublicRouter);

const T0 = new Date("2026-12-20T00:00:00.000Z");
const at = (hours: number) => new Date(T0.getTime() + hours * 3600_000);
const window2to4 = { message: "Planned maintenance", startsAt: at(2).toISOString(), endsAt: at(4).toISOString() };

beforeEach(() => {
  rows.clear();
  seq = 0;
});

describe("banner visibility follows the schedule", () => {
  it("appears at its start time and not before", async () => {
    await scheduleBanner(window2to4, "admin", T0);
    expect(await getActiveBanner(at(1.99))).toBeNull();
    expect(await getActiveBanner(at(2))).toMatchObject({ message: "Planned maintenance" });
    expect(await getActiveBanner(at(3))).toMatchObject({ message: "Planned maintenance" });
  });

  it("disappears at its end time", async () => {
    await scheduleBanner(window2to4, "admin", T0);
    expect(await getActiveBanner(at(3.99))).not.toBeNull();
    expect(await getActiveBanner(at(4))).toBeNull();
    expect(await getActiveBanner(at(10))).toBeNull();
  });

  it("never shows a cancelled banner, even after its start time passes", async () => {
    const banner = await scheduleBanner(window2to4, "admin", T0);
    await cancelBanner(banner.id, T0);
    expect(await getActiveBanner(at(1))).toBeNull();
    expect(await getActiveBanner(at(3))).toBeNull();
  });
});

describe("editing and cancelling", () => {
  it("lets an upcoming banner be edited, moving its window", async () => {
    const banner = await scheduleBanner(window2to4, "admin", T0);
    await editBanner(banner.id, { message: "New text", startsAt: at(5).toISOString(), endsAt: at(6).toISOString() }, T0);
    expect(await getActiveBanner(at(3))).toBeNull();
    expect(await getActiveBanner(at(5.5))).toMatchObject({ message: "New text" });
  });

  it("refuses to edit or cancel a banner that already started", async () => {
    const banner = await scheduleBanner(window2to4, "admin", T0);
    await expect(editBanner(banner.id, { message: "x" }, at(3))).rejects.toMatchObject({ code: "not_upcoming" });
    await expect(cancelBanner(banner.id, at(3))).rejects.toMatchObject({ code: "not_upcoming" });
  });

  it("rejects an invalid window", async () => {
    await expect(
      scheduleBanner({ message: "m", startsAt: at(4).toISOString(), endsAt: at(2).toISOString() }, "admin", T0)
    ).rejects.toMatchObject({ code: "invalid_input" });
    await expect(scheduleBanner({ ...window2to4, message: "  " }, "admin", T0)).rejects.toMatchObject({
      code: "invalid_input",
    });
  });
});

describe("HTTP", () => {
  it("requires admin to schedule", async () => {
    await request(app).post("/api/admin/maintenance-banners").send(window2to4).expect(403);
  });

  it("schedules, cancels, and exposes only an in-window banner publicly", async () => {
    const future = {
      message: "Soon",
      startsAt: new Date(Date.now() + 3600_000).toISOString(),
      endsAt: new Date(Date.now() + 7200_000).toISOString(),
    };
    const created = await request(app).post("/api/admin/maintenance-banners").set("authorization", "staff").send(future).expect(201);
    expect((await request(app).get("/api/maintenance-banner").expect(200)).body).toEqual({ banner: null });
    await request(app).delete(`/api/admin/maintenance-banners/${created.body.id}`).set("authorization", "staff").expect(200);
    await request(app).delete(`/api/admin/maintenance-banners/${created.body.id}`).set("authorization", "staff").expect(409);
    await request(app).delete("/api/admin/maintenance-banners/missing").set("authorization", "staff").expect(404);
  });
});
