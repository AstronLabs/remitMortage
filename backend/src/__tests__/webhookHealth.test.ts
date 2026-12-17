// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { applyDispatchOutcome, reenable, type WebhookHealthState } from "../services/webhookHealth";

const fresh: WebhookHealthState = { consecutiveFailures: 0, disabled: false };

function run(outcomes: Array<"success" | "failure">, threshold: number): WebhookHealthState {
  return outcomes.reduce((s, o) => applyDispatchOutcome(s, o, threshold), fresh);
}

describe("webhook subscription health", () => {
  it("stays enabled for failures short of the threshold", () => {
    expect(run(["failure", "failure"], 3)).toEqual({ consecutiveFailures: 2, disabled: false });
  });

  it("disables once the threshold is reached", () => {
    expect(run(["failure", "failure", "failure"], 3).disabled).toBe(true);
  });

  it("resets the streak on a successful delivery", () => {
    expect(run(["failure", "failure", "success", "failure", "failure"], 3)).toEqual({
      consecutiveFailures: 2,
      disabled: false,
    });
  });

  it("re-enabling clears the failure count", () => {
    const disabled = run(["failure", "failure", "failure"], 3);
    expect(disabled.disabled).toBe(true);
    expect(reenable()).toEqual(fresh);
  });
});
