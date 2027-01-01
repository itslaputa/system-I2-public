import { Chart } from "chart.js/auto";
import { For, Show, createEffect, createMemo, createResource, createSignal, onCleanup } from "solid-js";
import {
  loadPlanningProgress,
  loadPlanningProgressRecords,
  type PlanningPeriodDetail,
  type ProgressRow,
} from "../../services/tauri/planning";
import { PeriodCommentsPanel } from "./PeriodCommentsPanel";
import {
  describeForecastReason,
  formatMinutesCompact,
  statusTone,
  targetModeLabel,
} from "./planningModel";

type PlanProgressTabProps = { period: PlanningPeriodDetail };

export function PlanProgressTab(props: PlanProgressTabProps) {
  const [includeToday, setIncludeToday] = createSignal(false);
  const [throughDate, setThroughDate] = createSignal<string | null>(null);
  const [selectedTargetId, setSelectedTargetId] = createSignal<string | null>(null);
  const [progress] = createResource(
    () => ({
      periodId: props.period.id,
      includeToday: includeToday(),
      throughDate: throughDate(),
      revision: props.period.revision,
    }),
    (input) => loadPlanningProgress({
      periodId: input.periodId,
      includeToday: input.includeToday,
      throughDate: input.throughDate,
    }),
  );

  const selectedRow = createMemo<ProgressRow | null>(() => {
    const doc = progress();
    if (!doc) return null;
    return doc.rows.find((row) => row.targetId === selectedTargetId()) ?? doc.rows[0] ?? null;
  });

  return (
    <div class="planning-tab-body">
      <Show when={progress.loading && !progress()}>
        <p class="planning-muted">Считаю прогресс…</p>
      </Show>
      <Show when={progress.error}>
        <p class="planning-error" role="alert">Не удалось рассчитать прогресс.</p>
      </Show>
      <Show when={progress()}>
        {(doc) => (
          <>
            <section class="planning-panel">
              <div class="planning-panel-head">
                <h3>Срез прогресса</h3>
                <label class="journal-completion">
                  <input type="checkbox" checked={includeToday()}
                    onChange={(e) => setIncludeToday(e.currentTarget.checked)} />
                  Включить сегодня
                </label>
              </div>
              <div class="planning-form-grid">
                <label class="field">
                  <span>Срез по дату (включительно)</span>
                  <input class="input-field" type="date"
                    min={doc().startDate} max={doc().today}
                    value={throughDate() ?? doc().throughDate ?? ""}
                    onInput={(e) => setThroughDate(e.currentTarget.value || null)} />
                </label>
              </div>
              <p class="planning-muted">
                Расчёт на {doc().throughDate ?? "—"} · прошло дней {doc().sliceDays} из {doc().calendarDays} ·
                осталось {doc().remainingDays} дн.
                {doc().includesIncompleteDay ? " · включены незавершённые сутки" : ""}
              </p>
              <div class="planning-kpi-row">
                <div class="planning-stat">
                  <span>{doc().budget.factLabel} за срез</span>
                  <strong>{formatMinutesCompact(doc().sliceFactMinutes)}</strong>
                  <small>записей: {doc().sliceRecordCount}</small>
                </div>
                <div class="planning-stat">
                  <span>Сегодня</span>
                  <strong>{formatMinutesCompact(doc().todayFactMinutes)}</strong>
                </div>
                <div class="planning-stat">
                  <span>Весь период</span>
                  <strong>{formatMinutesCompact(doc().totalFactMinutes)}</strong>
                </div>
                <div class="planning-stat">
                  <span>Вне нормативов</span>
                  <strong>{formatMinutesCompact(doc().outsideNormMinutes)}</strong>
                  <small>записей: {doc().outsideNormCount}</small>
                </div>
                <div class="planning-stat">
                  <span>Бюджет: остаток</span>
                  <strong>{formatMinutesCompact(doc().budget.freeMinutes)}</strong>
                  <small>
                    доступно {formatMinutesCompact(doc().budget.effectiveAvailableMinutes)} ·
                    нормативы {formatMinutesCompact(doc().budget.committedMinutes)}
                  </small>
                </div>
              </div>
              <Show when={doc().budget.deficitMinutes > 0}>
                <p class="planning-error">Дефицит бюджета: {formatMinutesCompact(doc().budget.deficitMinutes)}</p>
              </Show>
              <Show when={doc().budget.partialFirstDay}>
                <p class="planning-warning-text">
                  {doc().budget.factLabel}: {formatMinutesCompact(doc().sliceFactMinutes)}.
                  Первая дата {doc().dataProfile.firstDayDate}: {formatMinutesCompact(doc().dataProfile.firstDayFactMinutes)}
                  {" "}({doc().dataProfile.firstDayRecordCount} записей) — охват факта и бюджет могут различаться.
                </p>
              </Show>
              <For each={doc().warnings}>
                {(warning) => (
                  <p class="planning-warning-text" role="note">{warning.message}</p>
                )}
              </For>
              <p class="planning-muted">
                Журнал: {doc().dataProfile.journalMinDate ?? "—"} — {doc().dataProfile.journalMaxDate ?? "—"}
              </p>
            </section>

            <section class="planning-panel">
              <h3>Строки направлений</h3>
              <Show when={doc().rows.length === 0}>
                <p class="planning-muted">В плане нет нормативов.</p>
              </Show>
              <div class="planning-progress-rows">
                <For each={doc().rows}>
                  {(row) => (
                    <button type="button" class="planning-progress-row"
                      classList={{ "is-selected": selectedRow()?.targetId === row.targetId }}
                      onClick={() => setSelectedTargetId(row.targetId)}>
                      <div class="planning-progress-row-main">
                        <strong>{row.title}</strong>
                        <span class="planning-mode-chip">{targetModeLabel(row.mode)}{row.isGroup ? " · группа" : ""}</span>
                        <span class="planning-status-badge" data-tone={statusTone(row.status)}>
                          {row.statusText}
                        </span>
                      </div>
                      <div class="planning-progress-row-numbers">
                        <span>факт {formatMinutesCompact(row.factMinutes)}</span>
                        <span>норматив {formatMinutesCompact(row.targetMinutes)}</span>
                        <span>ожидалось {formatMinutesCompact(row.expectedMinutes)}</span>
                        <span>
                          разница {row.deviationMinutes >= 0 ? "+" : ""}
                          {formatMinutesCompact(Math.abs(row.deviationMinutes))}
                        </span>
                        <Show when={row.forecastMinutes !== null}>
                          <span>прогноз {formatMinutesCompact(row.forecastMinutes!)}</span>
                        </Show>
                      </div>
                      <Show when={row.incomplete || row.warnings.length > 0}>
                        <span class="planning-warning-text">
                          {row.warnings.map((w) => w.message ?? (w.messages ?? []).join(" ")).join(" ")}
                        </span>
                      </Show>
                    </button>
                  )}
                </For>
              </div>
            </section>

            <Show when={selectedRow()}>
              {(row) => (
                <section class="planning-panel">
                  <h3>График: {row().title}</h3>
                  <ProgressChart row={row()} />
                  <dl class="planning-definition-list">
                    <div><dt>Остаток до цели</dt><dd>{formatMinutesCompact(row().remainingMinutes)}</dd></div>
                    <Show when={row().unusedLimitMinutes !== null}>
                      <div><dt>Неиспользованный лимит</dt><dd>{formatMinutesCompact(row().unusedLimitMinutes!)}</dd></div>
                    </Show>
                    <Show when={row().averageRequiredPerDay !== null}>
                      <div><dt>Средняя потребность в день</dt><dd>{formatMinutesCompact(row().averageRequiredPerDay!)}</dd></div>
                    </Show>
                    <Show when={row().nextDayRequiredMinutes !== null}>
                      <div><dt>Ближайший запланированный день</dt><dd>{formatMinutesCompact(row().nextDayRequiredMinutes!)}</dd></div>
                    </Show>
                    <div><dt>Последняя запись</dt><dd>{row().lastRecordDate ?? "—"}</dd></div>
                    <div><dt>Дней без записей</dt><dd>{row().daysWithoutRecords}</dd></div>
                    <Show when={row().plannedSharePercent !== null}>
                      <div><dt>Доля в плане</dt><dd>{row().plannedSharePercent}%</dd></div>
                    </Show>
                    <Show when={row().factSharePercent !== null}>
                      <div><dt>Доля в факте</dt><dd>{row().factSharePercent}%</dd></div>
                    </Show>
                    <Show when={!row().forecastAvailable && row().forecastReason}>
                      <div><dt>Прогноз</dt><dd>{describeForecastReason(row().forecastReason)}</dd></div>
                    </Show>
                    <div><dt>Включение</dt><dd>{row().includedRule ?? "—"}</dd></div>
                    <div>
                      <dt>Исключения</dt>
                      <dd>
                        {row().exclusions.length === 0
                          ? "нет"
                          : row().exclusions.map((item) => `${item.kind}:${item.referenceId}`).join(", ")}
                      </dd>
                    </div>
                    <Show when={row().unresolvedRule}>
                      <div><dt>Необработанное условие</dt><dd>{row().unresolvedRule}</dd></div>
                    </Show>
                  </dl>
                </section>
              )}
            </Show>

            <ProgressRecordsPanel periodId={props.period.id} includeToday={includeToday()} throughDate={throughDate()} />
            <PeriodCommentsPanel periodId={props.period.id} section="progress" title="Комментарии к прогрессу" />
          </>
        )}
      </Show>
    </div>
  );
}

