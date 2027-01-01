import { For, Show, createResource, createSignal } from "solid-js";
import {
  finalizePlanningReport,
  loadPlanningReport,
  loadPlanningReportVersions,
  reopenPlanningReport,
  savePlanningReportDraft,
  type PlanningPeriodDetail,
} from "../../services/tauri/planning";
import { PeriodCommentsPanel } from "./PeriodCommentsPanel";
import { formatMinutesCompact } from "./planningModel";

type PlanReportTabProps = {
  period: PlanningPeriodDetail;
  onRefresh: () => Promise<void>;
};

export function PlanReportTab(props: PlanReportTabProps) {
  const [selectedVersion, setSelectedVersion] = createSignal<number | null>(null);
  const [report, { refetch: refetchReport }] = createResource(
    () => ({ periodId: props.period.id, version: selectedVersion(), revision: props.period.revision }),
    (input) => loadPlanningReport({ periodId: input.periodId, version: input.version }),
  );
  const [versions, { refetch: refetchVersions }] = createResource(
    () => ({ periodId: props.period.id, revision: props.period.revision }),
    (input) => loadPlanningReportVersions({ periodId: input.periodId }),
  );
  const [successes, setSuccesses] = createSignal(props.period.draft?.successes ?? "");
  const [obstacles, setObstacles] = createSignal(props.period.draft?.obstacles ?? "");
  const [nextSteps, setNextSteps] = createSignal(props.period.draft?.nextSteps ?? "");
  const [error, setError] = createSignal<string | null>(null);
  const [busy, setBusy] = createSignal(false);

  async function refreshAll() {
    await refetchReport();
    await refetchVersions();
    await props.onRefresh();
  }

  async function run(action: () => Promise<unknown>) {
    if (busy()) return;
    setBusy(true);
    setError(null);
    try {
      await action();
      await refreshAll();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  }

  const snapshot = () => report()?.snapshot as Record<string, any> | undefined;

  return (
    <div class="planning-tab-body">
      <Show when={report.loading && !report()}>
        <p class="planning-muted">Загружаю отчёт…</p>
      </Show>
      <Show when={report.error}>
        <p class="planning-error" role="alert">Не удалось загрузить отчёт.</p>
      </Show>
      <Show when={report()}>
        {(doc) => (
          <>
            <section class="planning-panel">
              <div class="planning-panel-head">
                <h3>
                  {doc().isFrozen || doc().version
                    ? `Зафиксированный отчёт · версия ${doc().version}`
                    : props.period.status === "ended"
                      ? "Актуальный черновик (период завершён)"
                      : "Предварительный отчёт"}
                </h3>
                <Show when={doc().createdAt}>
                  <span class="planning-muted">
                    {doc().createdAt} · {doc().author === "agent" ? "Агент" : "Я"}
                  </span>
                </Show>
              </div>
              <Show when={!doc().isFrozen && !doc().version}>
                <p class="planning-muted">
                  Дата расчёта: {String(snapshot()?.progress?.today ?? "")}.
                  {String(snapshot()?.progress?.periodStatus ?? "") === "active"
                    ? " Период идёт — отчёт предварительный."
                    : ""}
                </p>
              </Show>
              <div class="planning-kpi-row">
                <div class="planning-stat">
                  <span>Факт за период</span>
                  <strong>{formatMinutesCompact(Number(snapshot()?.progress?.sliceFactMinutes ?? 0))}</strong>
                </div>
                <div class="planning-stat">
                  <span>Вне нормативов</span>
                  <strong>{formatMinutesCompact(Number(snapshot()?.progress?.outsideNormMinutes ?? 0))}</strong>
                </div>
                <div class="planning-stat">
                  <span>Задач выполнено</span>
                  <strong>
                    {String((snapshot()?.items ?? []).filter((item: any) => item.done).length)}
                    {" / "}
                    {String((snapshot()?.items ?? []).length)}
                  </strong>
                </div>
              </div>

              <h4>Нормативы: план, факт, разница</h4>
              <ul class="planning-list">
                <For each={(snapshot()?.targets ?? []) as any[]}>
                  {(row) => (
                    <li class="planning-list-row">
                      <strong>{row.title}</strong>
                      <span>{row.mode === "minimum" ? "минимум" : row.mode === "maximum" ? "максимум" : "ориентир"}</span>
                      <span>план {formatMinutesCompact(Number(row.targetMinutes ?? 0))}</span>
                      <span>факт {formatMinutesCompact(Number(row.factMinutes ?? 0))}</span>
                      <span>
                        разница {Number(row.deviationMinutes ?? 0) >= 0 ? "+" : ""}
                        {formatMinutesCompact(Math.abs(Number(row.deviationMinutes ?? 0)))}
                      </span>
                      <span>{row.statusText}</span>
                    </li>
                  )}
                </For>
              </ul>

              <h4>Предупреждения и оговорки</h4>
              <Show when={((snapshot()?.warnings ?? []) as any[]).length === 0}>
                <p class="planning-muted">Предупреждений нет.</p>
              </Show>
              <ul class="planning-list">
                <For each={(snapshot()?.warnings ?? []) as any[]}>
                  {(warning) => <li class="planning-list-row">{warning.message}</li>}
                </For>
              </ul>
              <ul class="planning-list">
                <For each={(snapshot()?.targets ?? []) as any[]}>
                  {(row) => (
                    <Show when={row.unresolvedRule || (row.warnings ?? []).length > 0}>
                      <li class="planning-list-row">
                        <strong>{row.title}</strong>
                        <span>{row.unresolvedRule ?? ""}</span>
                        <span>{(row.warnings ?? []).map((w: any) => w.message ?? (w.messages ?? []).join(" ")).join(" ")}</span>
                      </li>
                    </Show>
                  )}
                </For>
              </ul>

              <h4>Выводы</h4>
              <div class="planning-form-grid">
                <label class="field"><span>Что получилось</span>
                  <textarea class="input-field textarea-field" rows="3" value={successes()}
                    disabled={Boolean(doc().isFrozen || doc().version)}
                    onInput={(e) => setSuccesses(e.currentTarget.value)} /></label>
                <label class="field"><span>Что помешало</span>
                  <textarea class="input-field textarea-field" rows="3" value={obstacles()}
                    disabled={Boolean(doc().isFrozen || doc().version)}
                    onInput={(e) => setObstacles(e.currentTarget.value)} /></label>
                <label class="field"><span>Что изменить / перенести</span>
                  <textarea class="input-field textarea-field" rows="3" value={nextSteps()}
                    disabled={Boolean(doc().isFrozen || doc().version)}
                    onInput={(e) => setNextSteps(e.currentTarget.value)} /></label>
              </div>
              <Show when={snapshot()?.draft}>
                <p class="planning-muted">
                  Сохранённый черновик ({String(snapshot()?.draft?.author)}):
                  {" "}{String(snapshot()?.draft?.successes ?? "")}
                </p>
              </Show>

              <Show when={error()}>
                <p class="planning-error" role="alert">{error()}</p>
              </Show>
              <div class="planning-form-actions">
                <Show when={!doc().isFrozen && !doc().version}>
                  <button type="button" class="record-edit-button" disabled={busy()}
                    onClick={() => void run(() => savePlanningReportDraft({
                      periodId: props.period.id,
                      expectedRevision: props.period.revision,
                      successes: successes(),
                      obstacles: obstacles(),
                      nextSteps: nextSteps(),
                    }))}>Сохранить черновик</button>
                  <Show when={doc().previewToken && props.period.status === "ended"}>
                    <button type="button" class="action-button" disabled={busy()}
                      onClick={() => void run(() => finalizePlanningReport({
                        periodId: props.period.id,
                        expectedRevision: props.period.revision,
                        previewToken: doc().previewToken!,
                      }))}>Зафиксировать отчёт</button>
                  </Show>
                </Show>
                <Show when={props.period.locked}>
                  <button type="button" class="record-edit-button" disabled={busy()}
                    onClick={() => void run(() => reopenPlanningReport({
                      periodId: props.period.id,
                      expectedRevision: props.period.revision,
                    }))}>Открыть для уточнения</button>
                </Show>
              </div>
              <Show when={props.period.status !== "ended" && !props.period.locked}>
                <p class="planning-muted">
                  Зафиксировать отчёт можно после окончания периода ({props.period.endDateExclusive}) или в этот день.
                </p>
              </Show>
            </section>

            <section class="planning-panel">
              <h3>Версии отчёта</h3>
              <Show when={(versions() ?? []).length === 0}>
                <p class="planning-muted">Сохранённых версий нет.</p>
              </Show>
              <ul class="planning-list">
                <For each={versions() ?? []}>
                  {(version) => (
                    <li class="planning-list-row">
                      <button type="button" class="record-edit-button"
                        classList={{ "is-active": selectedVersion() === version.version }}
                        onClick={() => setSelectedVersion(version.version)}>
                        v{version.version}
                      </button>
                      <span>{version.createdAt}</span>
                      <span>{version.author}</span>
                      <span>факт {formatMinutesCompact(version.snapshotTotalMinutes ?? 0)}</span>
                      <Show when={version.differsFromCurrent}>
                        <span class="planning-warning-text">
                          расходится с текущим пересчётом ({formatMinutesCompact(version.currentTotalMinutes ?? 0)})
                        </span>
                      </Show>
                    </li>
                  )}
                </For>
              </ul>
              <Show when={selectedVersion() !== null}>
                <button type="button" class="record-edit-button"
                  onClick={() => setSelectedVersion(null)}>
                  Показать актуальный отчёт
                </button>
              </Show>
            </section>

            <PeriodCommentsPanel periodId={props.period.id} section="report" title="Комментарии к отчёту" />
          </>
        )}
      </Show>
    </div>
  );
}
