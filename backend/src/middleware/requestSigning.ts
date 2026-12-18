// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

import { createHash, createHmac, timingSafeEqual } from "node:crypto";
import type { IncomingMessage } from "node:http";
import type { Request } from "express";

const hashes = new WeakMap<IncomingMessage, string>();
const digest = (body: Buffer) => createHash("sha256").update(body).digest("hex");

export function rememberBody(req: IncomingMessage, body: Buffer) {
  hashes.set(req, digest(body));
}

export function validRequestSignature(req: Request, key: { id: string; key: string }): boolean {
  const signature = req.headers["x-api-signature"];
  const timestamp = req.headers["x-api-timestamp"];
  const keys = JSON.parse(process.env.API_SIGNING_SECRETS ?? "{}");
  if (!keys || typeof keys !== "object" || Array.isArray(keys)) return false;
  if (!Object.hasOwn(keys, key.id)) return signature === undefined && timestamp === undefined;

  const secret = keys[key.id];
  const tolerance = Number(process.env.API_SIGNATURE_TOLERANCE_MS ?? 300000);
  if (typeof secret !== "string" || !secret || secret === key.key ||
      typeof timestamp !== "string" || !/^\d{13}$/.test(timestamp) ||
      !Number.isSafeInteger(tolerance) || tolerance < 0 ||
      Math.abs(Date.now() - Number(timestamp)) > tolerance ||
      typeof signature !== "string" || !/^[a-f0-9]{64}$/.test(signature)) return false;

  const hash = hashes.get(req);
  if (!hash && (req.headers["transfer-encoding"] || Number(req.headers["content-length"]) > 0)) {
    return false;
  }
  const message = [req.method, req.originalUrl, hash ?? digest(Buffer.alloc(0)), timestamp].join("\n");
  const expected = createHmac("sha256", secret).update(message).digest();
  return timingSafeEqual(expected, Buffer.from(signature, "hex"));
}
