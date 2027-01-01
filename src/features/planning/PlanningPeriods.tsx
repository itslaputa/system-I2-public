import { For, Index, Show, createMemo, createResource, createSignal } from "solid-js";
import {
  archivePlanningPeriod,
  createPlanningPeriod,
  loadPlanningPeriod,
  loadPlanningProgress,
  updatePlanningPeriod,
  type PeriodCreateInput,
  type PlanningPeriodDetail,
  type PlanningPeriodSummary,
  type TargetInput,
} from "../../services/tauri/planning";
import { loadTaskCategoryTree, type TaskCategoryNode } from "../../services/tauri/taskCategories";
import {
  budgetPreview,
  formatMinutesCompact,
  formatRange,
  periodGroup,
  periodGroupLabel,
  periodStatusLabel,
  reportStatusLabel,
  splitHoursMinutes,
  targetModeLabel,
} from "./planningModel";
import { PlanProgressTab } from "./PlanProgressTab";
import { PlanReportTab } from "./PlanReportTab";
import { PeriodCommentsPanel } from "./PeriodCommentsPanel";
import { TargetDetailsEditor } from "./TargetDetailsEditor";
import { loadTaskProjectList } from "../../services/tauri/taskProjects";

type PlanningPeriodListProps = {
  periods: PlanningPeriodSummary[];
  loading: boolean;
  error: unknown;
  onReload: () => void;
  onOpen: (periodId: string, tab: "plan" | "progress" | "report") => void;
  onCreate: () => void;
};

export function PeriodList(props: PlanningPeriodListProps) {
  const groups = createMemo(() => {
    const buckets: Record<string, PlanningPeriodSummary[]> = {
      now: [],
      upcoming: [],
      past: [],
      archived: [],
    };
    for (const period of props.periods) {
      buckets[periodGroup(period.status)].push(period);
    }
    return buckets;
  });

  return (
    <>
      <Show when={props.loading && props.periods.length === 0}>
        <p class="planning-muted">Загружаю планы…</p>
      </Show>
      <Show when={props.error}>
        <p class="planning-error" role="alert">
          Не удалось загрузить планы.{" "}
          <button type="button" class="record-edit-button" onClick={props.onReload}>
            Повторить
          </button>
        </p>
      </Show>
      <Show when={!props.loading && !props.error && props.periods.length === 0}>
        <div class="planning-empty">
          <p>Планов пока нет.</p>
          <button type="button" class="action-button" onClick={props.onCreate}>
            Создать план
          </button>
        </div>
      </Show>
      <For each={["now", "upcoming", "past", "archived"] as const}>
        {(group) => (
          <Show when={groups()[group].length > 0}>
            <div class="planning-group">
              <h3>{periodGroupLabel(group)}</h3>
              <div class="planning-period-grid">
                <For each={groups()[group]}>
                  {(period) => (
                    <article class="planning-period-card"
                      classList={{ "is-archived": period.status === "archived" }}>
                      <h4>{period.title}</h4>
                      <p class="planning-period-dates">
                        {formatRange(period.startDate, period.endDate)} ·{" "}
                        {period.calendarDays} дн.
                      </p>
                      <div class="planning-period-status-row">
                        <span class="planning-status-badge" data-status={period.status}>
                          {periodStatusLabel(period.status)}
                        </span>
                        <Show when={period.status === "ended" || period.reportStatus === "saved"}>
                          <span class="planning-report-badge" data-report={period.reportStatus}>
                            {reportStatusLabel(period.reportStatus)}
                            {period.latestReportVersion ? ` · v${period.latestReportVersion}` : ""}
                          </span>
                        </Show>
                      </div>
                      <div class="planning-progress-track" aria-hidden="true">
                        <span class="planning-progress-fill"
                          style={{ width: `${period.progressPercent}%` }} />
                      </div>
                      <p class="planning-muted">Прошло времени: {period.progressPercent}%</p>
                      <div class="planning-period-actions">
                        <button type="button" class="record-edit-button"
                          onClick={() => props.onOpen(period.id, "plan")}>План</button>
                        <button type="button" class="record-edit-button"
                          onClick={() => props.onOpen(period.id, "progress")}>Прогресс</button>
                        <button type="button" class="record-edit-button"
                          onClick={() => props.onOpen(period.id, "report")}>Отчёт</button>
                      </div>
                    </article>
                  )}
                </For>
              </div>
            </div>
          </Show>
        )}
      </For>
    </>
  );
}

