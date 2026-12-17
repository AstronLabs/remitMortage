CREATE TABLE "ApplicantNote" (
  "id" TEXT PRIMARY KEY,
  "applicantId" TEXT NOT NULL REFERENCES "Applicant"("id") ON DELETE CASCADE ON UPDATE CASCADE,
  "author" TEXT NOT NULL,
  "body" TEXT NOT NULL,
  "createdAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX "ApplicantNote_applicantId_createdAt_idx" ON "ApplicantNote" ("applicantId", "createdAt");
