import { describe, expect, it } from "vitest";
import {
  buildCustomThemesStatusMessage,
  buildCustomVisualShellSwatchStyle,
  buildVisualShellStatusMessage,
  getVisualShellBaseLabel,
  getVisualShellLabel,
  isVisualShellActive,
} from "../../../src/features/settings/visualShellSettingsModel";
import type { CustomVisualShellDefinition } from "../../../src/features/visual-shell/visualShellRegistry";

describe("visual shell settings model", () => {
  it("returns labels for registered shells and falls back to System", () => {
    expect(getVisualShellLabel("obsidian")).toBe("Obsidian");
    expect(getVisualShellLabel("pixel-pastel")).toBe("Pixel Pastel");
    expect(getVisualShellLabel("pixel-dark")).toBe("Pixel Dark");
    expect(getVisualShellLabel("missing")).toBe("System");
  });

  it("builds a reader-facing status message after selection", () => {
    expect(buildVisualShellStatusMessage("media-sample")).toBe(
      "Media sample theme selected.",
    );
    expect(buildVisualShellStatusMessage("pixel-pastel")).toBe(
      "Pixel Pastel theme selected.",
    );
    expect(buildVisualShellStatusMessage("pixel-dark")).toBe(
      "Pixel Dark theme selected.",
    );
    expect(buildVisualShellStatusMessage("missing")).toBe(
      "System theme selected.",
    );
  });

  it("marks only the active shell as active", () => {
    expect(isVisualShellActive("obsidian", "obsidian")).toBe(true);
    expect(isVisualShellActive("system", "obsidian")).toBe(false);
  });

  it("returns labels for custom theme bases", () => {
    expect(getVisualShellBaseLabel("pixel-dark")).toBe("Pixel Dark");
    expect(getVisualShellBaseLabel("missing")).toBe("System");
  });

  it("builds the custom themes loading and error model", () => {
    expect(
      buildCustomThemesStatusMessage({
        errorCount: 0,
        fatalError: null,
        isLoading: true,
        themeCount: 0,
      }),
    ).toBe("Loading custom themes.");
    expect(
      buildCustomThemesStatusMessage({
        errorCount: 0,
        fatalError: "scan failed",
        isLoading: false,
        themeCount: 1,
      }),
    ).toBe("Custom themes unavailable: scan failed");
    expect(
      buildCustomThemesStatusMessage({
        errorCount: 2,
        fatalError: null,
        isLoading: false,
        themeCount: 3,
      }),
    ).toBe("3 custom themes loaded; 2 validation errors.");
  });

  it("builds custom swatches from token variables with base fallback", () => {
    const shell: CustomVisualShellDefinition = {
      id: "custom:rose-terminal",
      customId: "rose-terminal",
      label: "Rose Terminal",
      author: null,
      description: null,
      baseShellId: "pixel-dark",
      source: "custom",
      tokenVariables: {
        "--shell-accent": "#F078B8",
        "--shell-surface": "#211C31",
      },
    };

    expect(buildCustomVisualShellSwatchStyle(shell)).toMatchObject({
      "--visual-shell-swatch-accent": "#F078B8",
      "--visual-shell-swatch-surface": "#211C31",
      "--visual-shell-swatch-page": "#151321",
    });
  });
});
