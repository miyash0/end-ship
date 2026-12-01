import { formatEndpoint, parseEndpoint } from "./endpoint";

describe("parseEndpoint / formatEndpoint", () => {
  it("splits a URL with port and path and joins it back unchanged", () => {
    const url = "https://mc.example.com:443/endship";
    const e = parseEndpoint(url);
    expect(e).toEqual({ scheme: "https", host: "mc.example.com", port: "443", path: "/endship" });
    expect(e && formatEndpoint(e)).toBe(url);
  });

  it("keeps an omitted port and an empty path", () => {
    const url = "https://mc.example.com";
    const e = parseEndpoint(url);
    expect(e).toEqual({ scheme: "https", host: "mc.example.com", port: "", path: "" });
    expect(e && formatEndpoint(e)).toBe(url);
  });

  it("handles IPv6 hosts and drops the trailing slash", () => {
    const e = parseEndpoint("http://[::1]:8080/endship/");
    expect(e).toEqual({ scheme: "http", host: "::1", port: "8080", path: "/endship" });
    expect(e && formatEndpoint(e)).toBe("http://[::1]:8080/endship");
  });

  it("rejects what is not an http(s) endpoint", () => {
    for (const s of [
      "mc.example.com",
      "ftp://x",
      "https://",
      "https://:443",
      "https://h:abc",
      "https://h:70000",
      "http://[host:8080]",
      "http://[[::1]]",
    ]) {
      expect(parseEndpoint(s), s).toBeNull();
    }
  });

  it("trims surrounding whitespace", () => {
    expect(parseEndpoint("  http://h:80  ")).toEqual({
      scheme: "http",
      host: "h",
      port: "80",
      path: "",
    });
  });
});
