import { For, Show, createMemo, createResource, createSignal, onCleanup, onMount } from "solid-js";
import {
  loadProjectTimeBreakdown,
  type TimeBreakdownReport,
  type TimeFilterBy,
  type TimeGroupBy,
} from "../../services/tauri/analytics";
import { formatHoursMinutes, formatRangeDate } from "./analyticsFormatting";
import { DAILY_MINUTES_LIMIT } from "../../utils/dailyTime";

const GROUPS: { id: TimeGroupBy; label: string }[] = [
  { id: "projectType", label: "По типу проекта" },
  { id: "action", label: "По действию" },
  { id: "project", label: "По проекту" },
  { id: "category", label: "По категории" },
  { id: "day", label: "По дням" },
];

const FILTERS: {
  key: TimeFilterBy;
  optionsKey: keyof TimeBreakdownReport["filterOptions"];
  label: string;
}[] = [
  { key: "categoryId", optionsKey: "categories", label: "Категория" },
  { key: "projectId", optionsKey: "projects", label: "Проект" },
  { key: "projectTypeId", optionsKey: "projectTypes", label: "Тип проекта" },
  { key: "actionId", optionsKey: "actions", label: "Действие" },
];

const RECORD_PAGE_SIZE = 30;
type SelectedFilter = { id: string; label: string };

export default function AnalyticsTimeBreakdown(props: {
  startDate: string;
  endDate: string;
}) {
  const [groupBy, setGroupBy] = createSignal<TimeGroupBy>("projectType");
  const [filters, setFilters] = createSignal<Partial<Record<TimeFilterBy, SelectedFilter>>>({});
  const [loadedPages, setLoadedPages] = createSignal(1);
  const request = createMemo(() => ({
    fromDate: props.startDate,
    toDate: props.endDate,
    groupBy: groupBy(),
    categoryId: filters().categoryId?.id,
    projectId: filters().projectId?.id,
    projectTypeId: filters().projectTypeId?.id,
    actionId: filters().actionId?.id,
  }));
  const [report, { refetch }] = createResource(request, loadProjectTimeBreakdown);
  onMount(() => {
    const refresh = () => { void refetch(); };
    window.addEventListener("focus", refresh);
    onCleanup(() => window.removeEventListener("focus", refresh));
  });
  const data = createMemo(() => report.error ? undefined : report());

  function selectFilter(type: TimeFilterBy, select: HTMLSelectElement) {
    const option = select.selectedOptions[0];
    const filter = select.value ? { id: select.value, label: option.text } : undefined;
    setLoadedPages(1);
    setFilters((previous) => ({ ...previous, [type]: filter }));
  }

  return (
    <article class="panel analytics-block-panel analytics-time-breakdown" aria-busy={report.loading}>
      <div class="analytics-block-header">
        <h2>Разбивка времени</h2>
      </div>
      <div class="analytics-breakdown-filters">
        <label class="field">
          <span>Группировка</span>
          <select
            class="input-field"
            value={groupBy()}
            onChange={(event) => setGroupBy(event.currentTarget.value as TimeGroupBy)}
          >
            <For each={GROUPS}>{(group) => <option value={group.id}>{group.label}</option>}</For>
          </select>
        </label>
        <For each={FILTERS}>
          {(filter) => {
            const active = () => filters()[filter.key];
            const options = createMemo(() =>
              Object.entries(data()?.filterOptions[filter.optionsKey] ?? {}).sort(
                ([, left], [, right]) => left.localeCompare(right, "ru"),
              ),
            );
            const outsidePeriod = () => active() && !options().some(([id]) => id === active()?.id);
            return (
              <label class="field">
                <span>{filter.label}</span>
                <select
                  class="input-field"
                  value={active()?.id ?? ""}
                  onChange={(event) => selectFilter(filter.key, event.currentTarget)}
                >
                  <option value="" selected={!active()}>Все</option>
                  <Show when={outsidePeriod()}>
                    <option value={active()?.id} selected>{active()?.label}</option>
                  </Show>
                  <For each={options()}>
                    {([id, label]) => <option value={id} selected={id === active()?.id}>{label}</option>}
                  </For>
                </select>
              </label>
            );
          }}
        </For>
      </div>

      <Show when={report.loading}>
        <p class="analytics-empty-state" role="status">Считаем время…</p>
      </Show>
      <Show when={report.error}>
        <p class="response" role="alert">Не удалось загрузить разбивку времени.</p>
        <button class="analytics-order-button" type="button" onClick={() => refetch()}>
          Повторить
        </button>
      </Show>
      <Show when={!report.loading && data()}>
        {(result) => (
          <>
            <p class="analytics-breakdown-total" role="status">
              <strong>{formatHoursMinutes(result().totalMinutes)}</strong>
              <span>Записей: {result().recordCount}</span>
            </p>
            <Show when={result().groups.length > 0}>
              <ul class="analytics-breakdown-rows" aria-label="Группы">
                <For each={result().groups}>
                  {(group) => (
                    <li>
                      <span>{groupBy() === "day" ? formatRangeDate(group.label) : group.label}</span>
                      <strong>{formatHoursMinutes(group.totalMinutes)}</strong>
                      <small>{group.recordCount === 0 ? "Без записей" : `Записей: ${group.recordCount}`}</small>
                      <Show when={groupBy() === "day" && group.totalMinutes > DAILY_MINUTES_LIMIT}>
                        <small>Старый итог выше 24 ч</small>
                      </Show>
                    </li>
                  )}
                </For>
              </ul>
            </Show>
            <Show when={result().recordCount > 0} fallback={
              <p class="analytics-empty-state">Нет записей за выбранный период с этими фильтрами.</p>
            }>
              <details class="analytics-breakdown-details">
                <summary>Записи выборки</summary>
                <ul class="analytics-breakdown-records">
                  <For each={result().records.slice(0, loadedPages() * RECORD_PAGE_SIZE)}>
                    {(record) => (
                      <li>
                        <div>
                          <time dateTime={record.taskDate}>{formatRangeDate(record.taskDate)}</time>
                          <strong>{formatHoursMinutes(record.durationMinutes)}</strong>
                        </div>
                        <p>{[
                          record.categoryLabel, record.projectLabel,
                          record.projectTypeLabel, record.actionLabel,
                        ].filter(Boolean).join(" · ")}</p>
                        <Show when={record.recordedAtCapture === false}>
                          <small>Тип восстановлен из карточки проекта при переносе</small>
                        </Show>
                        <Show when={record.note}><p>{record.note}</p></Show>
                      </li>
                    )}
                  </For>
                </ul>
                <Show when={result().recordCount > loadedPages() * RECORD_PAGE_SIZE}>
                  <button
                    class="analytics-order-button"
                    type="button"
                    onClick={() => setLoadedPages((count) => count + 1)}
                  >
                    Показать ещё
                  </button>
                </Show>
              </details>
            </Show>
          </>
        )}
      </Show>
    </article>
  );
}