export function PeriodCreateForm(props: {
  onCancel: () => void;
  onCreated: (period: PlanningPeriodDetail) => void;
}) {
  const [title, setTitle] = createSignal("");
  const [startDate, setStartDate] = createSignal("");
  const [endDate, setEndDate] = createSignal("");
  const [focus, setFocus] = createSignal("");
  const [notes, setNotes] = createSignal("");
  const [useCustomBudget, setUseCustomBudget] = createSignal(false);
  const [availableHours, setAvailableHours] = createSignal("");
  const [reservedHours, setReservedHours] = createSignal("");
  const [items, setItems] = createSignal<Array<{ kind: "priority" | "task"; title: string; dueDate: string; done: boolean }>>([]);
  const [targets, setTargets] = createSignal<TargetInput[]>([]);
  const [error, setError] = createSignal<string | null>(null);
  const [saving, setSaving] = createSignal(false);
  const [categoryTree] = createResource(loadTaskCategoryTree);
  const [projects] = createResource(loadTaskProjectList);
  const [itemTitle, setItemTitle] = createSignal("");
  const [itemKind, setItemKind] = createSignal<"priority" | "task">("priority");

  function addItem() {
    if (!itemTitle().trim()) return;
    setItems([...items(), { kind: itemKind(), title: itemTitle().trim(), dueDate: "", done: false }]);
    setItemTitle("");
  }

  function addTarget() {
    setTargets([
      ...targets(),
      { title: "", mode: "reference", targetMinutes: 3600, categoryId: "", members: [], exclusions: [], weights: [] },
    ]);
  }

  function updateTarget(index: number, patch: Partial<TargetInput>) {
    setTargets(targets().map((target, i) => (i === index ? { ...target, ...patch } : target)));
  }

  function removeTarget(index: number) {
    setTargets(targets().filter((_, i) => i !== index));
  }

  const calendarDays = createMemo(() => {
    if (!startDate() || !endDate()) return 0;
    const start = new Date(`${startDate()}T00:00:00`);
    const end = new Date(`${endDate()}T00:00:00`);
    if (Number.isNaN(start.getTime()) || Number.isNaN(end.getTime())) return 0;
    return Math.max(0, Math.round((end.getTime() - start.getTime()) / 86400000) + 1);
  });

  const preview = createMemo(() =>
    budgetPreview({
      calendarDays: calendarDays(),
      availableMinutes: useCustomBudget()
        ? Math.round(Number(availableHours() || 0) * 60)
        : null,
      reservedMinutes: Math.round(Number(reservedHours() || 0) * 60),
      baseTargets: targets()
        .filter((target) => target.categoryId)
        .map((target) => ({ mode: target.mode, targetMinutes: Number(target.targetMinutes || 0) })),
    }),
  );

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (saving()) return;
    if (!title().trim()) { setError("Укажи название плана."); return; }
    if (!startDate() || !endDate()) { setError("Укажи начало и последний день периода."); return; }
    if (endDate() < startDate()) { setError("Последний день не может быть раньше начала."); return; }
    setSaving(true);
    setError(null);
    try {
      const payload: PeriodCreateInput = {
        title: title().trim(),
        startDate: startDate(),
        endDate: endDate(),
        focus: focus().trim() || null,
        notes: notes().trim() || null,
        availableMinutes: useCustomBudget()
          ? Math.round(Number(availableHours() || 0) * 60)
          : null,
        reservedMinutes: Math.round(Number(reservedHours() || 0) * 60),
        items: items().map((item) => ({
          kind: item.kind,
          title: item.title,
          dueDate: item.dueDate || null,
          done: item.done,
        })),
        targets: targets().map((target) => ({
          ...target,
          targetMinutes: Math.round(Number(target.targetMinutes || 0)),
          categoryId: target.categoryId || null,
        })),
      };
      const created = await createPlanningPeriod(payload);
      props.onCreated(created);
    } catch (submitError) {
      setError(submitError instanceof Error ? submitError.message : String(submitError));
    } finally {
      setSaving(false);
    }
  }

  const flatCategories = createMemo(() => {
    const result: Array<{ id: string; label: string }> = [];
    const walk = (nodes: TaskCategoryNode[], prefix: string) => {
      for (const node of nodes) {
        const label = prefix ? `${prefix} / ${node.label}` : node.label;
        result.push({ id: node.id, label });
        if (node.children) walk(node.children, label);
      }
    };
    walk(categoryTree() ?? [], "");
    return result;
  });

  return (
    <form class="planning-form planning-plan-form" onSubmit={submit} aria-label="Создать план">
      <h3>Новый план</h3>
      <div class="planning-form-grid">
        <label class="field"><span>Название</span>
          <input class="input-field" value={title()}
            onInput={(e) => setTitle(e.currentTarget.value)} /></label>
        <label class="field"><span>Начало</span>
          <input class="input-field" type="date" value={startDate()}
            onInput={(e) => setStartDate(e.currentTarget.value)} /></label>
        <label class="field"><span>Последний день (включительно)</span>
          <input class="input-field" type="date" value={endDate()}
            onInput={(e) => setEndDate(e.currentTarget.value)} /></label>
        <label class="field"><span>Резерв, часов</span>
          <input class="input-field" inputMode="decimal" value={reservedHours()}
            onInput={(e) => setReservedHours(e.currentTarget.value)} /></label>
      </div>
      <label class="journal-completion">
        <input type="checkbox" checked={useCustomBudget()}
          onChange={(e) => setUseCustomBudget(e.currentTarget.checked)} />
        Задать доступное время вручную
      </label>
      <Show when={useCustomBudget()}>
        <label class="field"><span>Доступно, часов</span>
          <input class="input-field" inputMode="decimal" value={availableHours()}
            onInput={(e) => setAvailableHours(e.currentTarget.value)} /></label>
      </Show>
      <div class="planning-budget-preview">
        <span>Календарная ёмкость: {formatMinutesCompact(preview().calendarMinutes)}</span>
        <span>Доступно: {formatMinutesCompact(preview().effectiveAvailable)}</span>
        <span>Минимумы и ориентиры: {formatMinutesCompact(preview().committed)}</span>
        <span>Остаток: {formatMinutesCompact(preview().free)}</span>
        <Show when={preview().deficit > 0}>
          <strong class="planning-error">Дефицит: {formatMinutesCompact(preview().deficit)}</strong>
        </Show>
      </div>
      <label class="field"><span>Фокус</span>
        <textarea class="input-field textarea-field" rows="2" value={focus()}
          onInput={(e) => setFocus(e.currentTarget.value)} /></label>
      <label class="field"><span>Заметки</span>
        <textarea class="input-field textarea-field" rows="2" value={notes()}
          onInput={(e) => setNotes(e.currentTarget.value)} /></label>

      <div class="planning-section">
        <h4>Приоритеты и задачи</h4>
        <ul class="planning-list">
          <For each={items()}>
            {(item, index) => (
              <li class="planning-list-row">
                <span>{item.kind === "priority" ? "Приоритет" : "Задача"}</span>
                <span>{item.title}</span>
                <input class="input-field" type="date" min={startDate()} max={endDate()}
                  value={item.dueDate}
                  onInput={(e) => setItems(items().map((it, i) =>
                    i === index() ? { ...it, dueDate: e.currentTarget.value } : it))} />
                <button type="button" class="record-edit-button"
                  onClick={() => setItems(items().filter((_, i) => i !== index()))}>Убрать</button>
              </li>
            )}
          </For>
        </ul>
        <div class="planning-inline-row">
          <select class="input-field" value={itemKind()}
            onChange={(e) => setItemKind(e.currentTarget.value as "priority" | "task")}>
            <option value="priority">Приоритет</option>
            <option value="task">Задача</option>
          </select>
          <input class="input-field" placeholder="Название пункта" value={itemTitle()}
            onInput={(e) => setItemTitle(e.currentTarget.value)} />
          <button type="button" class="record-edit-button" onClick={addItem}>Добавить</button>
        </div>
      </div>

      <div class="planning-section">
        <h4>Нормативы времени</h4>
        <ul class="planning-list">
          <Index each={targets()}>
            {(target, index) => (
              <li class="planning-target-edit">
                <input class="input-field" placeholder="Название" value={target().title}
                  onInput={(e) => updateTarget(index, { title: e.currentTarget.value })} />
                <select class="input-field" value={target().mode}
                  onChange={(e) => updateTarget(index, { mode: e.currentTarget.value as TargetInput["mode"] })}>
                  <option value="minimum">Минимум</option>
                  <option value="maximum">Максимум</option>
                  <option value="reference">Ориентир</option>
                </select>
                <select class="input-field" value={target().categoryId ?? ""}
                  onChange={(e) => updateTarget(index, { categoryId: e.currentTarget.value })}>
                  <option value="">— группа —</option>
                  <For each={flatCategories()}>
                    {(category) => <option value={category.id}>{category.label}</option>}
                  </For>
                </select>
                <input class="input-field" inputMode="numeric" placeholder="минут"
                  value={String(target().targetMinutes)}
                  onInput={(e) => updateTarget(index, { targetMinutes: Number(e.currentTarget.value) })} />
                <Show when={!target().categoryId}>
                  <input class="input-field" placeholder="Индексы участников через запятую"
                    value={(target().members ?? []).join(",")}
                    onInput={(e) => updateTarget(index, {
                      members: e.currentTarget.value.split(",").map((v) => v.trim()).filter(Boolean),
                    })} />
                </Show>
                <button type="button" class="record-edit-button"
                  onClick={() => removeTarget(index)}>Убрать</button>
                <TargetDetailsEditor
                  target={target()}
                  periodStart={startDate()}
                  periodEnd={endDate()}
                  categories={flatCategories()}
                  projects={(projects() ?? []).map((project) => ({ id: project.id, label: project.label }))}
                  onChange={(patch) => updateTarget(index, patch)}
                />
              </li>
            )}
          </Index>
        </ul>
        <button type="button" class="record-edit-button" onClick={addTarget}>
          Добавить норматив
        </button>
      </div>

      <Show when={error()}>
        <p class="planning-error" role="alert">{error()}</p>
      </Show>
      <div class="planning-form-actions">
        <button type="submit" class="action-button" disabled={saving()}>
          {saving() ? "Сохраняю…" : "Создать план"}
        </button>
        <button type="button" class="record-edit-button" disabled={saving()} onClick={props.onCancel}>
          Отмена
        </button>
      </div>
    </form>
  );
}

