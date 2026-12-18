CREATE TABLE "AdminExportJob" (
  "id" TEXT PRIMARY KEY,
  "requestedBy" TEXT NOT NULL,
  "kind" TEXT NOT NULL,
  "status" TEXT NOT NULL DEFAULT 'QUEUED' CHECK ("status" IN ('QUEUED', 'RUNNING', 'COMPLETE', 'FAILED')),
  "processedRows" INTEGER,
  "totalRows" INTEGER,
  "error" TEXT,
  "createdAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
  "startedAt" TIMESTAMP(3),
  "completedAt" TIMESTAMP(3)
);
CREATE INDEX "AdminExportJob_requestedBy_createdAt_idx" ON "AdminExportJob" ("requestedBy", "createdAt");
