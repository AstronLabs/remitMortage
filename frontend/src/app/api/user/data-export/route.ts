// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { NextRequest, NextResponse } from "next/server";

const BACKEND_URL = process.env.BACKEND_API_URL || "http://localhost:4000";

/**
 * Proxies the signed-in user's data export (issue #1290). The backend only
 * ever exports the account identified by the session cookie, so no identifier
 * is accepted from the client.
 */
export async function GET(request: NextRequest) {
  const headers = new Headers();
  const cookie = request.headers.get("cookie");
  if (cookie) headers.set("cookie", cookie);

  try {
    const response = await fetch(`${BACKEND_URL}/api/user/data-export`, {
      method: "GET",
      headers,
      cache: "no-store",
      signal: AbortSignal.timeout(60_000),
    });

    const responseHeaders = new Headers({ "cache-control": "no-store" });
    for (const name of ["content-type", "content-disposition"]) {
      const value = response.headers.get(name);
      if (value) responseHeaders.set(name, value);
    }
    return new NextResponse(response.body, { status: response.status, headers: responseHeaders });
  } catch {
    return NextResponse.json(
      { error: "export_service_unavailable", message: "The data export service is unavailable." },
      { status: 502 }
    );
  }
}