function ProgressChart(props: { row: ProgressRow }) {
  let canvas: HTMLCanvasElement | undefined;
  let chart: Chart | undefined;
  createEffect(() => {
    const row = props.row;
    if (!canvas || row.series.length === 0) {
      chart?.destroy();
      chart = undefined;
      return;
    }
    chart?.destroy();
    const labels = row.series.map((point) => point.date.slice(5));
    chart = new Chart(canvas, {
      type: "line",
      data: {
        labels,
        datasets: [
          {
            label: "План",
            data: row.series.map((p) => Number((p.expectedCumulativeMinutes / 60).toFixed(2))),
            borderColor: "#69B4D4",
            borderDash: [6, 4],
            pointRadius: 0,
            tension: 0,
            fill: false,
          },
          {
            label: "Факт",
            data: row.series.map((p) =>
              p.actualCumulativeMinutes > 0 || p.dailyActualMinutes > 0
                ? Number((p.actualCumulativeMinutes / 60).toFixed(2))
                : null,
            ),
            borderColor: "#79B879",
            borderWidth: 2,
            pointRadius: 2,
            tension: 0,
            fill: false,
            spanGaps: true,
          },
          {
            label: "Прогноз (оценка)",
            data: row.series.map((p) =>
              p.forecastCumulativeMinutes === null
                ? null
                : Number((p.forecastCumulativeMinutes / 60).toFixed(2)),
            ),
            borderColor: "#D8B455",
            borderDash: [3, 3],
            pointRadius: 0,
            tension: 0,
            fill: false,
          },
        ],
      },
      options: {
        maintainAspectRatio: false,
        animation: false,
        responsive: true,
        scales: {
          x: { ticks: { maxTicksLimit: 12, color: "#999FA8" }, grid: { display: false } },
          y: {
            beginAtZero: true,
            ticks: { color: "#999FA8", callback: (value) => `${value} ч` },
            grid: { color: "rgba(153,159,168,0.15)" },
          },
        },
        plugins: {
          legend: { labels: { color: "#cfd3da", usePointStyle: true } },
        },
      },
    });
  });
  onCleanup(() => chart?.destroy());
  return (
    <div class="planning-chart-wrap">
      <canvas ref={canvas} aria-label="График план-факт" role="img" />
      <table class="planning-sr-table">
        <caption>Данные графика</caption>
        <tbody>
          <For each={props.row.series}>
            {(point) => (
              <tr>
                <td>{point.date}</td>
                <td>план {point.expectedCumulativeMinutes}</td>
                <td>факт {point.actualCumulativeMinutes}</td>
                <td>прогноз {point.forecastCumulativeMinutes ?? "—"}</td>
              </tr>
            )}
          </For>
        </tbody>
      </table>
    </div>
  );
}

