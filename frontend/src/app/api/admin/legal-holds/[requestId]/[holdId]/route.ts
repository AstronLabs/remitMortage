// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { NextRequest } from "next/server";
import { proxyToBackend } from "../../proxy";

type Params = { params: Promise<{ requestId: string; holdId: string }> };

/** Releases (lifts) a hold. The confirmation step happens in the UI before this is called. */
export async function DELETE(request: NextRequest, { params }: Params) {
  const { requestId, holdId } = await params;
  return proxyToBackend(
    request,
    `/${encodeURIComponent(requestId)}/holds/${encodeURIComponent(holdId)}`,
    { method: "DELETE" }
  );
}
