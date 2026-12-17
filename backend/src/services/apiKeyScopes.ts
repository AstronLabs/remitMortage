// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * The known scopes an API key can be granted (issue #1094).
 *
 * This is the one place that names every scope `requireScopedApiKey` actually
 * checks for, so key creation and scope changes can be validated against a
 * real, closed set instead of accepting any string an admin happens to type.
 * `"*"` is handled separately by `requireScopedApiKey` as a wildcard and is
 * never itself an assignable scope here, so a typo'd scope can never be
 * mistaken for "grants everything."
 *
 * Add to this list only once a route actually calls
 * `requireScopedApiKey(theNewScope)` — an unused scope is exactly the kind of
 * stub this registry exists to prevent.
 */
export const API_KEY_SCOPES = ["export:transactions"] as const;

export type ApiKeyScope = (typeof API_KEY_SCOPES)[number];

export function isValidApiKeyScope(scope: string): scope is ApiKeyScope {
  return (API_KEY_SCOPES as readonly string[]).includes(scope);
}

/** The first scope in `scopes` that is not a recognized `ApiKeyScope`, or null if all are valid. */
export function firstInvalidApiKeyScope(scopes: string[]): string | null {
  return scopes.find((scope) => !isValidApiKeyScope(scope)) ?? null;
}