function ProgressRecordsPanel(props: {
  periodId: string;
  includeToday: boolean;
  throughDate: string | null;
}) {
  const [targetId, setTargetId] = createSignal<string | null>(null);
  const [outsideOnly, setOutsideOnly] = createSignal(false);
  const [records] = createResource(
    () => ({
      periodId: props.periodId,
      includeToday: props.includeToday,
      throughDate: props.throughDate,
      targetId: targetId(),
      outsideOnly: outsideOnly(),
    }),
    (input) => loadPlanningProgressRecords({
      periodId: input.periodId,
      includeToday: input.includeToday,
      throughDate: input.throughDate,
      targetId: input.targetId,
      outsideOnly: input.outsideOnly,
      limit: 100,
    }),
  );
  return (
    <section class="planning-panel">
      <div class="planning-panel-head">
        <h3>Записи среза</h3>
        <label class="journal-completion">
          <input type="checkbox" checked={outsideOnly()}
            onChange={(e) => { setOutsideOnly(e.currentTarget.checked); setTargetId(null); }} />
          Только вне нормативов
        </label>
      </div>
      <Show when={records.loading && !records()}>
        <p class="planning-muted">Загружаю записи…</p>
      </Show>
      <Show when={records()}>
        {(page) => (
          <>
            <p class="planning-muted">
              Записей: {page().totalCount} · {formatMinutesCompact(page().totalMinutes)}
            </p>
            <Show when={page().items.length === 0}>
              <p class="planning-muted">Нет записей за период.</p>
            </Show>
            <ul class="planning-list">
              <For each={page().items}>
                {(item) => (
                  <li class="planning-list-row">
                    <span>{item.taskDate}</span>
                    <span>{item.categoryLabel}</span>
                    <span>{item.projectLabel ?? "без проекта"}</span>
                    <span>{formatMinutesCompact(item.durationMinutes)}</span>
                    <span>{item.outsideNorms ? "вне нормативов" : ""}</span>
                    <span>{item.note ?? ""}</span>
                  </li>
                )}
              </For>
            </ul>
          </>
        )}
      </Show>
    </section>
  );
}
