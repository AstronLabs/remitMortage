import {
  DEFAULT_LANGUAGE,
  resolveApplicantLanguage,
} from "../services/languageDetection";

describe("languageDetection (#1279)", () => {
  it("auto-selects a supported browser language when no explicit preference exists", () => {
    expect(resolveApplicantLanguage("es-MX,es;q=0.9,en;q=0.8")).toBe("es");
    expect(resolveApplicantLanguage("fr-CA,fr;q=0.9")).toBe("fr");
  });

  it("falls back to the platform default for unsupported browser languages", () => {
    expect(resolveApplicantLanguage("de-DE,ja;q=0.8")).toBe(DEFAULT_LANGUAGE);
    expect(resolveApplicantLanguage(undefined)).toBe(DEFAULT_LANGUAGE);
  });

  it("always prefers an explicit applicant choice over the browser header", () => {
    expect(resolveApplicantLanguage("fr-FR,fr;q=0.9", "pt")).toBe("pt");
    expect(resolveApplicantLanguage("es-ES", "en")).toBe("en");
  });
});
