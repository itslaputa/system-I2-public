import { latestPreview, localFactDate, type PreviewState } from "./resultPreview";
import { For, Show, createMemo, createResource, createSignal, createEffect, onCleanup } from "solid-js";
import {
  addPlanningGoalResult,
  previewPlanningGoalResult,
  type ResultAddInput,
  loadPlanningGoal,
  loadPlanningGoalRecords,
  savePlanningGoalSteps,
  setPlanningGoalState,
  setPlanningProjectGoals,
  voidPlanningGoalResult,
  type GoalDetail,
} from "../../services/tauri/goals";
import { loadTaskProjectList } from "../../services/tauri/taskProjects";
import { addPlanningComment } from "../../services/tauri/planning";
import {
  GOAL_DIRECTIONS,
  directionAccent,
  directionLabel,
  formatDeadline,
  formatGoalValue,
  formatMinutesCompact,
  goalKindLabel,
  goalStatusLabel,
  goalStatusSign,
} from "./planningModel";

type GoalDetailViewProps = {
  goalId: string;
  onBack: () => void;
  onChanged: () => void;
};

export function GoalDetailView(props: GoalDetailViewProps) {
  const [detail, { refetch }] = createResource(
    () => props.goalId,
    (goalId) => loadPlanningGoal({ goalId }),
  );
  const [recordsPage, { refetch: refetchRecords }] = createResource(
    () => props.goalId,
    (goalId) => loadPlanningGoalRecords({ goalId, limit: 50 }),
  );
  const [projects] = createResource(loadTaskProjectList);
  const [allGoals] = createResource(() => loadPlanningGoalListForLinks());
  const [commentDraft, setCommentDraft] = createSignal("");
  const [commentError, setCommentError] = createSignal<string | null>(null);
  const [actionError, setActionError] = createSignal<string | null>(null);
  const [busy, setBusy] = createSignal(false);
  const [showEdit, setShowEdit] = createSignal(false);

  async function refresh() {
    await refetch();
    await refetchRecords();
    props.onChanged();
  }

  async function run(action: () => Promise<unknown>) {
    if (busy()) return;
    setBusy(true);
    setActionError(null);
    try {
      await action();
      await refresh();
    } catch (error) {
      setActionError(error instanceof Error ? error.message : String(error));
    } finally {
      setBusy(false);
    }
  }

  async function sendComment() {
    if (!commentDraft().trim()) return;
    setCommentError(null);
    try {
      await addPlanningComment({
        goalId: props.goalId,
        section: "goal",
        body: commentDraft().trim(),
      });
      setCommentDraft("");
      await refetch();
    } catch (error) {
      setCommentError(error instanceof Error ? error.message : String(error));
    }
  }

  return (
    <section class="planning-goal-detail" aria-label="Карточка цели">
      <button type="button" class="record-edit-button planning-back" onClick={props.onBack}>
        ← К списку
      </button>
      <Show when={detail.loading}>
        <p class="planning-muted">Загружаю цель…</p>
      </Show>
      <Show when={detail.error}>
        <p class="planning-error" role="alert">
          Не удалось загрузить цель.{" "}
          <button type="button" class="record-edit-button" onClick={() => void refetch()}>
            Повторить
          </button>
        </p>
      </Show>
      <Show when={detail()}>
        {(goal) => (
          <GoalDetailBody
            goal={goal()}
            projects={projects() ?? []}
            allGoals={allGoals() ?? []}
            busy={busy()}
            error={actionError()}
            commentDraft={commentDraft()}
            commentError={commentError()}
            showEdit={showEdit()}
            onToggleEdit={() => setShowEdit(!showEdit())}
            onCommentDraft={setCommentDraft}
            onSendComment={() => void sendComment()}
            onRun={(action) => void run(action)}
            onRefresh={() => void refresh()}
            records={recordsPage()?.items ?? []}
            recordsTotal={recordsPage()?.totalMinutes ?? 0}
            recordsCount={recordsPage()?.totalCount ?? 0}
          />
        )}
      </Show>
    </section>
  );
}

async function loadPlanningGoalListForLinks() {
  const { loadPlanningGoals } = await import("../../services/tauri/goals");
  return (await loadPlanningGoals({ includeArchived: true })).items;
}

