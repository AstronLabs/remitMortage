// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Outbound webhook payload size cap with pagination for large events
 * (issue #1100).
 */

const findManyMock = jest.fn();
const subscriptionUpdateMock = jest.fn();
const addWebhookJobMock = jest.fn();

jest.mock("../services/db.js", () => ({
  prisma: {
    webhookSubscription: {
      findMany: (...args: unknown[]) => findManyMock(...args),
      update: (...args: unknown[]) => subscriptionUpdateMock(...args),
    },
  },
}));

jest.mock("../services/queueService.js", () => ({
  queueService: {
    addWebhookJob: (...args: unknown[]) => addWebhookJobMock(...args),
  },
}));

const TEST_MAX_PAYLOAD_SIZE = 1_000;
jest.mock("../config.js", () => ({
  loadConfig: () => ({ webhookMaxPayloadSize: TEST_MAX_PAYLOAD_SIZE }),
}));

import {
  dispatchEvent,
  paginateEventData,
  updateSubscriptionSubtypeFilters,
} from "../services/webhook";

const BASE_FIELDS = { contractId: "CDUMMY", borrower: "GBORROWER", amount: "1000", ledger: 10 };

function recordsOfSize(count: number): Array<Record<string, unknown>> {
  return Array.from({ length: count }, (_, i) => ({ id: `record-${i}`, note: "x".repeat(50) }));
}

describe("paginateEventData", () => {
  it("returns the data unchanged, with no pagination field, when there are no records", () => {
    const pages = paginateEventData(BASE_FIELDS, 1_000);
    expect(pages).toEqual([BASE_FIELDS]);
  });

  it("returns a single unpaginated page when the full payload already fits", () => {
    const data = { ...BASE_FIELDS, records: recordsOfSize(3) };
    const pages = paginateEventData(data, 10_000);

    expect(pages).toEqual([data]);
    expect(pages[0].pagination).toBeUndefined();
  });

  it("splits a large record list into multiple pages, none exceeding the size cap", () => {
    const records = recordsOfSize(50);
    const data = { ...BASE_FIELDS, records };
    const maxBytes = 1_000;

    const pages = paginateEventData(data, maxBytes);

    expect(pages.length).toBeGreaterThan(1);
    for (const page of pages) {
      expect(Buffer.byteLength(JSON.stringify(page), "utf8")).toBeLessThanOrEqual(maxBytes);
      expect(page.pagination?.pageCount).toBe(pages.length);
    }
  });

  it("numbers pages sequentially starting at 1, all sharing the same eventId", () => {
    const pages = paginateEventData({ ...BASE_FIELDS, records: recordsOfSize(50) }, 1_000);

    const eventId = pages[0].pagination?.eventId;
    expect(eventId).toBeTruthy();
    pages.forEach((page, index) => {
      expect(page.pagination).toEqual({ eventId, page: index + 1, pageCount: pages.length });
    });
  });

  it("reassembles to the exact original record list by concatenating pages in order", () => {
    const records = recordsOfSize(50);
    const pages = paginateEventData({ ...BASE_FIELDS, records }, 1_000);

    const reassembled = pages
      .sort((a, b) => (a.pagination?.page ?? 0) - (b.pagination?.page ?? 0))
      .flatMap((page) => page.records ?? []);

    expect(reassembled).toEqual(records);
  });

  it("never drops a record even if it alone exceeds the size cap", () => {
    const hugeRecord = { id: "huge", note: "x".repeat(5_000) };
    const pages = paginateEventData({ ...BASE_FIELDS, records: [hugeRecord] }, 100);

    expect(pages).toHaveLength(1);
    expect(pages[0].records).toEqual([hugeRecord]);
  });
});

describe("dispatchEvent pagination fan-out", () => {
  beforeEach(() => {
    jest.clearAllMocks();
    addWebhookJobMock.mockResolvedValue({});
    subscriptionUpdateMock.mockImplementation(async ({ data }: any) => ({
      id: "sub-filtered",
      subtypeFilters: data.subtypeFilters,
    }));
  });

  it("enqueues one job for a small event (no pagination)", async () => {
    findManyMock.mockResolvedValue([
      { id: "sub-1", url: "https://example.com/hook", secret: "enc", webhookSchemaVersion: 2 },
    ]);

    dispatchEvent("deposit", { ...BASE_FIELDS });
    await new Promise((r) => setTimeout(r, 20));

    expect(addWebhookJobMock).toHaveBeenCalledTimes(1);
    const [jobData] = addWebhookJobMock.mock.calls[0];
    expect((jobData as any).data).toEqual(BASE_FIELDS);
  });

  it("enqueues one job per page, per subscription, for an oversized event", async () => {
    findManyMock.mockResolvedValue([
      { id: "sub-1", url: "https://a.example.com/hook", secret: "enc", webhookSchemaVersion: 2 },
      { id: "sub-2", url: "https://b.example.com/hook", secret: "enc", webhookSchemaVersion: 2 },
    ]);

    const records = recordsOfSize(50);
    dispatchEvent("deposit", { ...BASE_FIELDS, records });
    await new Promise((r) => setTimeout(r, 20));

    const pages = paginateEventData({ ...BASE_FIELDS, records }, TEST_MAX_PAYLOAD_SIZE);
    expect(pages.length).toBeGreaterThan(1);
    expect(addWebhookJobMock).toHaveBeenCalledTimes(2 * pages.length);

    const sub1Calls = addWebhookJobMock.mock.calls.filter(
      ([job]: any) => job.subscriptionId === "sub-1"
    );
    expect(sub1Calls).toHaveLength(pages.length);
  });

  it("filters only matching subtypes and preserves unfiltered delivery", async () => {
    findManyMock.mockResolvedValue([
      { id: "sub-match", url: "https://match.example/hook", secret: "enc", webhookSchemaVersion: 2, subtypeFilters: { deposit: ["payment_received"] } },
      { id: "sub-no-match", url: "https://no-match.example/hook", secret: "enc", webhookSchemaVersion: 2, subtypeFilters: { deposit: ["escrow_funded"] } },
      { id: "sub-unfiltered", url: "https://all.example/hook", secret: "enc", webhookSchemaVersion: 2 },
    ]);

    dispatchEvent("deposit", { ...BASE_FIELDS, subtype: "payment_received" });
    await new Promise((resolve) => setTimeout(resolve, 20));

    expect(addWebhookJobMock.mock.calls.map(([job]: any) => job.subscriptionId).sort()).toEqual([
      "sub-match",
      "sub-unfiltered",
    ]);
  });

  it("uses an updated filter on the next event", async () => {
    findManyMock.mockResolvedValue([
      { id: "sub-filtered", url: "https://filtered.example/hook", secret: "enc", webhookSchemaVersion: 2, subtypeFilters: { deposit: ["escrow_funded"] } },
    ]);
    dispatchEvent("deposit", { ...BASE_FIELDS, subtype: "payment_received" });
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(addWebhookJobMock).not.toHaveBeenCalled();

    await updateSubscriptionSubtypeFilters("sub-filtered", { deposit: ["payment_received"] });
    findManyMock.mockResolvedValue([
      { id: "sub-filtered", url: "https://filtered.example/hook", secret: "enc", webhookSchemaVersion: 2, subtypeFilters: { deposit: ["payment_received"] } },
    ]);
    dispatchEvent("deposit", { ...BASE_FIELDS, subtype: "payment_received" });
    await new Promise((resolve) => setTimeout(resolve, 20));

    expect(subscriptionUpdateMock).toHaveBeenCalledWith({
      where: { id: "sub-filtered" },
      data: { subtypeFilters: { deposit: ["payment_received"] } },
    });
    expect(addWebhookJobMock).toHaveBeenCalledTimes(1);
  });
});
