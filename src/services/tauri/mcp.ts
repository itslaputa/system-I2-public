import { invoke } from "@tauri-apps/api/core";

export type McpConnection = {
  command: string;
  name: string;
  runtimeId: string;
  configOverride?: string;
};

export function loadMcpConnection() {
  return invoke<McpConnection>("mcp_connection_info");
}

export function clientConfig(info: McpConnection, writable: boolean) {
  return JSON.stringify({
    mcpServers: {
      [info.name]: {
        command: info.command,
        args: writable ? ["--mcp", "--allow-write"] : ["--mcp"],
        ...(info.configOverride ? { env: { SYSTEM_I2_DEV_CONFIG_PATH: info.configOverride } } : {}),
      },
    },
  }, null, 2);
}