function GoalDetailBody(props: {
  goal: GoalDetail;
  projects: Array<{ id: string; label: string; is_done: boolean }>;
  allGoals: Array<{ id: string; title: string; status: string }>;
  busy: boolean;
  error: string | null;
  commentDraft: string;
  commentError: string | null;
  showEdit: boolean;
  records: Array<{
    taskId: string;
    taskDate: string;
    durationMinutes: number;
    categoryLabel: string;
    projectLabel: string | null;
    note: string | null;
  }>;
  recordsTotal: number;
  recordsCount: number;
  onToggleEdit: () => void;
  onCommentDraft: (value: string) => void;
  onSendComment: () => void;
  onRun: (action: () => Promise<unknown>) => void;
  onRefresh: () => void;
}) {
  const [resultOperation, setResultOperation] = createSignal<"add" | "set">("add");
  const [resultValue, setResultValue] = createSignal("");
  const [resultDate, setResultDate] = createSignal(localFactDate());
  const [resultProjectId, setResultProjectId] = createSignal("");
  const [resultNote, setResultNote] = createSignal("");
  const [resultPreview, setResultPreview] = createSignal<PreviewState | null>(null);
  const [voidingId, setVoidingId] = createSignal<string | null>(null);
  const [voidReason, setVoidReason] = createSignal("");
  const [stepDraft, setStepDraft] = createSignal("");
  const [editTitle, setEditTitle] = createSignal(props.goal.title);
  const [editDue, setEditDue] = createSignal(props.goal.dueDate);
  const [editDirection, setEditDirection] = createSignal(props.goal.directionId ?? "");
  const [editMotivation, setEditMotivation] = createSignal(props.goal.motivation ?? "");
  const [editNotes, setEditNotes] = createSignal(props.goal.notes ?? "");
  const [linkProjectId, setLinkProjectId] = createSignal("");

  const accent = () => directionAccent(props.goal.directionId);

  const draft = createMemo<ResultAddInput | null>(() => {
    const value = resultValue().trim();
    if (!value || !resultDate() || props.goal.kind !== "number") return null;
    return {
      goalId: props.goal.id,
      expectedRevision: props.goal.revision,
      operation: resultOperation(),
      value,
      factDate: resultDate(),
      projectId: resultProjectId() || null,
      note: resultNote().trim() || null,
    };
  });
  const request = latestPreview(previewPlanningGoalResult, setResultPreview);
  createEffect(() => {
    const input = draft();
    void request(null);
    if (!input) return;
    const timer = setTimeout(() => void request(input), 140);
    onCleanup(() => { clearTimeout(timer); void request(null); });
  });
  const ready = () => {
    const state = resultPreview();
    return state && state.input === draft() && state.preview?.revision === props.goal.revision
      ? state.preview : undefined;
  };
  let retry: { key: string; id: string } | undefined;
  function saveResult() {
    const input = draft();
    const preview = ready();
    if (!input || !preview || props.busy) return;
    const payload = { ...input, value: preview.normalizedValue };
    const key = JSON.stringify(payload);
    if (retry?.key !== key) retry = { key, id: "ui-" + crypto.getRandomValues(new Uint32Array(4)).join("-") };
    const requestId = retry.id;
    props.onRun(async () => {
      try {
        await addPlanningGoalResult({ ...payload, requestId });
        retry = undefined;
        if (input === draft()) {
          setResultValue("");
          setResultNote("");
        }
      } catch (error) {
        if (String(error).includes("STALE_REVISION")) {
          props.onRefresh();
          throw new Error("Цель изменилась. Проверьте обновлённый итог перед сохранением.");
        }
        throw error;
      }
    });
  }

  async function addStep() {
    if (!stepDraft().trim()) return;
    await savePlanningGoalSteps({
      goalId: props.goal.id,
      expectedRevision: props.goal.revision,
      steps: [
        ...props.goal.steps.map((step) => ({ id: step.id, title: step.title, done: step.done })),
        { title: stepDraft().trim(), done: false },
      ],
    });
    setStepDraft("");
    props.onRefresh();
  }

  async function toggleStep(stepId: string, done: boolean) {
    await savePlanningGoalSteps({
      goalId: props.goal.id,
      expectedRevision: props.goal.revision,
      steps: props.goal.steps.map((step) => ({
        id: step.id,
        title: step.title,
        done: step.id === stepId ? done : step.done,
      })),
    });
    props.onRefresh();
  }

  async function renameStep(stepId: string, title: string) {
    if (!title.trim()) return;
    await savePlanningGoalSteps({
      goalId: props.goal.id,
      expectedRevision: props.goal.revision,
      steps: props.goal.steps.map((step) => ({
        id: step.id,
        title: step.id === stepId ? title.trim() : step.title,
        done: step.done,
      })),
    });
    props.onRefresh();
  }

  async function removeStep(stepId: string) {
    await savePlanningGoalSteps({
      goalId: props.goal.id,
      expectedRevision: props.goal.revision,
      steps: props.goal.steps
        .filter((step) => step.id !== stepId)
        .map((step) => ({ id: step.id, title: step.title, done: step.done })),
    });
    props.onRefresh();
  }

  const unlinkedProjects = createMemo(() =>
    props.projects.filter((project) => !props.goal.projectIds.includes(project.id)),
  );

  return (
    <>
      <header class="planning-goal-head" style={{ "--goal-accent": accent() }}>
        <div class="planning-goal-head-top">
          <span class="planning-direction-chip">
            <span class="planning-direction-dot" aria-hidden="true" />
            {directionLabel(props.goal.directionId)}
          </span>
          <span class="planning-status-badge" data-status={props.goal.status}>
            <span aria-hidden="true">{goalStatusSign(props.goal.status)}</span>{" "}
            {goalStatusLabel(props.goal.status)}
          </span>
          <span class="planning-kind-chip">{goalKindLabel(props.goal.kind)}</span>
        </div>
        <h2>{props.goal.title}</h2>
        <p class="planning-goal-deadline">
          Достичь до {props.goal.dueDate} (включительно) · {formatDeadline(props.goal.daysLeft)}
        </p>
        <Show when={props.goal.motivation}>
          <p class="planning-goal-motivation">{props.goal.motivation}</p>
        </Show>
        <div class="planning-goal-head-actions">
          <button type="button" class="record-edit-button" disabled={props.busy}
            onClick={props.onToggleEdit}>
            {props.showEdit ? "Скрыть правку" : "Изменить"}
          </button>
          <Show when={props.goal.status !== "archived"}>
            <Show when={props.goal.state === "open"} fallback={
              <button type="button" class="record-edit-button" disabled={props.busy}
                onClick={() => props.onRun(() => setPlanningGoalState({
                  goalId: props.goal.id, action: "reopen", expectedRevision: props.goal.revision,
                }))}>Переоткрыть</button>
            }>
              <button type="button" class="record-edit-button" disabled={props.busy}
                onClick={() => props.onRun(() => setPlanningGoalState({
                  goalId: props.goal.id, action: "close", expectedRevision: props.goal.revision,
                }))}>Закрыть вручную</button>
            </Show>
            <button type="button" class="record-edit-button" disabled={props.busy}
              onClick={() => props.onRun(() => setPlanningGoalState({
                goalId: props.goal.id, action: "archive", expectedRevision: props.goal.revision,
              }))}>В архив</button>
          </Show>
          <Show when={props.goal.status === "archived"}>
            <button type="button" class="record-edit-button" disabled={props.busy}
              onClick={() => props.onRun(() => setPlanningGoalState({
                goalId: props.goal.id, action: "restore", expectedRevision: props.goal.revision,
              }))}>Восстановить</button>
          </Show>
        </div>
        <Show when={props.error}>
          <p class="planning-error" role="alert">{props.error}</p>
        </Show>
        <Show when={props.showEdit}>
          <div class="planning-form planning-form-inline">
            <label class="field"><span>Название</span>
              <input class="input-field" value={editTitle()}
                onInput={(e) => setEditTitle(e.currentTarget.value)} /></label>
            <label class="field"><span>Достичь до</span>
              <input class="input-field" type="date" value={editDue()}
                onInput={(e) => setEditDue(e.currentTarget.value)} /></label>
            <label class="field"><span>Направление</span>
              <select class="input-field" value={editDirection()}
                onChange={(e) => setEditDirection(e.currentTarget.value)}>
                <option value="">Без направления</option>
                <For each={GOAL_DIRECTIONS}>
                  {(direction) => <option value={direction.id}>{direction.label}</option>}
                </For>
              </select></label>
            <label class="field"><span>Зачем</span>
              <textarea class="input-field textarea-field" rows="2" value={editMotivation()}
                onInput={(e) => setEditMotivation(e.currentTarget.value)} /></label>
            <label class="field"><span>Заметки</span>
              <textarea class="input-field textarea-field" rows="2" value={editNotes()}
                onInput={(e) => setEditNotes(e.currentTarget.value)} /></label>
            <div class="planning-form-actions">
              <button type="button" class="action-button" disabled={props.busy}
                onClick={() => props.onRun(() => import("../../services/tauri/goals").then((m) =>
                  m.updatePlanningGoal({
                    goalId: props.goal.id,
                    expectedRevision: props.goal.revision,
                    title: editTitle(),
                    dueDate: editDue(),
                    directionId: editDirection() || null,
                    motivation: editMotivation(),
                    notes: editNotes(),
                  }),
                ))}>Сохранить изменения</button>
            </div>
          </div>
        </Show>
      </header>

      <div class="planning-goal-summary">
        <div class="planning-stat">
          <span>Прогресс</span>
          <strong>{props.goal.progressPercent}%</strong>
          <div class="planning-progress-track">
            <span class="planning-progress-fill" style={{ width: `${props.goal.progressPercent}%` }} />
          </div>
        </div>
        <Show when={props.goal.kind === "number"}>
          <div class="planning-stat">
            <span>Результат</span>
            <strong>{formatGoalValue(props.goal.currentValue, props.goal.unit)}</strong>
            <small>из {formatGoalValue(props.goal.targetValue, props.goal.unit)}</small>
          </div>
        </Show>
        <Show when={props.goal.kind === "steps"}>
          <div class="planning-stat">
            <span>Шаги</span>
            <strong>{props.goal.stepsDone} / {props.goal.stepsTotal}</strong>
          </div>
        </Show>
        <Show when={props.goal.kind === "minutes"}>
          <div class="planning-stat">
            <span>Время</span>
            <strong>{formatMinutesCompact(props.goal.linkedMinutes)}</strong>
            <small>из {formatMinutesCompact(Number(props.goal.targetValue ?? 0))}</small>
          </div>
        </Show>
        <div class="planning-stat">
          <span>Вложено</span>
          <strong>{formatMinutesCompact(props.goal.linkedMinutes)}</strong>
          <small>записей: {props.goal.linkedRecordCount} · последняя: {props.goal.lastActivityDate ?? "—"}</small>
        </div>
      </div>

      <Show when={props.goal.kind === "number"}>
        <section class="planning-panel">
          <h3>Внести результат</h3>
          <div class="planning-form-grid">
            <label class="field"><span>Действие</span>
              <select class="input-field" value={resultOperation()}
                onChange={(e) => { setResultOperation(e.currentTarget.value as "add" | "set"); }}>
                <option value="add">Прибавить</option>
                <option value="set">Установить значение</option>
              </select></label>
            <label class="field"><span>Значение</span>
              <input class="input-field" inputMode="decimal" value={resultValue()}
                onInput={(e) => { setResultValue(e.currentTarget.value); }} /></label>
            <label class="field"><span>Дата факта</span>
              <input class="input-field" type="date" value={resultDate()}
                onInput={(e) => setResultDate(e.currentTarget.value)} /></label>
            <label class="field"><span>Проект <small>необязательно</small></span>
              <select class="input-field" value={resultProjectId()}
                onChange={(e) => setResultProjectId(e.currentTarget.value)}>
                <option value="">Без проекта</option>
                <For each={props.projects}>
                  {(project) => <option value={project.id}>{project.label}{project.is_done ? " (закрыт)" : ""}</option>}
                </For>
              </select></label>
            <label class="field"><span>Заметка</span>
              <input class="input-field" value={resultNote()}
                onInput={(e) => setResultNote(e.currentTarget.value)} /></label>
          </div>
          <div aria-live="polite">
            <Show when={ready()}>
              {(preview) => (
                <p class="planning-preview">
                  Итог после сохранения: {formatGoalValue(preview().nextValue, props.goal.unit)}
                  <Show when={preview().laterSet}>
                    <br />Более поздний замер определяет итог. Эта запись сохранится в истории.
                  </Show>
                </p>
              )}
            </Show>
            <Show when={resultPreview()?.error}>
              <p role="alert">{resultPreview()?.error}</p>
              <button type="button" class="record-edit-button"
                onClick={() => { props.onRefresh(); void request(draft()); }}>Обновить</button>
            </Show>
          </div>
          <button type="button" class="action-button" disabled={props.busy || !ready()}
            onClick={saveResult}>
            Сохранить результат
          </button>

          <h4>История результатов</h4>
          <Show when={props.goal.results.length === 0}>
            <p class="planning-muted">Результатов пока нет.</p>
          </Show>
          <ul class="planning-list">
            <For each={props.goal.results}>
              {(result) => (
                <li class="planning-list-row" classList={{ "is-voided": Boolean(result.voidedAt) }}>
                  <span>{result.factDate}</span>
                  <strong>
                    {result.operation === "add" ? "+" : "="} {result.amount} {props.goal.unit}
                  </strong>
                  <span>{result.projectLabel ?? "без проекта"}</span>
                  <span>{result.note ?? ""}</span>
                  <Show when={result.voidedAt}>
                    <span class="planning-voided">Отменено: {result.voidReason}</span>
                  </Show>
                  <Show when={!result.voidedAt && props.goal.status !== "archived"}>
                    <Show when={voidingId() === result.id} fallback={
                      <button type="button" class="record-edit-button"
                        onClick={() => setVoidingId(result.id)}>Отменить</button>
                    }>
                      <input class="input-field" placeholder="Причина отмены" value={voidReason()}
                        onInput={(e) => setVoidReason(e.currentTarget.value)} />
                      <button type="button" class="record-edit-button"
                        disabled={!voidReason().trim() || props.busy}
                        onClick={() => props.onRun(() => voidPlanningGoalResult({
                          requestId: `void-${Date.now()}-${Math.random().toString(36).slice(2)}`,
                          goalId: props.goal.id,
                          resultId: result.id,
                          reason: voidReason().trim(),
                          expectedRevision: props.goal.revision,
                        }).then(() => { setVoidingId(null); setVoidReason(""); }))}>
                        Подтвердить</button>
                    </Show>
                  </Show>
                </li>
              )}
            </For>
          </ul>
        </section>
      </Show>

      <Show when={props.goal.kind === "steps"}>
        <section class="planning-panel">
          <h3>Шаги</h3>
          <Show when={props.goal.steps.length === 0}>
            <p class="planning-muted">Добавьте шаги.</p>
          </Show>
          <ul class="planning-step-list">
            <For each={props.goal.steps}>
              {(step) => (
                <li class="planning-step-row">
                  <input type="checkbox" checked={step.done}
                    onChange={(e) => props.onRun(() => toggleStep(step.id, e.currentTarget.checked))} />
                  <input class="input-field" value={step.title}
                    onChange={(e) => props.onRun(() => renameStep(step.id, e.currentTarget.value))} />
                  <button type="button" class="record-edit-button"
                    onClick={() => props.onRun(() => removeStep(step.id))}>Убрать</button>
                </li>
              )}
            </For>
          </ul>
          <div class="planning-inline-row">
            <input class="input-field" placeholder="Новый шаг" value={stepDraft()}
              onInput={(e) => setStepDraft(e.currentTarget.value)} />
            <button type="button" class="record-edit-button"
              disabled={!stepDraft().trim() || props.busy}
              onClick={() => props.onRun(addStep)}>Добавить</button>
          </div>
        </section>
      </Show>

      <Show when={props.goal.kind === "minutes"}>
        <section class="planning-panel">
          <h3>Время из журнала</h3>
          <p class="planning-muted">
            Факт считается только по связанным записям журнала. Ручное добавление минут в обход журнала недоступно.
          </p>
        </section>
      </Show>

      <section class="planning-panel">
        <h3>Связанные проекты</h3>
        <Show when={props.goal.projects.length === 0}>
          <p class="planning-muted">Проекты пока не связаны.</p>
        </Show>
        <ul class="planning-list">
          <For each={props.goal.projects}>
            {(project) => (
              <li class="planning-list-row">
                <strong>{project.label}</strong>
                <span>{project.isDone ? "закрыт" : "активен"}</span>
                <span>{formatMinutesCompact(project.minutes)} с этой целью</span>
                <Show when={project.hasResultContribution}>
                  <span>вклад: {project.resultContribution} {props.goal.unit}</span>
                </Show>
                <button type="button" class="record-edit-button" disabled={props.busy}
                  onClick={() => props.onRun(() => setPlanningProjectGoals({
                    targetId: project.projectId,
                    goalIds: props.goal.projectIds.filter((id) => id !== project.projectId),
                    previousGoalIds: undefined,
                  }))}>Отвязать</button>
              </li>
            )}
          </For>
        </ul>
        <div class="planning-inline-row">
          <select class="input-field" value={linkProjectId()}
            onChange={(e) => setLinkProjectId(e.currentTarget.value)}>
            <option value="">Выбрать проект…</option>
            <For each={unlinkedProjects()}>
              {(project) => <option value={project.id}>{project.label}</option>}
            </For>
          </select>
          <button type="button" class="record-edit-button" disabled={!linkProjectId() || props.busy}
            onClick={() => {
              const projectId = linkProjectId();
              const project = props.projects.find((item) => item.id === projectId);
              if (!project) return;
              props.onRun(async () => {
                const { loadPlanningProjectGoals } = await import("../../services/tauri/goals");
                const existing = await loadPlanningProjectGoals({ projectId });
                await setPlanningProjectGoals({
                  targetId: projectId,
                  goalIds: [...existing, props.goal.id],
                });
              });
              setLinkProjectId("");
            }}>Связать проект</button>
        </div>
      </section>

      <section class="planning-panel">
        <h3>Связанные записи</h3>
        <p class="planning-muted">
          Всего: {formatMinutesCompact(props.recordsTotal)} · записей {props.recordsCount}
        </p>
        <Show when={props.records.length === 0}>
          <p class="planning-muted">Нет связанных записей</p>
        </Show>
        <ul class="planning-list">
          <For each={props.records}>
            {(record) => (
              <li class="planning-list-row">
                <span>{record.taskDate}</span>
                <span>{record.categoryLabel}</span>
                <span>{record.projectLabel ?? "без проекта"}</span>
                <span>{formatMinutesCompact(record.durationMinutes)}</span>
                <span>{record.note ?? ""}</span>
              </li>
            )}
          </For>
        </ul>
      </section>

      <Show when={props.goal.notes}>
        <section class="planning-panel">
          <h3>Заметки</h3>
          <p>{props.goal.notes}</p>
        </section>
      </Show>

      <section class="planning-panel">
        <h3>Комментарии</h3>
        <ul class="planning-comments">
          <For each={props.goal.comments}>
            {(comment) => (
              <li class="planning-comment">
                <strong>{comment.author === "agent" ? "Агент" : "Я"}</strong>
                <span>{new Date(comment.createdAt).toLocaleString("ru-RU")}</span>
                <p>{comment.body}</p>
              </li>
            )}
          </For>
        </ul>
        <div class="planning-inline-row">
          <textarea class="input-field textarea-field" rows="2" placeholder="Комментарий…"
            value={props.commentDraft} onInput={(e) => props.onCommentDraft(e.currentTarget.value)} />
          <button type="button" class="action-button" disabled={!props.commentDraft.trim()}
            onClick={props.onSendComment}>Добавить</button>
        </div>
        <Show when={props.commentError}>
          <p class="planning-error" role="alert">{props.commentError}</p>
        </Show>
      </section>

      <section class="planning-panel">
        <h3>История</h3>
        <ul class="planning-list">
          <For each={props.goal.history}>
            {(item) => (
              <li class="planning-list-row">
                <span>v{item.revision}</span>
                <span>{item.eventKind}</span>
                <span>{item.author}</span>
                <span>{new Date(item.createdAt).toLocaleString("ru-RU")}</span>
              </li>
            )}
          </For>
        </ul>
      </section>
    </>
  );
}
