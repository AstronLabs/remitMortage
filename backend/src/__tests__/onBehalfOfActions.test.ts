// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

const mockAuditLog = {
  findMany: jest.fn(),
};

jest.mock("../services/db.js", () => ({
  prisma: {
    auditLog: mockAuditLog,
  },
}));

const logAuditMock = jest.fn();
jest.mock("../services/audit.js", () => ({
  logAudit: (...args: unknown[]) => logAuditMock(...args),
}));

const updateCommunicationPreferencesMock = jest.fn();
jest.mock("../services/communicationPreferences.js", () => ({
  updateCommunicationPreferences: (...args: unknown[]) => updateCommunicationPreferencesMock(...args),
}));

import {
  ON_BEHALF_OF_ACTION,
  getOnBehalfOfActionsForUser,
  performOnBehalfOfAction,
} from "../services/onBehalfOfActions";

const ADMIN = "GADMIN1111111111111111111111111111111111111111111111";
const TARGET = "GTARGET2222222222222222222222222222222222222222222222";

describe("performOnBehalfOfAction", () => {
  beforeEach(() => {
    jest.clearAllMocks();
  });

  it("rejects an action with no reason, before doing anything", async () => {
    await expect(
      performOnBehalfOfAction({
        adminAddress: ADMIN,
        targetAddress: TARGET,
        actionType: "UPDATE_COMMUNICATION_PREFERENCE",
        reason: "   ",
        payload: [{ category: "DEPOSITS", channel: "EMAIL", enabled: false }],
      })
    ).rejects.toThrow(/reason is required/i);

    expect(updateCommunicationPreferencesMock).not.toHaveBeenCalled();
    expect(logAuditMock).not.toHaveBeenCalled();
  });

  it("performs the action and logs an audit entry with admin, target, action and reason", async () => {
    const matrix = { DEPOSITS: { EMAIL: { enabled: false, consentTimestamp: null, consentSource: null } } };
    updateCommunicationPreferencesMock.mockResolvedValue(matrix);

    const payload = [{ category: "DEPOSITS", channel: "EMAIL", enabled: false }];
    const result = await performOnBehalfOfAction({
      adminAddress: ADMIN,
      targetAddress: TARGET,
      actionType: "UPDATE_COMMUNICATION_PREFERENCE",
      reason: "User asked support to opt out by phone",
      ipAddress: "10.0.0.5",
      payload,
    });

    expect(result).toBe(matrix);
    expect(updateCommunicationPreferencesMock).toHaveBeenCalledWith(TARGET, payload);

    expect(logAuditMock).toHaveBeenCalledTimes(1);
    expect(logAuditMock).toHaveBeenCalledWith(
      expect.objectContaining({
        action: ON_BEHALF_OF_ACTION,
        actorAddress: ADMIN,
        ipAddress: "10.0.0.5",
        metadata: expect.objectContaining({
          targetAddress: TARGET,
          actionType: "UPDATE_COMMUNICATION_PREFERENCE",
          reason: "User asked support to opt out by phone",
        }),
      })
    );
  });
});

describe("getOnBehalfOfActionsForUser", () => {
  beforeEach(() => {
    jest.clearAllMocks();
  });

  it("returns the on-behalf-of actions recorded for a user's own address", async () => {
    const createdAt = new Date("2026-02-01T10:00:00.000Z");
    mockAuditLog.findMany.mockResolvedValue([
      {
        id: "audit-1",
        actorAddress: ADMIN,
        createdAt,
        metadata: {
          targetAddress: TARGET,
          actionType: "UPDATE_COMMUNICATION_PREFERENCE",
          reason: "User asked support to opt out by phone",
        },
      },
    ]);

    const actions = await getOnBehalfOfActionsForUser(TARGET);

    expect(mockAuditLog.findMany).toHaveBeenCalledWith(
      expect.objectContaining({
        where: expect.objectContaining({
          action: ON_BEHALF_OF_ACTION,
          metadata: { path: ["targetAddress"], equals: TARGET },
        }),
      })
    );

    expect(actions).toEqual([
      {
        id: "audit-1",
        adminAddress: ADMIN,
        targetAddress: TARGET,
        actionType: "UPDATE_COMMUNICATION_PREFERENCE",
        reason: "User asked support to opt out by phone",
        createdAt: createdAt.toISOString(),
      },
    ]);
  });

  it("returns an empty list for a user with no on-behalf-of actions", async () => {
    mockAuditLog.findMany.mockResolvedValue([]);
    expect(await getOnBehalfOfActionsForUser(TARGET)).toEqual([]);
  });
});
