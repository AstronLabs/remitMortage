CREATE TABLE "ScheduledMaintenanceBanner" (
  "id" TEXT PRIMARY KEY,
  "message" TEXT NOT NULL,
  "startsAt" TIMESTAMP(3) NOT NULL,
  "endsAt" TIMESTAMP(3) NOT NULL,
  "status" TEXT NOT NULL DEFAULT 'SCHEDULED',
  "createdBy" TEXT NOT NULL,
  "createdAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  "updatedAt" TIMESTAMP(3) NOT NULL
);

CREATE INDEX "ScheduledMaintenanceBanner_startsAt_endsAt_idx" ON "ScheduledMaintenanceBanner"("startsAt", "endsAt");
