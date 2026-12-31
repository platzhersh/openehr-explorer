import { describe, expect, it } from "vitest";
import { claudeCodeCommand, isValidMcpPort, mcpUrl, urlClientJson } from "./mcpConfig";

describe("mcpConfig", () => {
  it("builds a loopback URL", () => {
    expect(mcpUrl(7399)).toBe("http://127.0.0.1:7399/mcp");
  });

  it("builds the Claude Code command with the token header", () => {
    expect(claudeCodeCommand(7399, "oehr_abc")).toBe(
      'claude mcp add --transport http openehr-explorer http://127.0.0.1:7399/mcp --header "Authorization: Bearer oehr_abc"',
    );
  });

  it("builds url-client JSON", () => {
    expect(JSON.parse(urlClientJson(8000, "t"))).toEqual({
      mcpServers: {
        "openehr-explorer": {
          url: "http://127.0.0.1:8000/mcp",
          headers: { Authorization: "Bearer t" },
        },
      },
    });
  });

  it("accepts only unprivileged ports", () => {
    expect(isValidMcpPort(7399)).toBe(true);
    expect(isValidMcpPort(80)).toBe(false);
    expect(isValidMcpPort(70000)).toBe(false);
    expect(isValidMcpPort(7399.5)).toBe(false);
    expect(isValidMcpPort("7399")).toBe(false);
  });
});
