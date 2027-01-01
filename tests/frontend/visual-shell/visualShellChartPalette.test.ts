import { describe, expect, it } from "vitest";
import {
  parseVisualShellChartPalette,
  readVisualShellChartPalette,
} from "../../../src/features/visual-shell/visualShellChartPalette";

describe("visual shell chart palette", () => {
  it("parses CSS variables into a typed palette", () => {
    const variables = new Map([
      ["--shell-chart-label", " #705c79 "],
      ["--shell-chart-label-strong", "#35243f"],
      ["--shell-chart-grid", "rgba(94, 65, 109, 0.18)"],
      ["--shell-chart-primary", "#ed78b4"],
      ["--shell-chart-primary-fill", "rgba(237, 120, 180, 0.22)"],
      ["--shell-chart-trend-fill", "rgba(237, 120, 180, 0.24)"],
      ["--shell-chart-primary-bar", "rgba(237, 120, 180, 0.66)"],
      ["--shell-chart-current-point", "#fff9fd"],
      ["--shell-chart-current-point-border", "#5e416d"],
    ]);

    expect(parseVisualShellChartPalette((name) => variables.get(name))).toEqual({
      label: "#705c79",
      labelStrong: "#35243f",
      grid: "rgba(94, 65, 109, 0.18)",
      primary: "#ed78b4",
      primaryFill: "rgba(237, 120, 180, 0.22)",
      trendFill: "rgba(237, 120, 180, 0.24)",
      primaryBar: "rgba(237, 120, 180, 0.66)",
      currentPoint: "#fff9fd",
      currentPointBorder: "#5e416d",
    });
  });

  it("uses stable fallbacks when CSS variables are missing or blank", () => {
    expect(parseVisualShellChartPalette(() => "")).toEqual({
      label: "#9eb8b2",
      labelStrong: "#d9e5e2",
      grid: "rgba(236, 244, 241, 0.08)",
      primary: "#6fe1d1",
      primaryFill: "rgba(15, 123, 108, 0.16)",
      trendFill: "rgba(111, 225, 209, 0.18)",
      primaryBar: "rgba(15, 123, 108, 0.52)",
      currentPoint: "#ecf4f1",
      currentPointBorder: "#0f7b6c",
    });
  });

  it("can be read in a non-DOM test environment", () => {
    expect(readVisualShellChartPalette().primary).toBe("#6fe1d1");
  });
});