type PeriodDetailProps = {
  periodId: string;
  initialTab: "plan" | "progress" | "report";
  onBack: () => void;
  onChanged: () => void;
};

export function PeriodDetailView(props: PeriodDetailProps) {
  const [detail, { refetch }] = createResource(
    () => props.periodId,
    (periodId) => loadPlanningPeriod({ periodId }),
  );
  const [activeTab, setActiveTab] = createSignal<"plan" | "progress" | "report">(props.initialTab);
  const [error, setError] = createSignal<string | null>(null);
  const [busy, setBusy] = createSignal(false);

  async function refresh() {
    await refetch();
    props.onChanged();
  }

  return (
    <section class="planning-period-detail" aria-label="План">
      <button type="button" class="record-edit-button planning-back" onClick={props.onBack}>
        ← К списку планов
      </button>
      <Show when={detail.loading && !detail()}>
        <p class="planning-muted">Загружаю план…</p>
      </Show>
      <Show when={detail.error}>
        <p class="planning-error" role="alert">
          Не удалось загрузить план.{" "}
          <button type="button" class="record-edit-button" onClick={() => void refetch()}>
            Повторить
          </button>
        </p>
      </Show>
      <Show when={detail()}>
        {(period) => (
          <>
            <header class="planning-period-head">
              <div>
                <h2>{period().title}</h2>
                <p class="planning-period-dates">
                  {formatRange(period().startDate, period().endDate)} · {period().calendarDays} дн. ·{" "}
                  {periodStatusLabel(period().status)}
                </p>
              </div>
              <div class="planning-period-head-actions">
                <Show when={period().status !== "archived"}>
                  <button type="button" class="record-edit-button" disabled={busy()}
                    onClick={async () => {
                      setBusy(true);
                      setError(null);
                      try {
                        await archivePlanningPeriod({
                          periodId: period().id,
                          archived: true,
                          expectedRevision: period().revision,
                        });
                        await refresh();
                      } catch (e) {
                        setError(e instanceof Error ? e.message : String(e));
                      } finally {
                        setBusy(false);
                      }
                    }}>В архив</button>
                </Show>
                <Show when={period().status === "archived"}>
                  <button type="button" class="record-edit-button" disabled={busy()}
                    onClick={async () => {
                      setBusy(true);
                      setError(null);
                      try {
                        await archivePlanningPeriod({
                          periodId: period().id,
                          archived: false,
                          expectedRevision: period().revision,
                        });
                        await refresh();
                      } catch (e) {
                        setError(e instanceof Error ? e.message : String(e));
                      } finally {
                        setBusy(false);
                      }
                    }}>Восстановить</button>
                </Show>
              </div>
            </header>
            <Show when={error()}>
              <p class="planning-error" role="alert">{error()}</p>
            </Show>
            <nav class="planning-tabs" aria-label="Вкладки плана">
              <button type="button" class="planning-tab"
                classList={{ "is-active": activeTab() === "plan" }}
                onClick={() => setActiveTab("plan")}>План</button>
              <button type="button" class="planning-tab"
                classList={{ "is-active": activeTab() === "progress" }}
                onClick={() => setActiveTab("progress")}>Прогресс</button>
              <button type="button" class="planning-tab"
                classList={{ "is-active": activeTab() === "report" }}
                onClick={() => setActiveTab("report")}>Отчёт</button>
            </nav>
            <Show when={activeTab() === "plan"}>
              <PlanTab period={period()} onRefresh={refresh} />
            </Show>
            <Show when={activeTab() === "progress"}>
              <PlanProgressTab period={period()} />
            </Show>
            <Show when={activeTab() === "report"}>
              <PlanReportTab period={period()} onRefresh={refresh} />
            </Show>
          </>
        )}
      </Show>
    </section>
  );
}

