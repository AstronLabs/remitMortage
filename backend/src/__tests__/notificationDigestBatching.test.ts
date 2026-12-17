// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

const mockDigestEntry = {
  create: jest.fn(),
  findMany: jest.fn(),
  deleteMany: jest.fn(),
};
const mockNotification = {
  create: jest.fn(),
};

jest.mock("../services/db.js", () => ({
  prisma: {
    digestEntry: mockDigestEntry,
    notification: mockNotification,
  },
  getCurrentTenant: () => ({ id: "tenant-1" }),
}));

jest.mock("../services/tenant.js", () => ({
  getCurrentTenant: () => ({ id: "tenant-1" }),
}));

const addNotificationJobMock = jest.fn();
jest.mock("../services/queueService.js", () => ({
  queueService: {
    addNotificationJob: (...args: unknown[]) => addNotificationJobMock(...args),
  },
}));

import { processDueDigests, queueForDigest } from "../services/notification";

describe("digest batching (issue #1098)", () => {
  beforeEach(() => {
    jest.clearAllMocks();
    mockNotification.create.mockResolvedValue({ id: "notif-1" });
  });

  it("queues a digest-eligible notification without dispatching it", async () => {
    const dueAt = new Date("2026-01-06T09:00:00.000Z");
    mockDigestEntry.create.mockResolvedValue({ id: "d1" });

    await queueForDigest("borrower@example.com", "EMAIL", "Deposit milestone", "80% reached", dueAt);

    expect(mockDigestEntry.create).toHaveBeenCalledWith({
      data: { recipient: "borrower@example.com", channel: "EMAIL", subject: "Deposit milestone", content: "80% reached", dueAt },
    });
    expect(mockNotification.create).not.toHaveBeenCalled();
    expect(addNotificationJobMock).not.toHaveBeenCalled();
  });

  it("combines every due entry for the same recipient and channel into one notification", async () => {
    const now = new Date("2026-01-06T09:00:00.000Z");
    mockDigestEntry.findMany.mockResolvedValue([
      {
        id: "d1",
        recipient: "borrower@example.com",
        channel: "EMAIL",
        subject: "Deposit milestone",
        content: "80% reached",
        dueAt: now,
        createdAt: new Date("2026-01-05T12:00:00.000Z"),
      },
      {
        id: "d2",
        recipient: "borrower@example.com",
        channel: "EMAIL",
        subject: "Deposit milestone",
        content: "100% reached",
        dueAt: now,
        createdAt: new Date("2026-01-05T18:00:00.000Z"),
      },
    ]);
    mockDigestEntry.deleteMany.mockResolvedValue({ count: 2 });

    const sent = await processDueDigests(now);

    expect(sent).toBe(1);
    expect(mockNotification.create).toHaveBeenCalledTimes(1);
    const content = mockNotification.create.mock.calls[0][0].data.content as string;
    expect(content).toContain("80% reached");
    expect(content).toContain("100% reached");
    expect(mockDigestEntry.deleteMany).toHaveBeenCalledWith({ where: { id: { in: ["d1", "d2"] } } });
  });

  it("sends separate notifications for different recipients or channels due at the same time", async () => {
    const now = new Date("2026-01-06T09:00:00.000Z");
    mockDigestEntry.findMany.mockResolvedValue([
      {
        id: "d1",
        recipient: "borrower-a@example.com",
        channel: "EMAIL",
        subject: "Deposit milestone",
        content: "80% reached",
        dueAt: now,
        createdAt: now,
      },
      {
        id: "d2",
        recipient: "borrower-a@example.com",
        channel: "SMS",
        subject: "Deposit milestone",
        content: "80% reached",
        dueAt: now,
        createdAt: now,
      },
      {
        id: "d3",
        recipient: "borrower-b@example.com",
        channel: "EMAIL",
        subject: "Deposit milestone",
        content: "50% reached",
        dueAt: now,
        createdAt: now,
      },
    ]);
    mockDigestEntry.deleteMany.mockResolvedValue({ count: 3 });

    const sent = await processDueDigests(now);

    expect(sent).toBe(3);
  });

  it("is a no-op when nothing is due yet", async () => {
    mockDigestEntry.findMany.mockResolvedValue([]);

    expect(await processDueDigests(new Date())).toBe(0);
    expect(mockNotification.create).not.toHaveBeenCalled();
    expect(mockDigestEntry.deleteMany).not.toHaveBeenCalled();
  });
});
