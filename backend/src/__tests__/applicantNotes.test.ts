import express from "express";
import request from "supertest";
import { applicantNotesRouter } from "../routes/applicantNotes.js";
import { borrowerRouter } from "../routes/borrower.js";
import { getApplicant } from "../services/db.js";

jest.mock("../middleware/auth.js", () => ({
  requireAdmin: (req: any, res: any, next: () => void) => {
    if (req.headers.authorization !== "staff") return res.sendStatus(403);
    req.user = { walletAddress: "reviewer" };
    req.adminAuth = { via: "session" };
    next();
  },
}));
jest.mock("../security/requireResourceOwnership.js", () => ({ requireBorrowerAddressOwnership: () => true }));
jest.mock("../middleware/validate.js", () => ({ validateBorrowerParams: (_: unknown, __: unknown, next: () => void) => next() }));
jest.mock("../services/db.js", () => {
  const rows: unknown[] = [];
  return {
    getApplicant: jest.fn(), getBorrowerStatus: async () => null,
    prisma: { applicantNote: {
      create: async ({ data }: { data: object }) => {
        const row = { ...data, createdAt: new Date() };
        rows.push(row);
        return row;
      },
      findMany: async () => rows,
    } },
  };
});

const app = express();
app.use(express.json());
app.use("/admin", applicantNotesRouter);
app.use("/borrower", borrowerRouter);

test("notes are staff-only and authorship comes from the session", async () => {
  const path = "/admin/a/notes";
  await request(app).get(path).expect(403);
  await request(app).post(path).send({ body: "private" }).expect(403);
  const saved = await request(app).post(path).set("Authorization", "staff")
    .send({ body: "private", author: "spoof" }).expect(201);
  expect(saved.body).toMatchObject({ author: "reviewer", body: "private", applicantId: "a" });
  expect(Date.parse(saved.body.createdAt)).toBeGreaterThan(0);
  const read = await request(app).get(path).set("Authorization", "staff").expect(200);
  expect(read.body).toEqual([saved.body]);
});

test.each([false, true])("borrower status excludes notes with populated records=%s", async populated => {
  const record = { internalNotes: [{ body: "private" }] };
  (getApplicant as jest.Mock).mockResolvedValue({
    ...record, loanApplications: populated ? [record] : [], verificationResults: populated ? [record] : [],
  });
  const result = await request(app).get("/borrower/a/status").expect(200);
  expect(result.text).not.toMatch(/internalNotes|private/);
});
