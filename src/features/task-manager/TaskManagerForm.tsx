import {
  For,
  Match,
  Show,
  Switch,
  createEffect,
  on,
  createMemo,
  createResource,
  createSignal,
  onCleanup,
  onMount,
} from "solid-js";
import {
  buildTaskCategoryLabelMap,
  loadTaskCategoryTree,
} from "../../services/tauri/taskCategories";
import { loadProjectCategoryList } from "../../services/tauri/projectCategories";
import {
  createTaskRecord,
  loadTaskRecords,
  type RelationshipMetadataInput,
  type TaskRecord,
} from "../../services/tauri/taskRecords";
import {
  loadActiveInteractionTypes,
  loadActiveRelationshipPeople,
} from "../../services/tauri/relationships";
import { newTaskDurationError } from "../../utils/dailyTime";
import {
  formatTaskEntryDate,
  parseTaskDurationToMinutes,
} from "./taskManagerFormatting";
import TaskCategoryField, {
  type TaskCategorySelection,
} from "./TaskCategoryField";
import TaskProjectField, {
  type TaskProjectSelection,
} from "./TaskProjectField";
import ProjectCatalogWorkspace from "./ProjectCatalogWorkspace";
import ProjectCategoryEditor from "../settings/ProjectCategoryEditor";
import type { AppPage } from "../../app/routes";
import TaskRecordInlineEditor from "./TaskRecordInlineEditor";
import RelationshipTaskFields from "./RelationshipTaskFields";
import { isRelationshipRootCategory } from "./relationshipCategoryRules";
import { canUseProjectsInCategory, createSelection } from "./taskCategorySelection";
import { isRelationshipReferenceDataUnavailable } from "./relationshipReferenceState";
import { describeTaskSaveError, isRepeatedEmptySubmit } from "./taskSubmitFeedback";
import {
  applyTaskCategorySelection,
  applyTaskProjectSelection,
  resetTaskDraftAfterSuccessfulSave,
  type TaskDraftState,
} from "./taskDraftState";
import {
  GoalPicker,
  applyProjectToGoalDraft,
  clearGoalDraft,
  emptyGoalDraft,
  goalDraftSelection,
  removeGoalFromDraft,
  toggleGoalInDraft,
  type GoalDraftState,
} from "./GoalPicker";

type TaskDraftPayload = {
  categoryId: string;
  projectId: string | null;
  actionId?: string;
  taskDate: string;
  durationMinutes: number;
  isProjectClosingTask: boolean;
  note: string | null;
  relationship?: RelationshipMetadataInput;
  goalIds?: string[];
};

type SubmitFeedback = {
  tone: "idle" | "success" | "error";
  title: string;
  detail: string;
};

function getTodayDateString() {
  const currentDate = new Date();
  const year = currentDate.getFullYear();
  const month = String(currentDate.getMonth() + 1).padStart(2, "0");
  const day = String(currentDate.getDate()).padStart(2, "0");

  return `${year}-${month}-${day}`;
}

