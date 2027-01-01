# System-I2 Public

Read README.md before working on this standalone repository. Use only synthetic fixtures in temporary directories. Do not edit installed applications, personal profiles or live user data. The debug override SYSTEM_I2_DEV_CONFIG_PATH must point to a separate test configuration. Never include a real runtime, backup archive, credentials or personal logs in commits.

Keep SQLite migration and restore checks in src-tauri/src/runtime/recovery.rs. Use the same fixed-point arithmetic and date ordering for numeric previews and saved results. Preserve participant deduplication for analytics. Update the public MCP reference if the protocol changes. Run the relevant checks in README.md, including scripts/check_mcp.py when changing runtime or MCP behavior.
