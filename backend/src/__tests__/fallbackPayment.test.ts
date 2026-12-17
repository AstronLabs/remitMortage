// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Fallback payment method registration + collection flow (issue #1096).
 * Prisma is mocked with an in-memory table so the service path runs
 * without a database.
 */

const paymentMethods: any[] = [];
const auditEntries: any[] = [];

jest.mock("../services/audit.js", () => ({
  logAudit: (entry: any) => {
    auditEntries.push(entry);
  },
}));
jest.mock("../services/db.js", () => ({
  prisma: {
    borrowerPaymentMethod: {
      findFirst: jest.fn(async ({ where }: any) =>
        paymentMethods.find(
          (m) => m.borrowerAddress === where.borrowerAddress && m.role === where.role
        ) ?? null
      ),
      findMany: jest.fn(async ({ where }: any) =>
        paymentMethods.filter((m) => m.borrowerAddress === where.borrowerAddress)
      ),
      create: jest.fn(async ({ data }: any) => {
        const row = { id: `pm-${paymentMethods.length + 1}`, ...data, createdAt: new Date() };
        paymentMethods.push(row);
        return row;
      }),
      update: jest.fn(async ({ where, data }: any) => {
        const row = paymentMethods.find((m) => m.id === where.id)!;
        Object.assign(row, data);
        return row;
      }),
    },
  },
}));

import {
  setPaymentMethod,
  listPaymentMethods,
  collectPayment,
  FallbackPaymentError,
} from "../services/fallbackPayment.js";

describe("fallback payment method flow (issue #1096)", () => {
  beforeEach(() => {
    paymentMethods.length = 0;
    auditEntries.length = 0;
  });

  it("borrower can register a primary and fallback method and list them back", async () => {
    await setPaymentMethod({
      borrowerAddress: "GBORROWER",
      role: "PRIMARY",
      provider: "STELLAR_WALLET",
      externalRef: "wallet-1",
    });
    await setPaymentMethod({
      borrowerAddress: "GBORROWER",
      role: "FALLBACK",
      provider: "BANK_TRANSFER",
      externalRef: "bank-1",
    });

    const methods = await listPaymentMethods("GBORROWER");
    expect(methods).toHaveLength(2);
    expect(methods.map((m: any) => m.role).sort()).toEqual(["FALLBACK", "PRIMARY"]);
  });

  it("replaces an existing method for the same role instead of duplicating it", async () => {
    await setPaymentMethod({
      borrowerAddress: "GBORROWER",
      role: "PRIMARY",
      provider: "STELLAR_WALLET",
      externalRef: "wallet-1",
    });
    await setPaymentMethod({
      borrowerAddress: "GBORROWER",
      role: "PRIMARY",
      provider: "CARD",
      externalRef: "card-1",
    });

    const methods = await listPaymentMethods("GBORROWER");
    expect(methods).toHaveLength(1);
    expect(methods[0].provider).toBe("CARD");
    expect(methods[0].externalRef).toBe("card-1");
  });

  it("rejects an unrecognized provider or role", async () => {
    await expect(
      setPaymentMethod({
        borrowerAddress: "GBORROWER",
        role: "PRIMARY",
        provider: "CRYPTO_EXCHANGE",
        externalRef: "x-1",
      })
    ).rejects.toThrow(FallbackPaymentError);

    await expect(
      setPaymentMethod({
        borrowerAddress: "GBORROWER",
        role: "SECONDARY",
        provider: "CARD",
        externalRef: "x-1",
      })
    ).rejects.toThrow(FallbackPaymentError);
  });

  it("collects via the primary method and never touches the fallback", async () => {
    await setPaymentMethod({
      borrowerAddress: "GBORROWER",
      role: "PRIMARY",
      provider: "STELLAR_WALLET",
      externalRef: "wallet-1",
    });
    await setPaymentMethod({
      borrowerAddress: "GBORROWER",
      role: "FALLBACK",
      provider: "BANK_TRANSFER",
      externalRef: "bank-1",
    });

    const attemptCharge = jest.fn(async (method: any) => method.role === "PRIMARY");
    const notify = jest.fn(async () => {});

    const result = await collectPayment("GBORROWER", 100, { attemptCharge, notify });

    expect(result).toEqual({ succeeded: true, method: "PRIMARY" });
    expect(attemptCharge).toHaveBeenCalledTimes(1);
    expect(notify).toHaveBeenCalledWith("GBORROWER", expect.stringContaining("primary"));
  });

  it("retries the fallback once when the primary attempt fails, and notifies which method succeeded", async () => {
    await setPaymentMethod({
      borrowerAddress: "GBORROWER",
      role: "PRIMARY",
      provider: "STELLAR_WALLET",
      externalRef: "wallet-1",
    });
    await setPaymentMethod({
      borrowerAddress: "GBORROWER",
      role: "FALLBACK",
      provider: "BANK_TRANSFER",
      externalRef: "bank-1",
    });

    const attemptCharge = jest.fn(async (method: any) => method.role === "FALLBACK");
    const notify = jest.fn(async () => {});

    const result = await collectPayment("GBORROWER", 100, { attemptCharge, notify });

    expect(result).toEqual({ succeeded: true, method: "FALLBACK" });
    expect(attemptCharge).toHaveBeenCalledTimes(2);
    expect(notify).toHaveBeenCalledWith("GBORROWER", expect.stringContaining("fallback"));
  });

  it("notifies the borrower when both the primary and fallback attempts fail", async () => {
    await setPaymentMethod({
      borrowerAddress: "GBORROWER",
      role: "PRIMARY",
      provider: "STELLAR_WALLET",
      externalRef: "wallet-1",
    });
    await setPaymentMethod({
      borrowerAddress: "GBORROWER",
      role: "FALLBACK",
      provider: "BANK_TRANSFER",
      externalRef: "bank-1",
    });

    const attemptCharge = jest.fn(async () => false);
    const notify = jest.fn(async () => {});

    const result = await collectPayment("GBORROWER", 100, { attemptCharge, notify });

    expect(result).toEqual({ succeeded: false, method: null });
    expect(attemptCharge).toHaveBeenCalledTimes(2);
    expect(notify).toHaveBeenCalledWith("GBORROWER", expect.stringContaining("Both"));
  });

  it("fails fast when no primary payment method is registered", async () => {
    const attemptCharge = jest.fn(async () => true);
    const notify = jest.fn(async () => {});

    await expect(collectPayment("GNOBODY", 100, { attemptCharge, notify })).rejects.toThrow(
      FallbackPaymentError
    );
    expect(attemptCharge).not.toHaveBeenCalled();
  });
});
