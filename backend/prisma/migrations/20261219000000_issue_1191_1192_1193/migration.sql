CREATE TYPE "CoApplicantContactType" AS ENUM ('EMAIL', 'PHONE');
CREATE TYPE "CoApplicantInvitationStatus" AS ENUM ('INVITED', 'SUBMITTED', 'EXPIRED');

ALTER TABLE "WebhookSubscription"
ADD COLUMN "subtypeFilters" JSONB;

CREATE TABLE "CoApplicantInvitation" (
    "id" TEXT NOT NULL,
    "loanApplicationId" TEXT NOT NULL,
    "contactType" "CoApplicantContactType" NOT NULL,
    "contactEnc" TEXT NOT NULL,
    "tokenHash" TEXT NOT NULL,
    "status" "CoApplicantInvitationStatus" NOT NULL DEFAULT 'INVITED',
    "invitedByAddress" TEXT NOT NULL,
    "submittedByWallet" TEXT,
    "sectionDataEnc" TEXT,
    "expiresAt" TIMESTAMP(3) NOT NULL,
    "submittedAt" TIMESTAMP(3),
    "createdAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "updatedAt" TIMESTAMP(3) NOT NULL,

    CONSTRAINT "CoApplicantInvitation_pkey" PRIMARY KEY ("id")
);

CREATE TABLE "ExternalServicingEvent" (
    "id" TEXT NOT NULL,
    "servicer" TEXT NOT NULL,
    "externalEventId" TEXT NOT NULL,
    "loanApplicationId" TEXT NOT NULL,
    "fromStatus" TEXT NOT NULL,
    "toStatus" TEXT NOT NULL,
    "outcome" TEXT NOT NULL,
    "conflictReason" TEXT,
    "occurredAt" TIMESTAMP(3),
    "createdAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT "ExternalServicingEvent_pkey" PRIMARY KEY ("id")
);

CREATE UNIQUE INDEX "CoApplicantInvitation_loanApplicationId_key"
ON "CoApplicantInvitation"("loanApplicationId");

CREATE UNIQUE INDEX "CoApplicantInvitation_tokenHash_key"
ON "CoApplicantInvitation"("tokenHash");

CREATE INDEX "CoApplicantInvitation_status_expiresAt_idx"
ON "CoApplicantInvitation"("status", "expiresAt");

CREATE UNIQUE INDEX "ExternalServicingEvent_servicer_externalEventId_key"
ON "ExternalServicingEvent"("servicer", "externalEventId");

CREATE INDEX "ExternalServicingEvent_outcome_createdAt_idx"
ON "ExternalServicingEvent"("outcome", "createdAt");

CREATE INDEX "ExternalServicingEvent_loanApplicationId_createdAt_idx"
ON "ExternalServicingEvent"("loanApplicationId", "createdAt");

ALTER TABLE "CoApplicantInvitation"
ADD CONSTRAINT "CoApplicantInvitation_loanApplicationId_fkey"
FOREIGN KEY ("loanApplicationId") REFERENCES "LoanApplication"("id")
ON DELETE CASCADE ON UPDATE CASCADE;

ALTER TABLE "ExternalServicingEvent"
ADD CONSTRAINT "ExternalServicingEvent_loanApplicationId_fkey"
FOREIGN KEY ("loanApplicationId") REFERENCES "LoanApplication"("id")
ON DELETE CASCADE ON UPDATE CASCADE;
