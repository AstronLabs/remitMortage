import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { storeEncryptedDocument, updateDocumentReview, listApplicantDocuments } from "../services/kycStorage.js";

test("consecutive rejections require staff review until acceptance", async () => {
  const dir = await mkdtemp(join(tmpdir(), "kyc-test-"));
  process.env.KYC_STORAGE_DIR = dir;
  process.env.KYC_RESUBMISSION_CAP = "2";
  const upload = (address = "alice", type = "identity") =>
    storeEncryptedDocument(address, type, "doc", "application/pdf",
      {} as Parameters<typeof storeEncryptedDocument>[4]);
  try {
    for (let i = 0; i < 2; i++) {
      const doc = await upload();
      expect(doc.status).toBe("Uploaded");
      await updateDocumentReview(doc.documentId, "Rejected");
    }
    expect((await upload("bob")).status).toBe("Uploaded");
    expect((await upload("alice", "income")).status).toBe("Uploaded");
    const doc = await upload();
    expect(doc.status).toBe("Under Review");
    expect((await listApplicantDocuments("alice")).find(d => d.documentId === doc.documentId)
      ?.reviewMessage).toMatch(/moved to manual review/);
    await expect(updateDocumentReview(doc.documentId, "Rejected")).rejects.toThrow("Staff review");
    expect((await upload()).status).toBe("Under Review");
    await updateDocumentReview(doc.documentId, "Accepted", undefined, "staff");
    expect((await upload()).status).toBe("Uploaded");
  } finally {
    await rm(dir, { recursive: true });
  }
});
