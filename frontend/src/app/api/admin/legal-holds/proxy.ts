// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { NextRequest, NextResponse } from "next/server";

const backendUrl = process.env.BACKEND_API_URL || "http://localhost:4000";

function forwardedHeaders(request: NextRequest, json = false) {
  const headers = new Headers();
  const cookie = request.headers.get("cookie");
  const csrf = request.headers.get("x-csrf-token");
  const auth = request.headers.get("authorization");
  if (cookie) headers.set("cookie", cookie);
  if (csrf) headers.set("x-csrf-token", csrf);
  if (auth) headers.set("authorization", auth);
  if (json) headers.set("content-type", "application/json");
  return headers;
}

/** Forwards to the backend's erasure-request/legal-hold endpoints, keeping its status and body. */
export async function proxyToBackend(
  request: NextRequest,
  path: string,
  init: { method: string; body?: unknown }
): Promise<NextResponse> {
  try {
    const response = await fetch(`${backendUrl}/api/gdpr/erasure-requests${path}`, {
      method: init.method,
      headers: forwardedHeaders(request, init.body !== undefined),
      body: init.body !== undefined ? JSON.stringify(init.body) : undefined,
      cache: "no-store",
      signal: AbortSignal.timeout(15_000),
    });
    const data = await response.json().catch(() => ({}));
    return NextResponse.json(data, { status: response.status });
  } catch {
    return NextResponse.json(
      { error: "legal_hold_unavailable", message: "The legal hold service is unavailable." },
      { status: 503 }
    );
  }
}
