import { expect, it } from "vitest";
import { clientConfig } from "../../../src/services/tauri/mcp";

it("keeps the executable path intact and requires explicit write access", () => {
  const info = {
    name: "system-i2",
    command: '/Папка с "кавычками"/System-I2.app/Contents/MacOS/system-i2',
    runtimeId: "example",
  };
  const entry = (config: string) => JSON.parse(config).mcpServers[info.name];
  expect(entry(clientConfig(info, false))).toEqual({ command: info.command, args: ["--mcp"] });
  expect(entry(clientConfig({ ...info, configOverride: "/dev test/config.json" }, true))).toEqual({
    command: info.command,
    args: ["--mcp", "--allow-write"],
    env: { SYSTEM_I2_DEV_CONFIG_PATH: "/dev test/config.json" },
  });
});
