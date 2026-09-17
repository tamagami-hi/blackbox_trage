import { describe, expect, it } from "vitest";
import {
  ADDRESS_VARIABLE,
  apiProxy,
  backendAddress,
  parseEnvFile,
  proxyTargetHost,
} from "../dev-proxy";

describe("reading the engine address from the env file", () => {
  it("takes the address from the one file the rest of the stack reads", () => {
    expect(backendAddress(`${ADDRESS_VARIABLE}=127.0.0.1:8081\n`)).toBe(
      "127.0.0.1:8081",
    );
  });

  it("expands a referenced variable the way compose does", () => {
    const text = [
      "BLACKBOX_HTTP_PORT=8081",
      `${ADDRESS_VARIABLE}=0.0.0.0:\${BLACKBOX_HTTP_PORT}`,
    ].join("\n");

    expect(backendAddress(text)).toBe("0.0.0.0:8081");
  });

  it("refuses an unresolved reference rather than proxying to a literal", () => {
    expect(() =>
      backendAddress(`${ADDRESS_VARIABLE}=0.0.0.0:\${MISSING_PORT}\n`),
    ).toThrow(/unresolved reference/);
  });

  it("refuses a missing or empty address rather than defaulting a port", () => {
    expect(() => backendAddress("# nothing here\n")).toThrow(ADDRESS_VARIABLE);
    expect(() => backendAddress(`${ADDRESS_VARIABLE}=\n`)).toThrow(
      ADDRESS_VARIABLE,
    );
  });

  it("ignores comments and blank lines and strips quotes", () => {
    const values = parseEnvFile(
      ['# a comment', "", 'QUOTED="value"', "SINGLE='other'", "BARE=plain"].join(
        "\n",
      ),
    );

    expect(values.get("QUOTED")).toBe("value");
    expect(values.get("SINGLE")).toBe("other");
    expect(values.get("BARE")).toBe("plain");
    expect(values.has("# a comment")).toBe(false);
  });
});

describe("turning a listen address into a proxy target", () => {
  it("rewrites a wildcard bind to loopback because nothing can connect to a wildcard", () => {
    expect(proxyTargetHost("0.0.0.0:8081")).toBe("127.0.0.1:8081");
    expect(proxyTargetHost("[::]:8081")).toBe("127.0.0.1:8081");
  });

  it("leaves a concrete host alone", () => {
    expect(proxyTargetHost("127.0.0.1:8081")).toBe("127.0.0.1:8081");
    expect(proxyTargetHost("10.0.0.4:9000")).toBe("10.0.0.4:9000");
  });

  it("refuses an address with no port", () => {
    expect(() => proxyTargetHost("127.0.0.1")).toThrow(ADDRESS_VARIABLE);
  });

  it("proxies exactly the three routes the engine owns", () => {
    const proxy = apiProxy("0.0.0.0:8081");

    expect(Object.keys(proxy).sort()).toEqual(["/api", "/health", "/ready"]);
    for (const target of Object.values(proxy)) {
      expect(target.target).toBe("http://127.0.0.1:8081");
      expect(target.changeOrigin).toBe(true);
    }
  });
});
