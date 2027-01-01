export type VisualShellChartPalette = {
  label: string;
  labelStrong: string;
  grid: string;
  primary: string;
  primaryFill: string;
  trendFill: string;
  primaryBar: string;
  currentPoint: string;
  currentPointBorder: string;
};

const FALLBACK_CHART_PALETTE: VisualShellChartPalette = {
  label: "#9eb8b2",
  labelStrong: "#d9e5e2",
  grid: "rgba(236, 244, 241, 0.08)",
  primary: "#6fe1d1",
  primaryFill: "rgba(15, 123, 108, 0.16)",
  trendFill: "rgba(111, 225, 209, 0.18)",
  primaryBar: "rgba(15, 123, 108, 0.52)",
  currentPoint: "#ecf4f1",
  currentPointBorder: "#0f7b6c",
};

const VARIABLE_MAP = {
  label: "--shell-chart-label",
  labelStrong: "--shell-chart-label-strong",
  grid: "--shell-chart-grid",
  primary: "--shell-chart-primary",
  primaryFill: "--shell-chart-primary-fill",
  trendFill: "--shell-chart-trend-fill",
  primaryBar: "--shell-chart-primary-bar",
  currentPoint: "--shell-chart-current-point",
  currentPointBorder: "--shell-chart-current-point-border",
} satisfies Record<keyof VisualShellChartPalette, string>;

export function parseVisualShellChartPalette(
  getVariable: (name: string) => string | null | undefined,
): VisualShellChartPalette {
  return Object.fromEntries(
    Object.entries(VARIABLE_MAP).map(([paletteKey, variableName]) => {
      const value = getVariable(variableName)?.trim();
      const fallback =
        FALLBACK_CHART_PALETTE[paletteKey as keyof VisualShellChartPalette];

      return [paletteKey, value || fallback];
    }),
  ) as VisualShellChartPalette;
}

export function readVisualShellChartPalette(): VisualShellChartPalette {
  if (typeof document === "undefined" || typeof getComputedStyle === "undefined") {
    return parseVisualShellChartPalette(() => null);
  }

  const rootStyle = getComputedStyle(document.documentElement);

  return parseVisualShellChartPalette((name) => rootStyle.getPropertyValue(name));
}
