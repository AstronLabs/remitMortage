import {
  clearApplicantExportJobs,
  createApplicantExportJob,
  getApplicantExportJob,
} from "../services/applicantDataExport.js";

describe("Applicant self-service data export", () => {
  beforeEach(() => {
    clearApplicantExportJobs();
  });

  it("includes applicant-submitted data and strips internal staff notes", () => {
    const job = createApplicantExportJob("applicant-1", "applicant-1", {
      applicantId: "applicant-1",
      fullName: "Ada Lovelace",
      email: "ada@example.com",
      internalNotes: "Do not expose",
      staffNotes: "Internal risk flag",
      applications: [
        {
          id: "app-1",
          amount: "50000",
          reviewerNotes: "Secret review note",
        },
      ],
    });

    const downloaded = getApplicantExportJob("applicant-1", job.jobId);
    expect(downloaded?.payload.fullName).toBe("Ada Lovelace");
    expect(downloaded?.payload.internalNotes).toBeUndefined();
    expect(downloaded?.payload.staffNotes).toBeUndefined();
    expect(
      (downloaded?.payload.applications as Array<Record<string, unknown>>)[0]
        .reviewerNotes,
    ).toBeUndefined();
  });

  it("rejects requests and downloads for another applicant's export", () => {
    expect(() =>
      createApplicantExportJob("applicant-2", "applicant-1", {
        applicantId: "applicant-1",
      }),
    ).toThrow(/Forbidden/);

    const job = createApplicantExportJob("applicant-1", "applicant-1", {
      applicantId: "applicant-1",
    });

    expect(() => getApplicantExportJob("applicant-2", job.jobId)).toThrow(
      /Forbidden/,
    );
  });
});
