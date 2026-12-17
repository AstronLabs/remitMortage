CREATE TABLE "ReapplicationCooldownOverride" (
  "stellarAddress" TEXT PRIMARY KEY,
  "grantedBy" TEXT NOT NULL,
  "reason" TEXT NOT NULL,
  "grantedAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP
);
