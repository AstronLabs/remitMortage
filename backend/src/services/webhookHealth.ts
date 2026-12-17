// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Consecutive-failure policy for webhook subscriptions (#1090).
 *
 * The worker records each dispatch outcome and the auto-disable sweep pauses
 * a subscription once it crosses the configured threshold. This module is
 * that rule on its own, so it can be tested without a database: a failure
 * increments the streak, a success resets it, and a subscription is disabled
 * only when the streak reaches the threshold. Re-enabling starts from zero.
 */

export interface WebhookHealthState {
  consecutiveFailures: number;
  disabled: boolean;
}

export function applyDispatchOutcome(
  state: WebhookHealthState,
  outcome: "success" | "failure",
  threshold: number,
): WebhookHealthState {
  if (state.disabled) return state;
  if (outcome === "success") return { consecutiveFailures: 0, disabled: false };
  const consecutiveFailures = state.consecutiveFailures + 1;
  return { consecutiveFailures, disabled: threshold > 0 && consecutiveFailures >= threshold };
}

export function reenable(): WebhookHealthState {
  return { consecutiveFailures: 0, disabled: false };
}
