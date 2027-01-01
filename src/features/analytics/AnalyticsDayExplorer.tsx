import { For, Show, createMemo } from "solid-js";
import type {
  AnalyticsCommentedTaskItem,
  AnalyticsDailyPoint,
} from "../../services/tauri/analytics";
import { formatHoursMinutes, formatRangeDate } from "./analyticsFormatting";
import AnalyticsInlineNote from "./AnalyticsInlineNote";
import { DAILY_MINUTES_LIMIT } from "../../utils/dailyTime";

type AnalyticsDayExplorerProps = {
  days: AnalyticsDailyPoint[];
  comments: AnalyticsCommentedTaskItem[];
  selectedDate: string | null;
  onSelectDate: (date: string) => void;
  onBack: () => void;
};

function AnalyticsDayExplorer(props: AnalyticsDayExplorerProps) {
  const selectedDay = createMemo(
    () => props.days.find((day) => day.date === props.selectedDate) ?? null,
  );
  const selectedDayComments = createMemo(() =>
    props.comments.filter((comment) => comment.date === props.selectedDate),
  );

  return (
    <div class="analytics-day-explorer">
      <Show
        when={selectedDay()}
        fallback={
          <div class="analytics-day-card-grid">
            <For each={props.days}>
              {(day) => (
                <button
                  type="button"
                  class="analytics-day-card"
                  classList={{ "is-empty": day.taskCount === 0 }}
                  onClick={() => props.onSelectDate(day.date)}
                >
                  <span>{formatRangeDate(day.date)}</span>
                  <strong>{formatHoursMinutes(day.totalMinutes)}</strong>
                  <small>{day.taskCount === 0 ? "Без записей" : `Записей: ${day.taskCount}`}</small>
                  <Show when={day.totalMinutes > DAILY_MINUTES_LIMIT}>
                    <small>Старый итог выше 24 ч</small>
                  </Show>
                </button>
              )}
            </For>
          </div>
        }
      >
        {(day) => (
          <div class="analytics-day-detail">
            <div class="analytics-day-detail-head">
              <div>
                <p class="section-label">День</p>
                <h3>{formatRangeDate(day().date)}</h3>
                <p class="analytics-day-detail-meta">
                  {day().taskCount === 0 ? "Без записей" : `Записей: ${day().taskCount}`} ·{" "}
                  {formatHoursMinutes(day().totalMinutes)}
                </p>
              </div>
              <button
                type="button"
                class="analytics-order-button"
                onClick={props.onBack}
              >
                Назад к дням
              </button>
            </div>

            <Show when={day().totalMinutes > DAILY_MINUTES_LIMIT}>
              <p class="analytics-day-detail-meta">
                Итог старых записей превышает 24 ч. Показаны исходные длительности.
              </p>
            </Show>

            <div class="analytics-day-detail-grid">
              <div class="analytics-day-detail-section">
                <p class="analytics-mini-heading">Категории</p>
                <Show
                  when={day().categoryBreakdown.length > 0}
                  fallback={<p class="analytics-empty-state">Нет категорий.</p>}
                >
                  <div class="analytics-day-slice-list">
                    <For each={day().categoryBreakdown}>
                      {(category) => (
                        <div class="analytics-day-slice-row">
                          <span>{category.label}</span>
                          <strong>{formatHoursMinutes(category.totalMinutes)}</strong>
                        </div>
                      )}
                    </For>
                  </div>
                </Show>
              </div>

              <div class="analytics-day-detail-section">
                <p class="analytics-mini-heading">Проекты</p>
                <Show
                  when={day().projectBreakdown.length > 0}
                  fallback={<p class="analytics-empty-state">Нет проектов.</p>}
                >
                  <div class="analytics-day-slice-list">
                    <For each={day().projectBreakdown}>
                      {(project) => (
                        <div class="analytics-day-slice-row">
                          <span>{project.label}</span>
                          <strong>{formatHoursMinutes(project.totalMinutes)}</strong>
                          <small>{project.taskCount} таск</small>
                        </div>
                      )}
                    </For>
                  </div>
                </Show>
              </div>
            </div>

            <Show when={selectedDayComments().length > 0}>
              <div class="analytics-day-detail-section">
                <p class="analytics-mini-heading">Заметки</p>
                <div class="analytics-day-note-list">
                  <For each={selectedDayComments()}>
                    {(comment) => (
                      <AnalyticsInlineNote
                        comment={comment}
                        showProject
                        projectLabelFallback="Без проекта"
                      />
                    )}
                  </For>
                </div>
              </div>
            </Show>
          </div>
        )}
      </Show>
    </div>
  );
}

export default AnalyticsDayExplorer;
