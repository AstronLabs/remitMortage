// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { NextRequest, NextResponse } from "next/server";
import { forwardedHeaders } from "../forwardedHeaders";

const backendUrl = process.env.BACKEND_API_URL || "http://localhost:4000";

/** Status of one of the calling admin's export jobs (#1199). */
export async function GET(request: NextRequest, { params }: { params: Promise<{ id: string }> }) {
  const { id } = await params;
  try {
    const response = await fetch(`${backendUrl}/api/admin/export-jobs/${encodeURIComponent(id)}`, {
      headers: forwardedHeaders(request),
    });
    return NextResponse.json(await response.json(), { status: response.status });
  } catch {
    return NextResponse.json(
      { error: "export_jobs_unavailable", message: "Export status is unavailable." },
      { status: 503 }
    );
  }
}
