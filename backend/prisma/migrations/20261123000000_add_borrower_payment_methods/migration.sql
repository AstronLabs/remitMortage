-- Issue #1096: fallback payment method for failed primary repayment attempts.
-- Borrowers register a PRIMARY and optional FALLBACK payment method;
-- collectPayment retries the fallback once when the primary attempt fails.

CREATE TYPE "PaymentMethodRole" AS ENUM ('PRIMARY', 'FALLBACK');

CREATE TABLE "BorrowerPaymentMethod" (
  "id" TEXT NOT NULL,
  "borrowerAddress" TEXT NOT NULL,
  "role" "PaymentMethodRole" NOT NULL,
  "provider" TEXT NOT NULL,
  "externalRef" TEXT NOT NULL,
  "createdAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  "updatedAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  CONSTRAINT "BorrowerPaymentMethod_pkey" PRIMARY KEY ("id")
);

CREATE UNIQUE INDEX "BorrowerPaymentMethod_borrowerAddress_role_key"
  ON "BorrowerPaymentMethod"("borrowerAddress", "role");