function TaskManagerForm(props: { projects: boolean; visible: boolean; onNavigate: (page: AppPage) => void }) {
  const today = getTodayDateString();
  const [showProjectTypes, setShowProjectTypes] = createSignal(false);
  const [categorySelection, setCategorySelection] =
    createSignal<TaskCategorySelection | null>(null);
  const [projectSelection, setProjectSelection] =
    createSignal<TaskProjectSelection | null>(null);
  const [actionId, setActionId] = createSignal("");
  const [entryDate, setEntryDate] = createSignal(today);
  const [durationInput, setDurationInput] = createSignal("");
  const [noteInput, setNoteInput] = createSignal("");
  const [shouldEndProject, setShouldEndProject] = createSignal(false);
  const [goalDraft, setGoalDraft] = createSignal<GoalDraftState>(emptyGoalDraft());
  const [selectedRelationshipPersonIds, setSelectedRelationshipPersonIds] =
    createSignal<string[]>([]);
  const [selectedInteractionTypeId, setSelectedInteractionTypeId] = createSignal<string | null>(null);
  const [isSubmitting, setIsSubmitting] = createSignal(false);
  let lastSuccessfulSaveAt: number | null = null;
  const [recentTasks, { refetch: refetchRecentTasks }] =
    createResource(loadTaskRecords);
  const [projectCategories, { refetch: refetchProjectCategories }] = createResource(loadProjectCategoryList);
  const [categoryTree, { refetch: refetchTree }] = createResource(loadTaskCategoryTree);
  const [relationshipPeople, { refetch: refetchPeople }] = createResource(loadActiveRelationshipPeople);
  const [interactionTypes, { refetch: refetchInteractions }] = createResource(loadActiveInteractionTypes);
  const [editingTaskId, setEditingTaskId] = createSignal<string | null>(null);

  // The MCP process may have changed the same journal while the window was inactive.
  // Replacing a row during inline editing would discard the unsaved draft.
  function refreshJournal() {
    if (!props.visible || props.projects || editingTaskId() || isSubmitting()) return;
    void refetchProjectCategories();
    void refetchRecentTasks();
    void refetchTree();
    void refetchPeople();
    void refetchInteractions();
  }
  onMount(() => {
    window.addEventListener("focus", refreshJournal);
    onCleanup(() => window.removeEventListener("focus", refreshJournal));
  });
  createEffect(on(() => props.visible && !props.projects, (visible) => {
    if (visible) refreshJournal();
  }, { defer: true }));
  const currentTree = () => categoryTree.error ? [] : categoryTree() ?? [];
  const currentProjectTypes = () => projectCategories.error ? [] : projectCategories() ?? [];
  const currentPeople = () => relationshipPeople.error ? [] : relationshipPeople() ?? [];
  const currentInteractions = () => interactionTypes.error ? [] : interactionTypes() ?? [];
  const categoryLabelMap = createMemo(() =>
    buildTaskCategoryLabelMap(currentTree()),
  );
  const selectedRootId = () => categorySelection()?.pathIds[0];
  const canChooseProject = () => canUseProjectsInCategory(selectedRootId());
  const projectActions = createMemo(() => {
    const type = currentProjectTypes().find((item) =>
      item.id === projectSelection()?.projectCategoryId && !item.isArchived,
    );
    return (type?.actions ?? []).filter((action) => !action.isArchived);
  });
  const dayTasks = createMemo(() => recentTasks.error ? [] : (recentTasks() ?? []).filter((task) => task.date === entryDate()));
  const dayMinutes = createMemo(() => dayTasks().reduce((total, task) => total + task.time_length, 0));
  const [submitFeedback, setSubmitFeedback] = createSignal<SubmitFeedback>({
    tone: "idle",
    title: "No task has been saved yet.",
    detail: "The next saved task will appear here.",
  });

  function getTaskDraftState(): TaskDraftState {
    return {
      categorySelection: categorySelection(),
      projectSelection: projectSelection(),
      shouldEndProject: shouldEndProject(),
      durationInput: durationInput(),
      noteInput: noteInput(),
      goalDraft: goalDraft(),
    };
  }

  function applyTaskDraftState(state: TaskDraftState) {
    setCategorySelection(state.categorySelection);
    setProjectSelection(state.projectSelection);
    setShouldEndProject(state.shouldEndProject);
    setDurationInput(state.durationInput);
    setNoteInput(state.noteInput);
    setGoalDraft(state.goalDraft);
  }

  function handleCategorySelection(selection: TaskCategorySelection) {
    const next = applyTaskCategorySelection(getTaskDraftState(), selection);
    if (!next.projectSelection) setActionId("");
    applyTaskDraftState(next);
    setSelectedRelationshipPersonIds([]);
    setSelectedInteractionTypeId(null);
  }

  function handleProjectSelection(selection: TaskProjectSelection | null) {
    if (selection && !selection.allowedCategoryIds?.includes(selectedRootId() ?? "")) {
      const fallback = currentTree().find((root) =>
        selection.allowedCategoryIds?.includes(root.id) && !root.isArchivedForNewTasks,
      );
      if (!fallback) return;
      handleCategorySelection(createSelection([fallback]));
    }
    if (selection?.id !== projectSelection()?.id) setActionId("");
    const nextState = applyTaskProjectSelection(getTaskDraftState(), selection);
    nextState.goalDraft = applyProjectToGoalDraft(
      nextState.goalDraft,
      selection?.id ?? null,
      selection?.goalIds ?? [],
    );
    applyTaskDraftState(nextState);
  }

  const formatTaskCategoryLabel = (categoryId: string) =>
    categoryLabelMap().get(categoryId) ?? categoryId;

  function displayDuration(minutes: number) {
    if (minutes < 60) return minutes + " мин";
    const hours = Math.floor(minutes / 60);
    const rest = minutes % 60;
    return hours + " ч" + (rest ? " " + rest + " мин" : "");
  }

  function describeRecord(task: TaskRecord) {
    const type = currentProjectTypes().find((item) => item.id === task.project_context?.project_type_id);
    const action = type?.actions?.find((item) => item.id === task.project_context?.action_id);
    return [
      formatTaskCategoryLabel(task.category_id),
      task.note && task.project_label,
      action?.label,
      task.relationship?.interaction_type.label,
      task.relationship?.participants.map((person) => person.name).join(", "),
    ].filter(Boolean).join(" · ");
  }
  const formattedEntryDate = () => formatTaskEntryDate(entryDate());
  const normalizedNote = () => {
    const trimmedNote = noteInput().trim();
    return trimmedNote.length > 0 ? trimmedNote : null;
  };
  const normalizedDurationMinutes = () =>
    parseTaskDurationToMinutes(durationInput());
  const hasDurationInput = () => durationInput().trim().length > 0;
  const durationLimitError = createMemo(() =>
    newTaskDurationError(normalizedDurationMinutes(), dayMinutes()),
  );
  const normalizedTaskPayload = () => {
    const selectedCategory = categorySelection();
    const minutes = normalizedDurationMinutes();

    if (!selectedCategory || minutes === null || !hasDurationInput()) {
      return null;
    }

    const relationshipMode = isRelationshipRootCategory(selectedCategory.id);
    if (relationshipMode) {
      const interactionTypeId = selectedInteractionTypeId();
      const personIds = selectedRelationshipPersonIds();
      if (
        relationshipPeople.loading ||
        interactionTypes.loading ||
        relationshipPeople.error ||
        interactionTypes.error ||
        currentPeople().length === 0 ||
        currentInteractions().length === 0 ||
        !interactionTypeId ||
        personIds.length === 0
      ) {
        return null;
      }
      return {
        categoryId: selectedCategory.id,
        projectId: null,
        taskDate: entryDate(),
        durationMinutes: minutes,
        isProjectClosingTask: false,
        note: normalizedNote(),
        relationship: { interactionTypeId, personIds },
        goalIds: goalDraftSelection(goalDraft()),
      } satisfies TaskDraftPayload;
    }

    return {
      categoryId: selectedCategory.id,
      projectId: projectSelection()?.id ?? null,
      actionId: actionId() || undefined,
      taskDate: entryDate(),
      durationMinutes: minutes,
      isProjectClosingTask: Boolean(projectSelection() && shouldEndProject()),
      note: normalizedNote(),
      goalIds: goalDraftSelection(goalDraft()),
    } satisfies TaskDraftPayload;
  };
  const isRelationshipMode = () =>
    isRelationshipRootCategory(categorySelection()?.id);
  const relationshipReferenceDataUnavailable = () =>
    isRelationshipReferenceDataUnavailable({
      peopleLoading: relationshipPeople.loading,
      interactionTypesLoading: interactionTypes.loading,
      peopleError: relationshipPeople.error,
      interactionTypesError: interactionTypes.error,
      peopleCount: currentPeople().length,
      interactionTypeCount: currentInteractions().length,
    });
  async function handleSubmit(event: SubmitEvent) {
    event.preventDefault();

    if (isSubmitting() || isRepeatedEmptySubmit(lastSuccessfulSaveAt, Date.now(), hasDurationInput())) {
      return;
    }

    const selectedCategory = categorySelection();
    const payload = normalizedTaskPayload();

    if (!selectedCategory) {
      setSubmitFeedback({
        tone: "error",
        title: "Выбери категорию.",
        detail: "",
      });
      return;
    }

    if (!hasDurationInput()) {
      setSubmitFeedback({
        tone: "error",
        title: "Укажи длительность.",
        detail: "Введи минуты или часы и минуты через точку.",
      });
      return;
    }

    if (!payload) {
      const invalidDuration = normalizedDurationMinutes() === null;
      setSubmitFeedback({
        tone: "error",
        title: invalidDuration ? "Проверь формат времени." : "Уточни взаимодействие.",
        detail: invalidDuration
          ? "90 и 1.30 означают 90 минут."
          : "Выбери хотя бы одного человека и тип взаимодействия.",
      });
      return;
    }

    const limitError = durationLimitError();
    if (limitError) {
      setSubmitFeedback({ tone: "error", title: "Проверь длительность.", detail: limitError });
      return;
    }

    setIsSubmitting(true);

    try {
      await createTaskRecord(payload);
      lastSuccessfulSaveAt = Date.now();
      applyTaskDraftState(resetTaskDraftAfterSuccessfulSave(getTaskDraftState()));
      setSelectedRelationshipPersonIds([]);
      setSelectedInteractionTypeId(null);
      setActionId("");
      setSubmitFeedback({
        tone: "success",
        title: "Запись сохранена.",
        detail: "",
      });
      void refetchRecentTasks();
    } catch (error) {
      setSubmitFeedback({
        tone: "error",
        title: "Не удалось сохранить запись.",
        detail: describeTaskSaveError(error),
      });
    } finally {
      setIsSubmitting(false);
    }
  }

  return (
    <Switch>
      <Match when={props.projects}>
        <section class="journal-projects">
          <div class="journal-page-head"><h1>Проекты</h1></div>
          <div class="task-manager-mode-strip" aria-label="Управление проектами">
            <button type="button" class="task-manager-mode-button" classList={{ "is-active": !showProjectTypes() }}
              onClick={() => { setShowProjectTypes(false); void refetchProjectCategories(); }}>Проекты</button>
            <button type="button" class="task-manager-mode-button" classList={{ "is-active": showProjectTypes() }}
              onClick={() => setShowProjectTypes(true)}>Типы проектов</button>
          </div>
          <Show when={showProjectTypes()} fallback={
            <ProjectCatalogWorkspace
              projectCategories={currentProjectTypes()}
              taskCategories={currentTree()}
              taskCategoryId={selectedRootId()}
              selectedTaskProjectId={projectSelection()?.id ?? null}
              onApplyTaskProjectSelection={handleProjectSelection}
              onReturnToTaskMode={() => props.onNavigate("task-manager")}
            />
          }>
            <ProjectCategoryEditor />
          </Show>
        </section>
      </Match>

      <Match when={!props.projects}>
        <section class="journal-page">
          <header class="journal-page-head">
            <h1>Журнал</h1>
            <label class="field journal-date">
              <span>Дата записи</span>
              <input
                class="input-field"
                type="date"
                name="entry-date"
                max={today}
                value={entryDate()}
                onInput={(event) => {
                  if (event.currentTarget.value) setEntryDate(event.currentTarget.value);
                  setEditingTaskId(null);
                }}
              />
            </label>
          </header>

          <article class="journal-composer" aria-labelledby="journal-new-entry">
            <h2 id="journal-new-entry">Новая запись</h2>
            <form class="journal-entry-form" onSubmit={handleSubmit}>
              <div class="journal-category-grid">
                <div class="field">
                  <span>Категория</span>
                  <TaskCategoryField
                    tree={categoryTree}
                    value={categorySelection()}
                    onChange={handleCategorySelection}
                    placeholder="Выбрать категорию"
                  />
                </div>

                <Show when={canChooseProject()}>
                  <div class="field journal-dependent-field">
                    <span>Проект</span>
                    <TaskProjectField
                      value={projectSelection()}
                      categoryId={selectedRootId()!}
                      onChange={handleProjectSelection}
                      placeholder="Выбрать проект"
                    />
                  </div>
                </Show>

                <Show when={projectActions().length > 0}>
                  <label class="field journal-dependent-field">
                    <span>Действие</span>
                    <select class="input-field" value={actionId()}
                      onChange={(event) => setActionId(event.currentTarget.value)}>
                      <option value="">Без действия</option>
                      <For each={projectActions()}>
                        {(action) => <option value={action.id}>{action.label}</option>}
                      </For>
                    </select>
                  </label>
                </Show>

                <div class="field journal-dependent-field">
                  <GoalPicker
                    value={goalDraftSelection(goalDraft())}
                    onChange={(nextIds) => {
                      const current = goalDraft();
                      const currentIds = goalDraftSelection(current);
                      // Apply removals first (records dismissals for suggested goals).
                      let next = current;
                      for (const id of currentIds) {
                        if (!nextIds.includes(id)) next = removeGoalFromDraft(next, id);
                      }
                      // Apply additions as manual picks.
                      for (const id of nextIds) {
                        if (!currentIds.includes(id)) next = toggleGoalInDraft(next, id);
                      }
                      setGoalDraft(next);
                    }}
                  />
                  <Show when={goalDraftSelection(goalDraft()).length > 1}>
                    <p class="field-note">
                      Суммы по карточкам целей могут пересекаться: одна запись учитывается в каждой выбранной цели.
                    </p>
                  </Show>
                  <Show when={goalDraftSelection(goalDraft()).length > 0}>
                    <button
                      type="button"
                      class="record-edit-button"
                      onClick={() => setGoalDraft(clearGoalDraft(goalDraft()))}
                    >
                      Снять все цели
                    </button>
                  </Show>
                </div>

                <Show when={isRelationshipMode()}>
                  <RelationshipTaskFields
                    people={currentPeople()}
                    interactionTypes={currentInteractions()}
                    peopleLoading={relationshipPeople.loading}
                    interactionTypesLoading={interactionTypes.loading}
                    peopleError={relationshipPeople.error}
                    interactionTypesError={interactionTypes.error}
                    selectedPersonIds={selectedRelationshipPersonIds()}
                    interactionTypeId={selectedInteractionTypeId()}
                    onSelectedPersonIdsChange={setSelectedRelationshipPersonIds}
                    onInteractionTypeIdChange={setSelectedInteractionTypeId}
                  />
                </Show>
              </div>

              <div class="journal-entry-grid">
                <label class="field">
                  <span>Длительность, мин</span>
                  <input
                    class="input-field"
                    type="text"
                    name="duration"
                    inputMode="decimal"
                    placeholder="90 или 1.30"
                    value={durationInput()}
                    aria-invalid={Boolean(durationLimitError())}
                    aria-describedby={durationLimitError() ? "task-duration-limit" : undefined}
                    onInput={(event) => setDurationInput(event.currentTarget.value)}
                  />
                </label>
                <label class="field">
                  <span>Заметка <small>необязательно</small></span>
                  <input
                    class="input-field"
                    type="text"
                    name="task-note"
                    placeholder="Что сделал?"
                    value={noteInput()}
                    onInput={(event) => setNoteInput(event.currentTarget.value)}
                  />
                </label>
                <button class="action-button journal-save" type="submit" disabled={
                  isSubmitting() || Boolean(durationLimitError()) ||
                  (isRelationshipMode() && relationshipReferenceDataUnavailable())
                }>
                  {isSubmitting() ? "Сохраняю…" : "Сохранить"}
                </button>
              </div>

              <Show when={durationLimitError()}>
                <p class="journal-duration-error" id="task-duration-limit" role="alert">{durationLimitError()}</p>
              </Show>
              <Show when={canChooseProject() && projectSelection()}>
                <label class="journal-completion">
                  <input
                    type="checkbox"
                    checked={shouldEndProject()}
                    onChange={(event) => setShouldEndProject(event.currentTarget.checked)}
                  />
                  Завершить проект этой записью
                </label>
              </Show>
            </form>
          </article>

          <Show when={submitFeedback().tone !== "idle"}>
            <p class="journal-feedback" classList={{ "is-error": submitFeedback().tone === "error" }}
              role={submitFeedback().tone === "error" ? "alert" : "status"}>
              <strong>{submitFeedback().title}</strong>
              <Show when={submitFeedback().detail}>{" "}{submitFeedback().detail}</Show>
            </p>
          </Show>

          <section class="journal-day" aria-labelledby="journal-day-title">
            <header class="journal-day-head">
              <div>
                <h2 id="journal-day-title">{entryDate() === today ? "Сегодня" : formattedEntryDate()}</h2>
                <small>Записей: {dayTasks().length}</small>
              </div>
              <p><span>Итого</span> <strong>{displayDuration(dayMinutes())}</strong></p>
            </header>
            <Show when={recentTasks.loading && !dayTasks().length}>
              <p class="journal-empty">Загружаю записи…</p>
            </Show>
            <Show when={recentTasks.error}>
              <p class="journal-duration-error" role="alert">Не удалось загрузить записи.</p>
            </Show>
            <Show when={!recentTasks.loading && !recentTasks.error && !dayTasks().length}>
              <p class="journal-empty">За этот день пока нет записей.</p>
            </Show>
            <ul class="journal-records">
              <For each={dayTasks()}>
                {(task) => (
                  <li>
                    <Show when={editingTaskId() === task.id} fallback={
                      <div class="journal-record">
                        <div class="journal-record-copy">
                          <strong>{task.note ?? task.project_label ?? formatTaskCategoryLabel(task.category_id)}</strong>
                          <small>{describeRecord(task)}</small>
                        </div>
                        <span class="journal-record-time">{displayDuration(task.time_length)}</span>
                        <Show when={task.created_at}>{(created) => <span>Добавлено {new Date(created()).toLocaleString("ru-RU", { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" })}</span>}</Show>
                        <button class="record-edit-button" type="button"
                          onClick={() => setEditingTaskId(task.id)}>Изменить</button>
                      </div>
                    }>
                      <TaskRecordInlineEditor
                        task={task}
                        categoryTree={currentTree()}
                        onCancel={() => setEditingTaskId(null)}
                        onSaved={async () => {
                          setEditingTaskId(null);
                          setSubmitFeedback({ tone: "success", title: "Запись обновлена.", detail: "" });
                          await refetchRecentTasks();
                        }}
                      />
                    </Show>
                  </li>
                )}
              </For>
            </ul>
          </section>
        </section>
      </Match>
    </Switch>
  );
}

export default TaskManagerForm;
