-- Borrower disputes of a single statement line item, tracked OPEN ->
-- UNDER_REVIEW -> RESOLVED, with the admin's outcome and any adjustment.

CREATE TABLE "StatementDispute" (
  "id" TEXT NOT NULL,
  "loanApplicationId" TEXT NOT NULL,
  "borrowerAddress" TEXT NOT NULL,
  "statementPeriod" TEXT NOT NULL,
  "lineItemId" TEXT NOT NULL,
  "lineItemLabel" TEXT,
  "reason" TEXT NOT NULL,
  "status" TEXT NOT NULL DEFAULT 'OPEN',
  "outcome" TEXT,
  "adjustmentAmount" DOUBLE PRECISION NOT NULL DEFAULT 0,
  "resolutionNote" TEXT,
  "reviewedBy" TEXT,
  "reviewStartedAt" TIMESTAMP(3),
  "resolvedBy" TEXT,
  "resolvedAt" TIMESTAMP(3),
  "createdAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  "updatedAt" TIMESTAMP(3) NOT NULL,
  CONSTRAINT "StatementDispute_pkey" PRIMARY KEY ("id")
);

CREATE INDEX "StatementDispute_loanApplicationId_statementPeriod_idx"
  ON "StatementDispute"("loanApplicationId", "statementPeriod");
CREATE INDEX "StatementDispute_borrowerAddress_idx"
  ON "StatementDispute"("borrowerAddress");
CREATE INDEX "StatementDispute_status_createdAt_idx"
  ON "StatementDispute"("status", "createdAt");
