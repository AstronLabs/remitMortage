CREATE TABLE "DigestEntry" (
  "id" TEXT PRIMARY KEY,
  "recipient" TEXT NOT NULL,
  "channel" TEXT NOT NULL,
  "subject" TEXT NOT NULL,
  "content" TEXT NOT NULL,
  "dueAt" TIMESTAMP(3) NOT NULL,
  "createdAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX "DigestEntry_dueAt_idx" ON "DigestEntry" ("dueAt");
CREATE INDEX "DigestEntry_recipient_channel_idx" ON "DigestEntry" ("recipient", "channel");
