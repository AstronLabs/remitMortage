// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

/**
 * Fallback payment method HTTP surface (issue #1096).
 *
 * Borrower endpoints live under /api/borrower (ownership-checked):
 *   POST /api/borrower/:address/payment-methods — register/replace PRIMARY or FALLBACK
 *   GET  /api/borrower/:address/payment-methods — list registered methods
 */

import { Router, Response } from "express";
import type { AuthenticatedRequest } from "../middleware/auth.js";
import { requireBorrowerAddressOwnership } from "../security/requireResourceOwnership.js";
import { setPaymentMethod, listPaymentMethods, FallbackPaymentError } from "../services/fallbackPayment.js";
import logger from "../utils/logger.js";

export const fallbackPaymentRouter = Router();

fallbackPaymentRouter.post("/:address/payment-methods", async (req: AuthenticatedRequest, res: Response) => {
  const address = String(req.params?.address ?? "");
  if (!requireBorrowerAddressOwnership(req, res, address)) return;
  try {
    const method = await setPaymentMethod({
      borrowerAddress: address,
      role: (req.body ?? {}).role,
      provider: (req.body ?? {}).provider,
      externalRef: (req.body ?? {}).externalRef,
    });
    return res.status(201).json(method);
  } catch (err) {
    if (err instanceof FallbackPaymentError) {
      return res.status(err.httpStatus).json({ error: err.code, message: err.message });
    }
    logger.error("Setting payment method failed", { err });
    return res.status(500).json({ error: "payment_method_set_failed" });
  }
});

fallbackPaymentRouter.get("/:address/payment-methods", async (req: AuthenticatedRequest, res: Response) => {
  const address = String(req.params?.address ?? "");
  if (!requireBorrowerAddressOwnership(req, res, address)) return;
  try {
    const methods = await listPaymentMethods(address);
    return res.json({ borrowerAddress: address, methods });
  } catch (err) {
    logger.error("Listing payment methods failed", { err });
    return res.status(500).json({ error: "failed_to_list_payment_methods" });
  }
});
