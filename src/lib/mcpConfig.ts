/** Client configuration snippets for the local MCP server (OEH-189). */

export const MCP_SERVER_NAME = "openehr-explorer";
export const DEFAULT_MCP_PORT = 7399;

export function mcpUrl(port: number): string {
  return `http://127.0.0.1:${port}/mcp`;
}

/** `claude mcp add …` command for Claude Code. */
export function claudeCodeCommand(port: number, token: string): string {
  return `claude mcp add --transport http ${MCP_SERVER_NAME} ${mcpUrl(port)} --header "Authorization: Bearer ${token}"`;
}

/** `mcpServers` JSON for clients that take a `url` and `headers` (e.g. Cursor). */
export function urlClientJson(port: number, token: string): string {
  return JSON.stringify(
    {
      mcpServers: {
        [MCP_SERVER_NAME]: {
          url: mcpUrl(port),
          headers: { Authorization: `Bearer ${token}` },
        },
      },
    },
    null,
    2,
  );
}

/** Valid, unprivileged TCP port (1024–65535). */
export function isValidMcpPort(port: unknown): port is number {
  return typeof port === "number" && Number.isInteger(port) && port >= 1024 && port <= 65535;
}
