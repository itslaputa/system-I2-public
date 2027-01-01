import { For, Show, batch, createMemo, createResource, createSignal, onCleanup, onMount } from "solid-js";
import {
  loadAnalyticsDashboard,
  type AnalyticsCommentedTaskItem,
  type AnalyticsDailyChartKind,
  type AnalyticsProjectCategoryBreakdownItem,
  type AnalyticsProjectSummaryItem,
} from "../../services/tauri/analytics";
import AnalyticsCategoryTreeBlock from "./AnalyticsCategoryTreeBlock";
import AnalyticsCategoryShare from "./AnalyticsCategoryShare";
import AnalyticsInlineNote from "./AnalyticsInlineNote";
import AnalyticsDayExplorer from "./AnalyticsDayExplorer";
import AnalyticsPersonTimePanel from "./AnalyticsPersonTimePanel";
import AnalyticsRelationshipPanel from "./AnalyticsRelationshipPanel";
import AnalyticsTrendComparisonBlock from "./AnalyticsTrendComparisonBlock";
import AnalyticsTimeSeriesChart from "./AnalyticsTimeSeriesChart";
import AnalyticsTimeBreakdown from "./AnalyticsTimeBreakdown";
import {
  ANALYTICS_PRESETS,
  getPresetRange,
  type AnalyticsPresetKey,
} from "./analyticsPresets";
import {
  formatHoursMinutes,
  formatProjectPeriodLabel,
  formatRangeDate,
} from "./analyticsFormatting";
import {
  filterAndSortProjectSummaries,
  getProjectCategoryComments,
  groupProjectActivityComments,
  type AnalyticsProjectSortMode,
  type AnalyticsProjectStatusFilter,
} from "./analyticsProjectActivity";
import "./analyticsDashboard.css";

const PROJECT_STATUS_FILTERS: ReadonlyArray<{
  id: AnalyticsProjectStatusFilter;
  label: string;
}> = [
  { id: "all", label: "Все" },
  { id: "active", label: "Активные" },
  { id: "done", label: "Закрытые" },
  { id: "finished", label: "Завершены в период" },
];

const CURRENT_PRESETS = ANALYTICS_PRESETS.filter((preset) => !preset.key.startsWith("last-full-"));
const PREVIOUS_PRESETS = ANALYTICS_PRESETS.filter((preset) => preset.key.startsWith("last-full-"));

const PROJECT_SORT_OPTIONS: ReadonlyArray<{
  id: AnalyticsProjectSortMode;
  label: string;
}> = [
  { id: "time-desc", label: "По времени" },
  { id: "tasks-desc", label: "По задачам" },
  { id: "recent", label: "По последней дате" },
];

type AnalyticsProjectCategoryActivityProps = {
  project: AnalyticsProjectSummaryItem;
  category: AnalyticsProjectCategoryBreakdownItem;
  projectCommentsByLabel: Map<string, AnalyticsCommentedTaskItem[]>;
};

function AnalyticsProjectCategoryActivity(
  props: AnalyticsProjectCategoryActivityProps,
) {
  const categoryComments = createMemo(() =>
    getProjectCategoryComments(
      props.projectCommentsByLabel,
      props.project.label,
      props.category.categoryId,
    ),
  );

  return (
    <div class="analytics-project-category-entry">
      <div class="analytics-project-category-row">
        <span>{props.category.label}</span>
        <span>
          {props.category.taskCount} таск ·{" "}
          {formatHoursMinutes(props.category.totalMinutes)}
        </span>
      </div>

      <Show when={categoryComments().length > 0}>
        <div class="analytics-project-category-notes">
          <For each={categoryComments()}>
            {(comment) => <AnalyticsInlineNote comment={comment} />}
          </For>
        </div>
      </Show>
    </div>
  );
}

