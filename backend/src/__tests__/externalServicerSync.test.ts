// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

const mockLoans = new Map<string, any>();
const mockEvents = new Map<string, any>();

jest.mock("../services/db.js", () => {
  const transactionClient: any = {
    loanApplication: {
      findFirst: jest.fn(async ({ where }: any) => {
        const loan = mockLoans.get(where.id);
        if (!loan || loan.deletedAt || !loan.completedTransfer || !where.servicingTransfers) return null;
        return { ...loan };
      }),
      updateMany: jest.fn(async ({ where, data }: any) => {
        const loan = mockLoans.get(where.id);
        if (
          !loan ||
          loan.servicer !== where.servicer ||
          loan.status !== where.status ||
          loan.version !== where.version
        ) return { count: 0 };
        Object.assign(loan, data, { version: loan.version + 1 });
        return { count: 1 };
      }),
    },
    externalServicingEvent: {
      findUnique: jest.fn(async ({ where }: any) => mockEvents.get(`${where.servicer_externalEventId.servicer}:${where.servicer_externalEventId.externalEventId}`) ?? null),
      create: jest.fn(async ({ data }: any) => {
        const key = `${data.servicer}:${data.externalEventId}`;
        if (mockEvents.has(key)) {
          const error: any = new Error("unique");
          error.code = "P2002";
          throw error;
        }
        const row = { id: `event-${mockEvents.size + 1}`, ...data };
        mockEvents.set(key, row);
        return row;
      }),
    },
  };
  return {
    prisma: {
      loanApplication: {
        findMany: jest.fn(async () => [...mockLoans.values()].filter((loan) => loan.servicer && loan.completedTransfer).map(({ id }) => ({ id }))),
        ...transactionClient.loanApplication,
      },
      externalServicingEvent: transactionClient.externalServicingEvent,
      $transaction: jest.fn(async (callback: any) => callback(transactionClient)),
    },
  };
});

jest.mock("../utils/logger.js", () => ({
  __esModule: true,
  default: { info: jest.fn(), warn: jest.fn(), error: jest.fn() },
}));

import { applyExternalServicerEvents } from "../services/externalServicerSync.js";

const event = {
  id: "ext-event-1",
  loanId: "loan-1",
  servicer: "Acme",
  fromStatus: "Repaying",
  toStatus: "Completed",
  occurredAt: "2026-12-17T12:00:00.000Z",
};

beforeEach(() => {
  mockLoans.clear();
  mockEvents.clear();
  mockLoans.set("loan-1", {
    id: "loan-1",
    status: "Repaying",
    version: 1,
    servicer: "Acme",
    deletedAt: null,
    completedTransfer: true,
  });
});

describe("external servicer status sync", () => {
  it("applies an external status change and records its event", async () => {
    const result = await applyExternalServicerEvents([event]);

    expect(result).toMatchObject({ applied: 1, conflicts: 0, duplicates: 0 });
    expect(mockLoans.get("loan-1")).toMatchObject({ status: "Completed", version: 2 });
    expect(mockEvents.get("Acme:ext-event-1")).toMatchObject({
      fromStatus: "Repaying",
      toStatus: "Completed",
      outcome: "APPLIED",
    });
  });

  it("does not apply the same external event twice", async () => {
    await applyExternalServicerEvents([event]);
    const result = await applyExternalServicerEvents([event]);

    expect(result.duplicates).toBe(1);
    expect(mockLoans.get("loan-1")).toMatchObject({ status: "Completed", version: 2 });
    expect(mockEvents.size).toBe(1);
  });

  it("flags a conflicting platform status without overwriting it", async () => {
    mockLoans.get("loan-1").status = "Approved";
    const result = await applyExternalServicerEvents([event]);

    expect(result.conflicts).toBe(1);
    expect(mockLoans.get("loan-1")).toMatchObject({ status: "Approved", version: 1 });
    expect(mockEvents.get("Acme:ext-event-1")).toMatchObject({
      outcome: "CONFLICT",
      conflictReason: "Expected Repaying, but platform state is Approved.",
    });
  });
});
