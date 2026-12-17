/**
 * @jest-environment node
 */
import { GET, POST } from "../src/app/api/user/settings/route";

function postRequest(body: unknown): any {
  return new Request("http://localhost/api/user/settings", {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify(body),
  });
}

function getRequest(address: string): any {
  return new Request(`http://localhost/api/user/settings?address=${encodeURIComponent(address)}`);
}

describe("GET/POST /api/user/settings — locale persistence (#1206)", () => {
  it("defaults to en for a brand-new user", async () => {
    const res = await GET(getRequest("brand-new-locale-user") as any);
    const body = await res.json();
    expect(body.settings.locale).toBe("en");
  });

  it("persists chosen locale and preserves other settings on partial update", async () => {
    const address = "locale-persistence-user";
    await POST(postRequest({ address, textSize: "large", locale: "fr" }) as any);

    const res1 = await GET(getRequest(address) as any);
    const body1 = await res1.json();
    expect(body1.settings.locale).toBe("fr");
    expect(body1.settings.textSize).toBe("large");

    // Partial locale update preserves textSize
    await POST(postRequest({ address, locale: "es" }) as any);
    const res2 = await GET(getRequest(address) as any);
    const body2 = await res2.json();
    expect(body2.settings.locale).toBe("es");
    expect(body2.settings.textSize).toBe("large");
  });

  it("rejects an unsupported locale with 400", async () => {
    const res = await POST(postRequest({ address: "bad-locale-user", locale: "xx" }) as any);
    expect(res.status).toBe(400);
    const body = await res.json();
    expect(body.error).toBe("invalid_locale");
    expect(body.field).toBe("locale");
  });
});
