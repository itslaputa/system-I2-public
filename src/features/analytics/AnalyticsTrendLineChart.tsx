import { Chart } from "chart.js/auto";
import { Show, createEffect, onCleanup } from "solid-js";
import type { AnalyticsTrendSeries } from "../../services/tauri/analytics";
import { activeVisualShellId } from "../visual-shell/visualShellRegistry";
import { readVisualShellChartPalette } from "../visual-shell/visualShellChartPalette";
import { buildTrendLineDataset, formatTrendAxisLabel } from "./analyticsTrendSeries";
import { formatHoursMinutes, formatRangeDate } from "./analyticsFormatting";

type AnalyticsTrendLineChartProps = {
  title: string;
  series: AnalyticsTrendSeries;
};

function AnalyticsTrendLineChart(props: AnalyticsTrendLineChartProps) {
  let canvasRef: HTMLCanvasElement | undefined;
  let chart: Chart | undefined;

  createEffect(() => {
    activeVisualShellId();
    const palette = readVisualShellChartPalette();

    if (!canvasRef || props.series.points.length === 0) {
      chart?.destroy();
      chart = undefined;
      return;
    }

    const dataset = buildTrendLineDataset(props.series, palette);
    const hasZeroValues = dataset.data.some((value) => value === 0);

    chart?.destroy();
    chart = new Chart(canvasRef, {
      type: "line",
      data: {
        labels: props.series.points.map((point) => formatTrendAxisLabel(point)),
        datasets: [
          {
            ...dataset,
            borderWidth: 2,
            tension: 0,
            fill: true,
            clip: false,
            pointBorderColor: dataset.borderColor,
            pointBorderWidth: 2,
            pointHoverRadius: 7,
          },
        ],
      },
      options: {
        maintainAspectRatio: false,
        animation: false,
        layout: {
          padding: {
            bottom: hasZeroValues ? 14 : 6,
          },
        },
        scales: {
          x: {
            ticks: {
              color: palette.label,
              maxRotation: 0,
              minRotation: 0,
              autoSkip: true,
              maxTicksLimit: 6,
              padding: 10,
              font: { size: 11 },
            },
            grid: { display: false },
            border: { display: false },
          },
          y: {
            beginAtZero: true,
            grace: "12%",
            ticks: { color: palette.label, maxTicksLimit: 4, callback: (value) => `${value} ч` },
            grid: { color: palette.grid, drawTicks: false },
            border: { display: false },
          },
        },
        plugins: {
          legend: { display: false },
          tooltip: {
            callbacks: {
              title(items) {
                return items[0]?.label ?? "";
              },
              label(context) {
                const point = props.series.points[context.dataIndex];
                return `${props.series.label}: ${formatHoursMinutes(point?.totalMinutes ?? 0)}`;
              },
              afterLabel(context) {
                const point = props.series.points[context.dataIndex];
                if (!point) {
                  return undefined;
                }
                return `${formatRangeDate(point.startDate)} - ${formatRangeDate(point.endDate)}`;
              },
            },
          },
        },
      },
    });
  });

  onCleanup(() => chart?.destroy());

  return (
    <div class="analytics-trend-card">
      <div class="analytics-mini-heading">
        <p>{props.title}</p>
      </div>
      <div class="analytics-chart-frame is-series is-trend">
        <Show
          when={props.series.points.length > 0}
          fallback={<p class="analytics-empty-state">Нет данных для графика.</p>}
        >
          <canvas ref={canvasRef} role="img" aria-label={props.title} />
        </Show>
      </div>
    </div>
  );
}

export default AnalyticsTrendLineChart;
