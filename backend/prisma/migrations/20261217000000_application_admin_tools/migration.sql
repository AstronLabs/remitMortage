ALTER TABLE "LoanApplication" ADD COLUMN "acquisitionChannel" TEXT;
CREATE FUNCTION prevent_channel_change() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  IF NEW."acquisitionChannel" IS DISTINCT FROM OLD."acquisitionChannel" THEN
    RAISE EXCEPTION 'Acquisition channel is immutable';
  END IF;
  RETURN NEW;
END;
$$;
CREATE TRIGGER immutable_channel BEFORE UPDATE OF "acquisitionChannel" ON "LoanApplication"
FOR EACH ROW EXECUTE FUNCTION prevent_channel_change();

ALTER TABLE "WebhookSubscription" ADD COLUMN "lastTestAt" TIMESTAMP(3);
CREATE TABLE "LoanReference" (
  id TEXT PRIMARY KEY,
  "loanId" TEXT NOT NULL REFERENCES "LoanApplication"(id) ON DELETE CASCADE ON UPDATE CASCADE,
  "encryptedContact" TEXT NOT NULL,
  outcome TEXT NOT NULL DEFAULT 'pending' CHECK (outcome IN ('pending','verified','unverified','unreachable'))
);
CREATE INDEX "LoanReference_loanId_idx" ON "LoanReference"("loanId");
CREATE TABLE "AdminRole" (name TEXT PRIMARY KEY, permissions TEXT[] NOT NULL);
CREATE TABLE "AdminAssignment" (
  wallet TEXT PRIMARY KEY,
  "roleName" TEXT NOT NULL REFERENCES "AdminRole"(name) ON DELETE RESTRICT ON UPDATE CASCADE
);
ALTER TABLE "ApplicationProgress" ADD COLUMN "acquisitionChannel" TEXT;
CREATE TRIGGER immutable_channel BEFORE UPDATE OF "acquisitionChannel" ON "ApplicationProgress"
FOR EACH ROW EXECUTE FUNCTION prevent_channel_change();