function PlanTab(props: { period: PlanningPeriodDetail; onRefresh: () => Promise<void> }) {
  const [categoryTree] = createResource(loadTaskCategoryTree);
  const [projects] = createResource(loadTaskProjectList);
  const flatCategories = createMemo(() => {
    const result: Array<{ id: string; label: string }> = [];
    const walk = (nodes: TaskCategoryNode[], prefix: string) => {
      for (const node of nodes) {
        const label = prefix ? `${prefix} / ${node.label}` : node.label;
        result.push({ id: node.id, label });
        if (node.children) walk(node.children, label);
      }
    };
    walk(categoryTree() ?? [], "");
    return result;
  });
  const [progress] = createResource(
    () => ({ periodId: props.period.id, revision: props.period.revision }),
    (input) => loadPlanningProgress({ periodId: input.periodId }),
  );
  const [saving, setSaving] = createSignal(false);
  const [editError, setEditError] = createSignal<string | null>(null);
  const [showEdit, setShowEdit] = createSignal(false);
  const [editTitle, setEditTitle] = createSignal(props.period.title);
  const [editStart, setEditStart] = createSignal(props.period.startDate);
  const [editEnd, setEditEnd] = createSignal(props.period.endDate);
  const [editFocus, setEditFocus] = createSignal(props.period.focus ?? "");
  const [editNotes, setEditNotes] = createSignal(props.period.notes ?? "");
  const [editAvailable, setEditAvailable] = createSignal(
    props.period.availableMinutes === null ? "" : String(splitHoursMinutes(props.period.availableMinutes).hours),
  );
  const [editReserved, setEditReserved] = createSignal(
    String(splitHoursMinutes(props.period.reservedMinutes).hours),
  );
  const [customBudget, setCustomBudget] = createSignal(props.period.availableMinutes !== null);
  const [draftItems, setDraftItems] = createSignal(
    props.period.items.map((item) => ({
      kind: item.kind, title: item.title, dueDate: item.dueDate ?? "", done: item.done,
    })),
  );
  const [draftTargets, setDraftTargets] = createSignal<TargetInput[]>(
    props.period.targets.map((target) => ({
      title: target.title,
      mode: target.mode,
      targetMinutes: target.targetMinutes,
      categoryId: target.categoryId,
      notes: target.notes,
      unresolvedRule: target.unresolvedRule,
      members: target.isGroup ? target.members : [],
      exclusions: target.exclusions,
      weights: target.weights,
    })),
  );

  const locked = () => props.period.locked;

  async function savePlan() {
    setSaving(true);
    setEditError(null);
    try {
      await updatePlanningPeriod({
        periodId: props.period.id,
        expectedRevision: props.period.revision,
        title: editTitle().trim(),
        startDate: editStart(),
        endDate: editEnd(),
        focus: editFocus().trim() || null,
        notes: editNotes().trim() || null,
        availableMinutes: customBudget() ? Math.round(Number(editAvailable() || 0) * 60) : null,
        reservedMinutes: Math.round(Number(editReserved() || 0) * 60),
        items: draftItems().map((item) => ({
          kind: item.kind,
          title: item.title,
          dueDate: item.dueDate || null,
          done: item.done,
        })),
        targets: draftTargets().map((target) => ({
          ...target,
          targetMinutes: Math.round(Number(target.targetMinutes || 0)),
          categoryId: target.categoryId || null,
        })),
      });
      setShowEdit(false);
      await props.onRefresh();
    } catch (error) {
      setEditError(error instanceof Error ? error.message : String(error));
    } finally {
      setSaving(false);
    }
  }

  return (
    <div class="planning-tab-body">
      <Show when={locked()}>
        <p class="planning-panel planning-locked-note">
          Отчёт зафиксирован. План доступен для чтения; для исправлений откройте вкладку «Отчёт» и нажмите «Открыть для уточнения».
        </p>
      </Show>
      <section class="planning-panel">
        <div class="planning-panel-head">
          <h3>Условия плана</h3>
          <Show when={!locked()}>
            <button type="button" class="record-edit-button" onClick={() => setShowEdit(!showEdit())}>
              {showEdit() ? "Скрыть" : "Редактировать"}
            </button>
          </Show>
        </div>
        <Show when={!showEdit()} fallback={
          <div class="planning-form">
            <div class="planning-form-grid">
              <label class="field"><span>Название</span>
                <input class="input-field" value={editTitle()}
                  onInput={(e) => setEditTitle(e.currentTarget.value)} /></label>
              <label class="field"><span>Начало</span>
                <input class="input-field" type="date" value={editStart()}
                  onInput={(e) => setEditStart(e.currentTarget.value)} /></label>
              <label class="field"><span>Последний день</span>
                <input class="input-field" type="date" value={editEnd()}
                  onInput={(e) => setEditEnd(e.currentTarget.value)} /></label>
              <label class="field"><span>Резерв, часов</span>
                <input class="input-field" value={editReserved()}
                  onInput={(e) => setEditReserved(e.currentTarget.value)} /></label>
            </div>
            <label class="journal-completion">
              <input type="checkbox" checked={customBudget()}
                onChange={(e) => setCustomBudget(e.currentTarget.checked)} />
              Доступное время вручную
            </label>
            <Show when={customBudget()}>
              <label class="field"><span>Доступно, часов</span>
                <input class="input-field" value={editAvailable()}
                  onInput={(e) => setEditAvailable(e.currentTarget.value)} /></label>
            </Show>
            <label class="field"><span>Фокус</span>
              <textarea class="input-field textarea-field" rows="2" value={editFocus()}
                onInput={(e) => setEditFocus(e.currentTarget.value)} /></label>
            <label class="field"><span>Заметки</span>
              <textarea class="input-field textarea-field" rows="2" value={editNotes()}
                onInput={(e) => setEditNotes(e.currentTarget.value)} /></label>
            <h4>Приоритеты и задачи</h4>
            <ul class="planning-list">
              <For each={draftItems()}>
                {(item, index) => (
                  <li class="planning-list-row">
                    <span>{item.kind === "priority" ? "Приоритет" : "Задача"}</span>
                    <input class="input-field" value={item.title}
                      onInput={(e) => setDraftItems(draftItems().map((it, i) =>
                        i === index() ? { ...it, title: e.currentTarget.value } : it))} />
                    <input class="input-field" type="date" min={editStart()} max={editEnd()}
                      value={item.dueDate}
                      onInput={(e) => setDraftItems(draftItems().map((it, i) =>
                        i === index() ? { ...it, dueDate: e.currentTarget.value } : it))} />
                    <input type="checkbox" checked={item.done}
                      onChange={(e) => setDraftItems(draftItems().map((it, i) =>
                        i === index() ? { ...it, done: e.currentTarget.checked } : it))} />
                    <button type="button" class="record-edit-button"
                      onClick={() => setDraftItems(draftItems().filter((_, i) => i !== index()))}>Убрать</button>
                  </li>
                )}
              </For>
            </ul>
            <div class="planning-inline-row">
              <button type="button" class="record-edit-button"
                onClick={() => setDraftItems([...draftItems(), { kind: "priority", title: "", dueDate: "", done: false }])}>
                + Приоритет</button>
              <button type="button" class="record-edit-button"
                onClick={() => setDraftItems([...draftItems(), { kind: "task", title: "", dueDate: "", done: false }])}>
                + Задача</button>
            </div>
            <h4>Нормативы</h4>
            <ul class="planning-list">
              <Index each={draftTargets()}>
                {(target, index) => (
                  <li class="planning-target-edit">
                    <input class="input-field" value={target().title}
                      onInput={(e) => setDraftTargets(draftTargets().map((t, i) =>
                        i === index ? { ...t, title: e.currentTarget.value } : t))} />
                    <select class="input-field" value={target().mode}
                      onChange={(e) => setDraftTargets(draftTargets().map((t, i) =>
                        i === index ? { ...t, mode: e.currentTarget.value as TargetInput["mode"] } : t))}>
                      <option value="minimum">Минимум</option>
                      <option value="maximum">Максимум</option>
                      <option value="reference">Ориентир</option>
                    </select>
                    <input class="input-field" inputMode="numeric" value={String(target().targetMinutes)}
                      onInput={(e) => setDraftTargets(draftTargets().map((t, i) =>
                        i === index ? { ...t, targetMinutes: Number(e.currentTarget.value) } : t))} />
                    <button type="button" class="record-edit-button"
                      onClick={() => setDraftTargets(draftTargets().filter((_, i) => i !== index))}>Убрать</button>
                    <TargetDetailsEditor
                      target={target()}
                      periodStart={editStart()}
                      periodEnd={editEnd()}
                      categories={flatCategories()}
                      projects={(projects() ?? []).map((project) => ({ id: project.id, label: project.label }))}
                      onChange={(patch) => setDraftTargets(draftTargets().map((t, i) =>
                        i === index ? { ...t, ...patch } : t))}
                    />
                  </li>
                )}
              </Index>
            </ul>
            <Show when={editError()}>
              <p class="planning-error" role="alert">{editError()}</p>
            </Show>
            <div class="planning-form-actions">
              <button type="button" class="action-button" disabled={saving()} onClick={() => void savePlan()}>
                {saving() ? "Сохраняю…" : "Сохранить план"}
              </button>
              <button type="button" class="record-edit-button" disabled={saving()}
                onClick={() => setShowEdit(false)}>Отмена</button>
            </div>
          </div>
        }>
          <dl class="planning-definition-list">
            <div><dt>Фокус</dt><dd>{props.period.focus ?? "—"}</dd></div>
            <div><dt>Заметки</dt><dd>{props.period.notes ?? "—"}</dd></div>
            <div>
              <dt>Бюджет</dt>
              <dd>
                Доступно {formatMinutesCompact(progress()?.budget.effectiveAvailableMinutes ?? props.period.effectiveAvailableMinutes)},
                резерв {formatMinutesCompact(props.period.reservedMinutes)},
                нормативы {formatMinutesCompact(progress()?.budget.committedMinutes ?? 0)},
                остаток {formatMinutesCompact(progress()?.budget.freeMinutes ?? 0)}
              </dd>
            </div>
            <div><dt>Ревизия</dt><dd>v{props.period.revision}</dd></div>
          </dl>
        </Show>
      </section>

      <section class="planning-panel">
        <h3>Приоритеты и задачи</h3>
        <Show when={props.period.items.length === 0}>
          <p class="planning-muted">Пунктов пока нет.</p>
        </Show>
        <ul class="planning-list">
          <For each={props.period.items}>
            {(item) => (
              <li class="planning-list-row">
                <input type="checkbox" checked={item.done} disabled />
                <span>{item.kind === "priority" ? "Приоритет" : "Задача"}</span>
                <strong>{item.title}</strong>
                <span>{item.dueDate ?? "срок: конец периода"}</span>
              </li>
            )}
          </For>
        </ul>
      </section>

      <section class="planning-panel">
        <h3>Нормативы и бюджет</h3>
        <Show when={props.period.targets.length === 0}>
          <p class="planning-muted">Нормативов нет — весь факт будет вне нормативов.</p>
        </Show>
        <ul class="planning-list">
          <For each={props.period.targets}>
            {(target) => (
              <li class="planning-list-row">
                <strong>{target.title}</strong>
                <span>{targetModeLabel(target.mode)}</span>
                <span>{formatMinutesCompact(target.targetMinutes)}</span>
                <span>{target.isGroup ? `группа из ${target.members.length}` : `категория ${target.categoryId}`}</span>
                <Show when={target.exclusions.length > 0}>
                  <span>исключения: {target.exclusions.map((item) => `${item.kind}:${item.referenceId}`).join(", ")}</span>
                </Show>
                <Show when={target.weights.length > 0}>
                  <span>
                    веса: {target.weights.filter((w) => w.kind === "weekday").map((w) => `${w.dayKey}=${w.weight}`).join(" ") || "—"}
                    {target.weights.some((w) => w.kind === "date")
                      ? ` · даты: ${target.weights.filter((w) => w.kind === "date").map((w) => `${w.dayKey}=${w.weight}`).join(" ")}`
                      : ""}
                  </span>
                </Show>
                <Show when={target.unresolvedRule}>
                  <span class="planning-warning-text">условие: {target.unresolvedRule}</span>
                </Show>
              </li>
            )}
          </For>
        </ul>
      </section>

      <PeriodCommentsPanel periodId={props.period.id} section="plan" title="Комментарии к плану" />
    </div>
  );
}