function AnalyticsDashboard() {
  const initialRange = getPresetRange("this-week");
  const [startDate, setStartDate] = createSignal(initialRange.startDate);
  const [endDate, setEndDate] = createSignal(initialRange.endDate);
  const [activePreset, setActivePreset] =
    createSignal<AnalyticsPresetKey | null>("this-week");
  const [projectSearchQuery, setProjectSearchQuery] = createSignal("");
  const [projectStatusFilter, setProjectStatusFilter] =
    createSignal<AnalyticsProjectStatusFilter>("all");
  const [projectSortMode, setProjectSortMode] =
    createSignal<AnalyticsProjectSortMode>("time-desc");
  const [selectedDayDate, setSelectedDayDate] = createSignal<string | null>(null);
  const [dailyMetric, setDailyMetric] = createSignal<"totalMinutes" | "taskCount">("totalMinutes");

  const hasInvalidRange = createMemo(() => startDate() > endDate());
  const analyticsRequest = createMemo(() => {
    if (hasInvalidRange()) {
      return null;
    }

    return {
      startDate: startDate(),
      endDate: endDate(),
    };
  });
  const [dashboardData, { refetch }] = createResource(analyticsRequest, loadAnalyticsDashboard);
  onMount(() => {
    const refresh = () => { if (analyticsRequest()) void refetch(); };
    window.addEventListener("focus", refresh);
    onCleanup(() => window.removeEventListener("focus", refresh));
  });

  const totalMinutes = createMemo(() => dashboardData()?.totalMinutes ?? 0);
  const totalHoursMinutes = createMemo(() => formatHoursMinutes(totalMinutes()));
  const chartKind = createMemo<AnalyticsDailyChartKind>(
    () => dashboardData()?.dailyChartKind ?? "bar",
  );
  const dayCount = createMemo(() => dashboardData()?.dailySeries.length ?? 0);
  const taskCount = createMemo(() =>
    (dashboardData()?.dailySeries ?? []).reduce((sum, point) => sum + point.taskCount, 0),
  );
  const averageMinutesPerDay = createMemo(() => {
    if (dayCount() === 0) {
      return 0;
    }
    return Math.round(totalMinutes() / dayCount());
  });
  const projectCount = createMemo(() => dashboardData()?.projectSummaries.length ?? 0);
  const projectCommentGroups = createMemo(() =>
    groupProjectActivityComments(dashboardData()?.commentedTasks ?? []),
  );
  const visibleProjectSummaries = createMemo(() =>
    filterAndSortProjectSummaries(dashboardData()?.projectSummaries ?? [], {
      searchQuery: projectSearchQuery(),
      statusFilter: projectStatusFilter(),
      sortMode: projectSortMode(),
    }),
  );

  function applyPreset(presetKey: AnalyticsPresetKey) {
    const nextRange = getPresetRange(presetKey);

    batch(() => {
      setStartDate(nextRange.startDate);
      setEndDate(nextRange.endDate);
      setActivePreset(presetKey);
      setSelectedDayDate(null);
    });
  }

  function handleStartDateChange(nextStartDate: string) {
    batch(() => {
      setStartDate(nextStartDate);

      if (nextStartDate > endDate()) {
        setEndDate(nextStartDate);
      }

      setActivePreset(null);
      setSelectedDayDate(null);
    });
  }

  function handleEndDateChange(nextEndDate: string) {
    batch(() => {
      setEndDate(nextEndDate);

      if (nextEndDate < startDate()) {
        setStartDate(nextEndDate);
      }

      setActivePreset(null);
      setSelectedDayDate(null);
    });
  }

  return (
    <section class="analytics-stack">
      <article class="panel analytics-hero-panel">
        <div class="analytics-hero-head">
          <h1>Аналитика</h1>
        </div>

        <div class="analytics-hero-controls">
          <div class="analytics-preset-grid">
            {CURRENT_PRESETS.map((preset) => (
              <button
                type="button"
                class="analytics-preset-button"
                classList={{ "is-active": activePreset() === preset.key }}
                aria-pressed={activePreset() === preset.key}
                onClick={() => applyPreset(preset.key)}
              >
                {preset.label}
              </button>
            ))}
            <select
              class="input-field analytics-previous-preset"
              aria-label="Прошлые периоды"
              value={activePreset()?.startsWith("last-full-") ? activePreset()! : ""}
              onChange={(event) => {
                const preset = PREVIOUS_PRESETS.find((item) => item.key === event.currentTarget.value);
                if (preset) applyPreset(preset.key);
              }}
            >
              <option value="" disabled>Прошлый период</option>
              <For each={PREVIOUS_PRESETS}>
                {(preset) => <option value={preset.key}>{preset.label}</option>}
              </For>
            </select>
          </div>

          <div class="analytics-date-grid">
            <label class="field analytics-date-field">
              <span>С</span>
              <input
                class="input-field"
                type="date"
                max={endDate()}
                value={startDate()}
                onInput={(event) => handleStartDateChange(event.currentTarget.value)}
              />
            </label>

            <label class="field analytics-date-field">
              <span>По</span>
              <input
                class="input-field"
                type="date"
                min={startDate()}
                value={endDate()}
                onInput={(event) => handleEndDateChange(event.currentTarget.value)}
              />
            </label>
          </div>
        </div>

        <div class="analytics-kpi-grid">
          <div
            class="analytics-kpi-card is-primary"
            classList={{ "is-loading": dashboardData.loading }}
          >
            <span class="analytics-kpi-label">Общее время</span>
            <span class="analytics-kpi-value">{totalHoursMinutes()}</span>
          </div>
          <div class="analytics-kpi-card">
            <span class="analytics-kpi-label">Записей</span>
            <span class="analytics-kpi-value">{taskCount()}</span>
          </div>
          <div class="analytics-kpi-card">
            <span class="analytics-kpi-label">В среднем за день</span>
            <span class="analytics-kpi-value">
              {formatHoursMinutes(averageMinutesPerDay())}
            </span>
            <span class="analytics-kpi-meta">{dayCount()} дн. в диапазоне</span>
          </div>
          <div class="analytics-kpi-card">
            <span class="analytics-kpi-label">Проектов</span>
            <span class="analytics-kpi-value">{projectCount()}</span>
          </div>
        </div>
      </article>

      <Show when={hasInvalidRange()}>
        <article class="panel analytics-block-panel">
          <p class="response">Начальная дата не может быть позже конечной.</p>
        </article>
      </Show>

      <Show when={!hasInvalidRange() && dashboardData.error}>
        <article class="panel analytics-block-panel">
          <p class="response">Не удалось загрузить аналитику.</p>
        </article>
      </Show>

      <div class="analytics-overview">
        <article class="panel analytics-block-panel">
          <div class="analytics-block-header">
            <h2>Динамика по дням</h2>
            <div class="analytics-preset-grid" role="group" aria-label="Показатель графика">
              <button
                type="button"
                class="analytics-preset-button"
                aria-pressed={dailyMetric() === "totalMinutes"}
                onClick={() => setDailyMetric("totalMinutes")}
              >
                Время
              </button>
              <button
                type="button"
                class="analytics-preset-button"
                aria-pressed={dailyMetric() === "taskCount"}
                onClick={() => setDailyMetric("taskCount")}
              >
                Записи
              </button>
            </div>
          </div>

          <AnalyticsTimeSeriesChart
            title={dailyMetric() === "totalMinutes" ? "Часы по дням" : "Количество записей по дням"}
            points={dashboardData()?.dailySeries ?? []}
            chartKind={chartKind()}
            valueKey={dailyMetric()}
          />
        </article>
        <article class="panel analytics-block-panel">
          <h2>Доли категорий</h2>
          <AnalyticsCategoryShare
            items={dashboardData()?.rootShareItems ?? []}
            relationship={dashboardData()?.relationship}
            comments={dashboardData()?.commentedTasks ?? []}
          />
        </article>
      </div>

      <div class="analytics-main-grid">
        <div class="analytics-main-primary">
          <Show when={startDate() && endDate() && !hasInvalidRange()}>
            <AnalyticsTimeBreakdown startDate={startDate()} endDate={endDate()} />
          </Show>
          <details class="panel analytics-block-panel analytics-day-panel">
            <summary>Записи по дням</summary>

            <div class="analytics-day-explorer-shell">
              <AnalyticsDayExplorer
                days={dashboardData()?.dailySeries ?? []}
                comments={dashboardData()?.commentedTasks ?? []}
                selectedDate={selectedDayDate()}
                onSelectDate={(date) => setSelectedDayDate(date)}
                onBack={() => setSelectedDayDate(null)}
              />
            </div>
          </details>

          <AnalyticsTrendComparisonBlock
            trendComparison={
              dashboardData()?.trendComparison ?? {
                mode: "custom",
                total: { seriesId: "total", label: "Суммарное время", points: [] },
                categories: [],
              }
            }
          />

          <article class="panel analytics-block-panel">
            <div class="analytics-block-header">
              <div class="analytics-block-heading">
                <div>
                  <h2>Структура по категориям</h2>
                </div>
              </div>
            </div>

            <AnalyticsCategoryTreeBlock
              nodes={dashboardData()?.categorySummaries ?? []}
              projectlessCommentsByCategoryId={
                projectCommentGroups().projectlessCommentsByCategoryId
              }
            />
          </article>

          <article class="panel analytics-block-panel">
            <div class="analytics-block-header">
              <div class="analytics-block-heading">
                <div>
                  <h2>Проекты за период</h2>
                </div>
              </div>
              <Show when={(dashboardData()?.projectSummaries.length ?? 0) > 0}>
                <span class="stat-pill">
                  {visibleProjectSummaries().length} из{" "}
                  {dashboardData()?.projectSummaries.length ?? 0}
                </span>
              </Show>
            </div>

            <Show
              when={(dashboardData()?.projectSummaries.length ?? 0) > 0}
              fallback={
                <p class="analytics-empty-state">
                  За выбранный диапазон нет тасок с проектами.
                </p>
              }
            >
              <div class="analytics-project-toolbar">
                <label class="field analytics-project-search">
                  <span>Поиск проекта</span>
                  <input
                    class="input-field"
                    type="text"
                    value={projectSearchQuery()}
                    placeholder="Название, заметка или категория"
                    onInput={(event) => setProjectSearchQuery(event.currentTarget.value)}
                  />
                </label>

                <div class="analytics-project-control">
                  <span>Статус</span>
                  <div class="analytics-project-filter-group">
                    <For each={PROJECT_STATUS_FILTERS}>
                      {(filter) => (
                        <button
                          type="button"
                          class="analytics-project-filter-chip"
                          classList={{
                            "is-active": projectStatusFilter() === filter.id,
                          }}
                          onClick={() => setProjectStatusFilter(filter.id)}
                        >
                          {filter.label}
                        </button>
                      )}
                    </For>
                  </div>
                </div>

                <label class="field analytics-project-sort">
                  <span>Сортировка</span>
                  <select
                    class="input-field"
                    value={projectSortMode()}
                    onInput={(event) =>
                      setProjectSortMode(event.currentTarget.value as AnalyticsProjectSortMode)
                    }
                  >
                    <For each={PROJECT_SORT_OPTIONS}>
                      {(option) => <option value={option.id}>{option.label}</option>}
                    </For>
                  </select>
                </label>
              </div>

              <Show
                when={visibleProjectSummaries().length > 0}
                fallback={
                  <p class="analytics-empty-state">
                    Проекты не найдены под текущие фильтры.
                  </p>
                }
              >
                <div class="analytics-project-summary-list">
                  <For each={visibleProjectSummaries()}>
                    {(project) => (
                      <div class="analytics-project-summary">
                        <div class="analytics-project-summary-head">
                          <div>
                            <p class="analytics-project-summary-title">{project.label}</p>
                            <p class="analytics-project-summary-meta">
                              {project.taskCount} таск ·{" "}
                              {project.startDate
                                ? formatRangeDate(project.startDate)
                                : "без даты"}{" "}
                              {"->"}{" "}
                              {project.endDate ? formatRangeDate(project.endDate) : "без даты"}
                              <Show
                                when={
                                  (projectCommentGroups().projectCommentsByLabel.get(
                                    project.label,
                                  )?.length ?? 0) > 0
                                }
                              >
                                {" "}
                                ·{" "}
                                {projectCommentGroups().projectCommentsByLabel.get(project.label)
                                  ?.length ?? 0}{" "}
                                заметок
                              </Show>
                            </p>
                            <Show when={project.note}>
                              <p class="analytics-project-summary-note">{project.note}</p>
                            </Show>
                          </div>
                          <div class="analytics-project-summary-total">
                            <span>{formatHoursMinutes(project.totalMinutes)}</span>
                            <span>
                              {project.isDone ? "Закрыт" : "Активен"} ·{" "}
                              {formatProjectPeriodLabel(project.finishedInPeriod)}
                            </span>
                          </div>
                        </div>

                        <div class="analytics-project-category-list">
                          <For each={project.categoryBreakdown}>
                            {(category) => (
                              <AnalyticsProjectCategoryActivity
                                project={project}
                                category={category}
                                projectCommentsByLabel={
                                  projectCommentGroups().projectCommentsByLabel
                                }
                              />
                            )}
                          </For>
                        </div>
                      </div>
                    )}
                  </For>
                </div>
              </Show>
            </Show>
          </article>
        </div>

        <aside class="analytics-main-side">
          <AnalyticsRelationshipPanel
            summary={
              dashboardData()?.relationship ?? {
                records: [],
                totalMinutes: 0,
                taskCount: 0,
                structuredCount: 0,
                legacyCount: 0,
                interactionBreakdown: [],
                peopleEngagement: [],
              }
            }
          />
        </aside>
      </div>

      <AnalyticsPersonTimePanel people={dashboardData()?.relationship.peopleEngagement ?? []} />
    </section>
  );
}

export default AnalyticsDashboard;
