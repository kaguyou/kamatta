import { fetchHealth } from "./health";

describe("fetchHealth", () => {
  it("200 なら JSON を返す", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => new Response(JSON.stringify({ status: "ok", service: "kamatta-backend" }))),
    );
    await expect(fetchHealth()).resolves.toEqual({ status: "ok", service: "kamatta-backend" });
  });

  it("200 以外なら例外", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => new Response("", { status: 503 })),
    );
    await expect(fetchHealth()).rejects.toThrow("HTTP 503");
  });
});
