import {
  VISUAL_SHELLS,
  getSelectableVisualShells,
  type BuiltInVisualShellId,
  type CustomVisualShellDefinition,
  type SelectableVisualShellDefinition,
} from "../visual-shell/visualShellRegistry";

type SwatchTokens = {
  accent: string;
  accentStrong: string;
  border: string;
  page: string;
  surface: string;
};

const BASE_SWATCH_TOKENS: Record<
  Exclude<BuiltInVisualShellId, "media-sample">,
  SwatchTokens
> = {
  system: {
    page: "#f3f7f4",
    surface: "#ffffff",
    accent: "#0f7b6c",
    accentStrong: "#195a83",
    border: "#d5dfdc",
  },
  obsidian: {
    page: "#071011",
    surface: "#0e1d1e",
    accent: "#7ee4d2",
    accentStrong: "#8fb8ff",
    border: "#315a58",
  },
  "pixel-pastel": {
    page: "#fff9fd",
    surface: "#f8eef8",
    accent: "#ed78b4",
    accentStrong: "#69cbdc",
    border: "#5e416d",
  },
  "pixel-dark": {
    page: "#151321",
    surface: "#2d2640",
    accent: "#f078b8",
    accentStrong: "#65d2df",
    border: "#9d7eb0",
  },
};

export function getVisualShellLabel(
  shellId: string,
  shells: SelectableVisualShellDefinition[] = getSelectableVisualShells(),
) {
  return shells.find((shell) => shell.id === shellId)?.label ?? "System";
}

export function getVisualShellBaseLabel(baseShellId: string) {
  return VISUAL_SHELLS.find((shell) => shell.id === baseShellId)?.label ?? "System";
}

export function buildVisualShellStatusMessage(
  shellId: string,
  shells: SelectableVisualShellDefinition[] = getSelectableVisualShells(),
) {
  return `${getVisualShellLabel(shellId, shells)} theme selected.`;
}

export function isVisualShellActive(activeShellId: string, shellId: string) {
  return activeShellId === shellId;
}

export function buildCustomThemesStatusMessage(input: {
  errorCount: number;
  fatalError: string | null;
  isLoading: boolean;
  themeCount: number;
}) {
  if (input.isLoading) {
    return "Loading custom themes.";
  }

  if (input.fatalError) {
    return `Custom themes unavailable: ${input.fatalError}`;
  }

  if (input.themeCount === 0 && input.errorCount === 0) {
    return "No custom themes loaded.";
  }

  return `${input.themeCount} custom themes loaded; ${input.errorCount} validation errors.`;
}

export function buildCustomVisualShellSwatchStyle(
  shell: CustomVisualShellDefinition,
) {
  const baseTokens = BASE_SWATCH_TOKENS[shell.baseShellId];
  const variables = shell.tokenVariables;

  return {
    "--visual-shell-swatch-page":
      variables["--shell-page-background"] ?? baseTokens.page,
    "--visual-shell-swatch-surface":
      variables["--shell-surface"] ?? baseTokens.surface,
    "--visual-shell-swatch-accent":
      variables["--shell-accent"] ?? baseTokens.accent,
    "--visual-shell-swatch-accent-strong":
      variables["--shell-accent-strong"] ?? baseTokens.accentStrong,
    "--visual-shell-swatch-border":
      variables["--shell-border-strong"] ?? baseTokens.border,
  } as Record<string, string>;
}
