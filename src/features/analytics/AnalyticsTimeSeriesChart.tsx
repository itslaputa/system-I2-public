import { Chart } from "chart.js/auto";
import { Show, createEffect, onCleanup } from "solid-js";
import type {
  AnalyticsDailyChartKind,
  AnalyticsDailyPoint,
} from "../../services/tauri/analytics";
import { activeVisualShellId } from "../visual-shell/visualShellRegistry";
import { readVisualShellChartPalette } from "../visual-shell/visualShellChartPalette";
import { buildStackedMinutesDatasets } from "./analyticsChartSeries";
import { formatHoursMinutes } from "./analyticsFormatting";

type AnalyticsTimeSeriesChartProps = {
  title: string;
  points: AnalyticsDailyPoint[];
  chartKind: AnalyticsDailyChartKind;
  valueKey: "totalMinutes" | "taskCount";
};

function formatAxisLabel(dateValue: string) {
  return `${dateValue.slice(8, 10)}.${dateValue.slice(5, 7)}`;
}

function AnalyticsTimeSeriesChart(props: AnalyticsTimeSeriesChartProps) {
  let canvasRef: HTMLCanvasElement | undefined;
  let chart: Chart | undefined;

  createEffect(() => {
    activeVisualShellId();
    const palette = readVisualShellChartPalette();
    const points = props.points;

    if (!canvasRef || points.length === 0) {
      chart?.destroy();
      chart = undefined;
      return;
    }

    const isMinutesChart = props.valueKey === "totalMinutes";
    const useStackedRootBreakdown = isMinutesChart && props.chartKind === "bar";
    const dataValues = points.map((point) =>
      isMinutesChart ? Number((point.totalMinutes / 60).toFixed(2)) : point.taskCount,
    );
    const datasets = useStackedRootBreakdown
      ? buildStackedMinutesDatasets(points)
      : [
          {
            label: props.title,
            data: dataValues,
            borderColor: palette.primary,
            backgroundColor:
              props.chartKind === "bar"
                ? palette.primaryBar
                : palette.primaryFill,
            pointBackgroundColor: palette.currentPoint,
            pointBorderColor: palette.currentPointBorder,
            pointRadius: props.chartKind === "line" && points.length <= 16 ? 2 : 0,
            pointHoverRadius: 5,
            borderWidth: props.chartKind === "line" ? 2 : 0,
            tension: 0,
            fill: props.chartKind === "line",
          },
        ];

    chart?.destroy();
    chart = new Chart(canvasRef, {
      type: props.chartKind,
      data: {
        labels: points.map((point) => formatAxisLabel(point.date)),
        datasets,
      },
      options: {
        maintainAspectRatio: false,
        animation: false,
        interaction: { mode: "index", intersect: false },
        datasets: { bar: { maxBarThickness: 25, categoryPercentage: 0.74 } },
        scales: {
          x: {
            stacked: useStackedRootBreakdown,
            ticks: {
              color: palette.label,
              maxRotation: 0,
              autoSkip: true,
              maxTicksLimit: 10,
              padding: 6,
            },
            grid: { display: false },
            border: { display: false },
          },
          y: {
            stacked: useStackedRootBreakdown,
            beginAtZero: true,
            ticks: {
              color: palette.label,
              maxTicksLimit: 5,
              precision: isMinutesChart ? undefined : 0,
              callback(value) {
                return isMinutesChart ? `${value} ч` : `${value}`;
              },
            },
            grid: {
              color: palette.grid,
              drawTicks: false,
            },
            border: { display: false },
          },
        },
        plugins: {
          legend: {
            display: useStackedRootBreakdown,
            labels: {
              color: palette.labelStrong,
              usePointStyle: true,
              boxWidth: 10,
              boxHeight: 10,
              padding: 16,
            },
          },
          tooltip: {
            callbacks: {
              label(context) {
                if (isMinutesChart) {
                  if (useStackedRootBreakdown) {
                    const categorySlice = props.points[context.dataIndex]?.categoryBreakdown.find(
                      (categoryEntry) => categoryEntry.label === context.dataset.label,
                    );
                    const categoryMinutes = categorySlice?.totalMinutes ?? 0;

                    return `${context.dataset.label}: ${formatHoursMinutes(categoryMinutes)}`;
                  }

                  const originalMinutes =
                    props.points[context.dataIndex]?.totalMinutes ?? 0;
                  return `Часы: ${formatHoursMinutes(originalMinutes)}`;
                }

                return `Записей: ${context.parsed.y}`;
              },
              footer(tooltipItems) {
                if (!useStackedRootBreakdown || tooltipItems.length === 0) {
                  return undefined;
                }

                const originalMinutes =
                  props.points[tooltipItems[0]?.dataIndex ?? 0]?.totalMinutes ?? 0;
                return `Итого за день: ${formatHoursMinutes(originalMinutes)}`;
              },
            },
          },
        },
      },
    });
  });

  onCleanup(() => chart?.destroy());

  return (
    <div class="analytics-time-chart-card">
      <div class="analytics-chart-frame is-series">
        <Show
          when={props.points.length > 0}
          fallback={<p class="analytics-empty-state">Нет данных для графика.</p>}
        >
          <canvas ref={canvasRef} role="img" aria-label={props.title} />
        </Show>
      </div>
    </div>
  );
}

export default AnalyticsTimeSeriesChart;
