import {
  For,
  Show,
  createEffect,
  createMemo,
  createResource,
  createSignal,
} from "solid-js";
import type { ProjectCategoryNode } from "../../services/tauri/projectCategories";
import type { TaskCategoryNode } from "../../services/tauri/taskCategories";
import {
  addTaskProject,
  closeTaskProject,
  deleteTaskProject,
  loadTaskProjectList,
  reopenTaskProject,
  setTaskProjectCategory,
  setTaskProjectAllowedCategories,
  setTaskProjectNote,
  type TaskProjectNode,
} from "../../services/tauri/taskProjects";
import { formatHoursMinutes } from "../../utils/formatDuration";
import type { TaskProjectSelection } from "./TaskProjectField";
import { GoalPicker } from "./GoalPicker";
import { setPlanningProjectGoals } from "../../services/tauri/goals";
import { canUseProjectsInCategory } from "./taskCategorySelection";
import {
  PROJECT_CATEGORY_FILTER_ALL,
  PROJECT_CATEGORY_FILTER_NONE,
  buildProjectCategoryOptions,
  getProjectCategoryLabel,
  getProjectNoteLabel,
  normalizeProjectNoteForSave,
  projectNoteHasChanges,
  shouldSyncProjectNoteDraft,
} from "./projectCatalogUi";
import "./projectCatalogWorkspace.css";

type ProjectCatalogWorkspaceProps = {
  projectCategories: ProjectCategoryNode[];
  taskCategories: TaskCategoryNode[];
  taskCategoryId?: string;
  selectedTaskProjectId: string | null;
  onApplyTaskProjectSelection: (selection: TaskProjectSelection | null) => void;
  onReturnToTaskMode: () => void;
};

type StatusFilter = "all" | "active" | "done";

function ProjectCategoryChoices(props: {
  categories: TaskCategoryNode[];
  selected: string[];
  onChange: (categoryIds: string[]) => void;
}) {
  return (
    <fieldset class="field">
      <legend>Доступен в категориях</legend>
      <div class="task-project-kind-grid">
        <For each={props.categories}>
          {(category) => (
            <label>
              <input
                type="checkbox"
                checked={props.selected.includes(category.id)}
                onChange={(event) => props.onChange(event.currentTarget.checked
                  ? [...props.selected, category.id]
                  : props.selected.filter((id) => id !== category.id))}
              />
              {" "}{category.label}
            </label>
          )}
        </For>
      </div>
    </fieldset>
  );
}
type CategoryFilter =
  | typeof PROJECT_CATEGORY_FILTER_ALL
  | typeof PROJECT_CATEGORY_FILTER_NONE
  | string;

const STATUS_FILTER_OPTIONS: ReadonlyArray<{
  id: StatusFilter;
  label: string;
}> = [
  { id: "all", label: "Все статусы" },
  { id: "active", label: "Активен" },
  { id: "done", label: "Завершён" },
];

function getErrorMessage(error: unknown, fallback: string) {
  if (error instanceof Error && error.message) {
    return error.message;
  }

  if (typeof error === "string" && error.trim()) {
    return error;
  }

  return fallback;
}

function formatProjectWindow(project: TaskProjectNode) {
  if (!project.start_date && !project.end_date) {
    return "Записей пока нет";
  }

  if (project.start_date && project.end_date) {
    return `${project.start_date} -> ${project.end_date}`;
  }

  return project.start_date ?? project.end_date ?? "Записей пока нет";
}

function ProjectCatalogWorkspace(props: ProjectCatalogWorkspaceProps) {
  const [projectList, { refetch }] = createResource(loadTaskProjectList);
  const [selectedProjectId, setSelectedProjectId] = createSignal<string | null>(
    props.selectedTaskProjectId,
  );
  const [searchQuery, setSearchQuery] = createSignal("");
  const [statusFilter, setStatusFilter] = createSignal<StatusFilter>("all");
  const [categoryFilter, setCategoryFilter] =
    createSignal<CategoryFilter>(PROJECT_CATEGORY_FILTER_ALL);
  const [newProjectLabel, setNewProjectLabel] = createSignal("");
  const [newProjectCategoryId, setNewProjectCategoryId] =
    createSignal<string | null>(null);
  const [newCategoryDraft, setNewCategoryDraft] = createSignal<string[] | null>(null);
  const [existingCategoryDraft, setExistingCategoryDraft] = createSignal<string[]>([]);
  const eligibleCategories = createMemo(() => props.taskCategories.filter((root) =>
    !root.isArchivedForNewTasks && canUseProjectsInCategory(root.id),
  ));
  const newAllowedCategories = () => {
    if (newCategoryDraft()) return newCategoryDraft()!;
    const root = eligibleCategories().find((entry) => entry.id === props.taskCategoryId) ??
      eligibleCategories()[0];
    return root ? [root.id] : [];
  };
  const [projectNoteDraft, setProjectNoteDraft] = createSignal("");
  const [projectNoteDraftProjectId, setProjectNoteDraftProjectId] =
    createSignal<string | null>(null);
  const [catalogError, setCatalogError] = createSignal<string | null>(null);
  const [isAddingProject, setIsAddingProject] = createSignal(false);
  const [closingProjectId, setClosingProjectId] = createSignal<string | null>(null);
  const [reopeningProjectId, setReopeningProjectId] =
    createSignal<string | null>(null);
  const [deletingProjectId, setDeletingProjectId] = createSignal<string | null>(
    null,
  );
  const [savingCategoryProjectId, setSavingCategoryProjectId] =
    createSignal<string | null>(null);
  const [savingNoteProjectId, setSavingNoteProjectId] =
    createSignal<string | null>(null);
  const [pendingDeleteProjectId, setPendingDeleteProjectId] =
    createSignal<string | null>(null);
  const [pendingCloseProjectId, setPendingCloseProjectId] =
    createSignal<string | null>(null);
  const [newProjectGoalIds, setNewProjectGoalIds] = createSignal<string[]>([]);
  const [projectGoalDraft, setProjectGoalDraft] = createSignal<string[]>([]);
  const [savingGoalsProjectId, setSavingGoalsProjectId] = createSignal<string | null>(null);
  createEffect(() => {
    setProjectGoalDraft(selectedProject()?.goalIds ?? []);
  });

  const projectCategoryOptions = createMemo(() =>
    buildProjectCategoryOptions(props.projectCategories.filter((type) => !type.isArchived)),
  );

  const filteredProjects = createMemo(() => {
    const normalizedQuery = searchQuery().trim().toLowerCase();

    return (projectList() ?? []).filter((project) => {
      const matchesQuery =
        normalizedQuery.length === 0 ||
        project.label.toLowerCase().includes(normalizedQuery);
      const matchesStatus =
        statusFilter() === "all" ||
        (statusFilter() === "active" && !project.is_done) ||
        (statusFilter() === "done" && project.is_done);
      const matchesCategory =
        categoryFilter() === PROJECT_CATEGORY_FILTER_ALL ||
        (categoryFilter() === PROJECT_CATEGORY_FILTER_NONE
          ? project.project_category_id === null
          : categoryFilter() === project.project_category_id);

      return matchesQuery && matchesStatus && matchesCategory;
    });
  });

  const selectedProject = createMemo(
    () =>
      filteredProjects().find((project) => project.id === selectedProjectId()) ??
      null,
  );
  createEffect(() => setExistingCategoryDraft(selectedProject()?.allowed_category_ids ?? []));

  createEffect(() => {
    const nextSelectedTaskProjectId = props.selectedTaskProjectId;
    const visibleProjects = filteredProjects();

    if (
      nextSelectedTaskProjectId &&
      visibleProjects.some((project) => project.id === nextSelectedTaskProjectId)
    ) {
      setSelectedProjectId(nextSelectedTaskProjectId);
      return;
    }

    const currentSelectedProjectId = selectedProjectId();
    if (
      currentSelectedProjectId &&
      visibleProjects.some((project) => project.id === currentSelectedProjectId)
    ) {
      return;
    }

    setSelectedProjectId(visibleProjects[0]?.id ?? null);
  });

  createEffect(() => {
    selectedProjectId();
    setPendingDeleteProjectId(null);
    setPendingCloseProjectId(null);
  });

  createEffect(() => {
    const project = selectedProject();
    const nextProjectId = project?.id ?? null;
    const nextStoredNote = project?.note ?? "";
    const currentDraftProjectId = projectNoteDraftProjectId();

    if (nextProjectId !== currentDraftProjectId) {
      setProjectNoteDraftProjectId(nextProjectId);
    }

    if (
      shouldSyncProjectNoteDraft(
        nextProjectId,
        currentDraftProjectId,
        projectNoteDraft(),
        project?.note,
      )
    ) {
      setProjectNoteDraft(nextStoredNote);
    }
  });

  const selectedProjectNoteHasChanges = createMemo(() => {
    const project = selectedProject();
    return project ? projectNoteHasChanges(projectNoteDraft(), project.note) : false;
  });

  async function refreshProjectList() {
    await refetch();
  }

  async function handleAddProject() {
    const normalizedLabel = newProjectLabel().trim();

    if (!normalizedLabel) {
      setCatalogError("Введите название проекта.");
      return;
    }

    setIsAddingProject(true);
    setCatalogError(null);

    try {
      const createdProject = await addTaskProject({
        label: normalizedLabel,
        projectCategoryId: newProjectCategoryId(),
        allowedCategoryIds: newAllowedCategories(),
        goalIds: newProjectGoalIds(),
      });
      setNewProjectLabel("");
      setNewProjectCategoryId(null);
      setNewCategoryDraft(null);
      setNewProjectGoalIds([]);
      await refreshProjectList();
      setSelectedProjectId(createdProject.id);
    } catch (error) {
      setCatalogError(getErrorMessage(error, "Не удалось создать проект."));
    } finally {
      setIsAddingProject(false);
    }
  }

  async function saveProjectGoals(project: TaskProjectNode) {
    setCatalogError(null);
    setSavingGoalsProjectId(project.id);
    try {
      await setPlanningProjectGoals({
        targetId: project.id,
        goalIds: projectGoalDraft(),
      });
      await refreshProjectList();
    } catch (error) {
      setCatalogError(getErrorMessage(error, "Не удалось сохранить цели проекта."));
    } finally {
      setSavingGoalsProjectId(null);
    }
  }

  async function saveAllowedCategories(project: TaskProjectNode) {
    setSavingCategoryProjectId(project.id);
    setCatalogError(null);
    try {
      await setTaskProjectAllowedCategories(project.id, existingCategoryDraft());
      await refreshProjectList();
    } catch (error) {
      setCatalogError(getErrorMessage(error, "Не удалось сохранить категории проекта."));
    } finally {
      setSavingCategoryProjectId(null);
    }
  }

  async function saveProjectNote(project: TaskProjectNode) {
    setSavingNoteProjectId(project.id);
    setCatalogError(null);

    try {
      await setTaskProjectNote(
        project.id,
        normalizeProjectNoteForSave(projectNoteDraft()),
      );
      await refreshProjectList();
      setPendingCloseProjectId(null);
      return true;
    } catch (error) {
      setCatalogError(getErrorMessage(error, "Не удалось сохранить заметку."));
      return false;
    } finally {
      setSavingNoteProjectId(null);
    }
  }

  async function handleCloseProject(
    project: TaskProjectNode,
    options: { skipEmptyNotePrompt?: boolean } = {},
  ) {
    const normalizedNote = normalizeProjectNoteForSave(projectNoteDraft());

    if (
      !project.is_done &&
      !options.skipEmptyNotePrompt &&
      normalizedNote === null &&
      !project.note &&
      pendingCloseProjectId() !== project.id
    ) {
      setPendingCloseProjectId(project.id);
      setCatalogError(null);
      return;
    }

    setClosingProjectId(project.id);
    setCatalogError(null);

    try {
      if (projectNoteHasChanges(projectNoteDraft(), project.note)) {
        const noteSaved = await saveProjectNote(project);
        if (!noteSaved) {
          return;
        }
      }

      await closeTaskProject(project.id);

      if (props.selectedTaskProjectId === project.id) {
        props.onApplyTaskProjectSelection(null);
      }

      await refreshProjectList();
    } catch (error) {
      setCatalogError(getErrorMessage(error, "Не удалось закрыть проект."));
    } finally {
      setClosingProjectId(null);
    }
  }

  async function handleReopenProject(project: TaskProjectNode) {
    setReopeningProjectId(project.id);
    setCatalogError(null);

    try {
      await reopenTaskProject(project.id);
      await refreshProjectList();
    } catch (error) {
      setCatalogError(getErrorMessage(error, "Не удалось открыть проект заново."));
    } finally {
      setReopeningProjectId(null);
    }
  }

  async function handleProjectCategoryChange(
    project: TaskProjectNode,
    projectCategoryId: string | null,
  ) {
    if (project.project_category_id === projectCategoryId) {
      return;
    }

    setSavingCategoryProjectId(project.id);
    setCatalogError(null);

    try {
      await setTaskProjectCategory(project.id, projectCategoryId);

      if (props.selectedTaskProjectId === project.id) {
        props.onApplyTaskProjectSelection({
          id: project.id,
          label: project.label,
          projectCategoryId,
        });
      }

      await refreshProjectList();
    } catch (error) {
      setCatalogError(
        getErrorMessage(error, "Не удалось изменить тип проекта."),
      );
    } finally {
      setSavingCategoryProjectId(null);
    }
  }

  async function handleDeleteProject(project: TaskProjectNode) {
    if (pendingDeleteProjectId() !== project.id) {
      setPendingDeleteProjectId(project.id);
      setCatalogError(null);
      return;
    }

    setDeletingProjectId(project.id);
    setCatalogError(null);

    try {
      await deleteTaskProject(project.id);

      if (props.selectedTaskProjectId === project.id) {
        props.onApplyTaskProjectSelection(null);
      }

      await refreshProjectList();
    } catch (error) {
      setCatalogError(getErrorMessage(error, "Не удалось удалить проект."));
    } finally {
      setDeletingProjectId(null);
      setPendingDeleteProjectId(null);
    }
  }

  function applyProjectToTaskDraft(project: TaskProjectNode) {
    setPendingDeleteProjectId(null);
    props.onApplyTaskProjectSelection({
      id: project.id,
      label: project.label,
      projectCategoryId: project.project_category_id,
      allowedCategoryIds: project.allowed_category_ids,
      goalIds: project.goalIds,
    });
    props.onReturnToTaskMode();
  }

  return (
    <section class="dashboard task-project-catalog-layout">
      <article class="panel task-project-catalog-panel">
        <div class="panel-copy">
          <div>
            <h2>Список проектов</h2>
          </div>
          <span class="stat-pill">{filteredProjects().length}</span>
        </div>

        <details class="task-project-create">
          <summary>Новый проект</summary>
          <div class="task-project-composer">
            <label class="field">
              <span>Название проекта</span>
              <input
                class="input-field"
                type="text"
                value={newProjectLabel()}
                placeholder="Новый проект"
                onInput={(event) => {
                  setNewProjectLabel(event.currentTarget.value);
                  setCatalogError(null);
                }}
                onKeyDown={(event) => {
                  if (event.key === "Enter") {
                    event.preventDefault();
                    void handleAddProject();
                  }
                }}
              />
            </label>

            <ProjectCategoryChoices
              categories={eligibleCategories()}
              selected={newAllowedCategories()}
              onChange={setNewCategoryDraft}
            />

            <GoalPicker
              value={newProjectGoalIds()}
              onChange={setNewProjectGoalIds}
              label="Цели проекта"
            />

            <div class="field">
              <span>Тип проекта</span>
              <div class="task-project-kind-grid">
                <For each={projectCategoryOptions()}>
                  {(option) => (
                    <button
                      type="button"
                      class="task-project-kind-button"
                      classList={{
                        "is-active": newProjectCategoryId() === option.id,
                      }}
                      onClick={() => setNewProjectCategoryId(option.id)}
                    >
                      {option.label}
                    </button>
                  )}
                </For>
              </div>
            </div>

            <button
              type="button"
              class="action-button"
              disabled={isAddingProject() || newAllowedCategories().length === 0}
              onClick={() => void handleAddProject()}
            >
              {isAddingProject() ? "Создание…" : "Создать проект"}
            </button>
          </div>
        </details>

        <div class="task-project-filter-stack">
          <div class="field">
                <span>Цели проекта</span>
                <GoalPicker
                  value={projectGoalDraft()}
                  onChange={setProjectGoalDraft}
                  label="Связанные цели"
                />
                <button
                  type="button"
                  class="record-edit-button"
                  disabled={
                    savingGoalsProjectId() === selectedProject()?.id ||
                    JSON.stringify([...projectGoalDraft()].sort()) ===
                      JSON.stringify([...(selectedProject()?.goalIds ?? [])].sort())
                  }
                  onClick={() => void saveProjectGoals(selectedProject()!)}
                >
                  {savingGoalsProjectId() === selectedProject()?.id
                    ? "Сохраняю цели…"
                    : "Сохранить цели"}
                </button>
              </div>

              <label class="field">
            <span>Поиск</span>
            <input
              class="input-field"
              type="text"
              value={searchQuery()}
              placeholder="Найти проект"
              onInput={(event) => setSearchQuery(event.currentTarget.value)}
            />
          </label>

          <div class="field">
            <span>Статус</span>
            <div class="task-project-filter-group">
              <For each={STATUS_FILTER_OPTIONS}>
                {(option) => (
                  <button
                    type="button"
                    class="task-project-filter-chip"
                    classList={{ "is-active": statusFilter() === option.id }}
                    onClick={() => setStatusFilter(option.id)}
                  >
                    {option.label}
                  </button>
                )}
              </For>
            </div>
          </div>

          <div class="field">
            <span>Тип</span>
            <div class="task-project-filter-group">
              <button
                type="button"
                class="task-project-filter-chip"
                classList={{
                  "is-active": categoryFilter() === PROJECT_CATEGORY_FILTER_ALL,
                }}
                onClick={() => setCategoryFilter(PROJECT_CATEGORY_FILTER_ALL)}
              >
                Все типы
              </button>
              <For each={projectCategoryOptions()}>
                {(option) => (
                  <button
                    type="button"
                    class="task-project-filter-chip"
                    classList={{
                      "is-active":
                        categoryFilter() ===
                        (option.id ?? PROJECT_CATEGORY_FILTER_NONE),
                    }}
                    onClick={() =>
                      setCategoryFilter(
                        option.id ?? PROJECT_CATEGORY_FILTER_NONE,
                      )
                    }
                  >
                    {option.label}
                  </button>
                )}
              </For>
            </div>
          </div>
        </div>

        <Show when={catalogError()}>
          <p class="task-project-catalog-status is-error">{catalogError()}</p>
        </Show>

        <Show when={projectList.loading}>
          <p class="task-project-catalog-status">Загрузка проектов…</p>
        </Show>

        <Show when={projectList.error}>
          <p class="task-project-catalog-status is-error">
            Не удалось загрузить проекты.
          </p>
        </Show>

        <Show
          when={
            !projectList.loading &&
            !projectList.error &&
            filteredProjects().length === 0
          }
        >
          <p class="task-project-catalog-status">
            Нет проектов, подходящих под фильтры.
          </p>
        </Show>

        <Show
          when={
            !projectList.loading &&
            !projectList.error &&
            filteredProjects().length > 0
          }
        >
          <div class="task-project-catalog-list">
            <For each={filteredProjects()}>
              {(project) => (
                <button
                  type="button"
                  class="task-project-catalog-card"
                  classList={{ "is-selected": selectedProjectId() === project.id }}
                  onClick={() => setSelectedProjectId(project.id)}
                >
                  <div class="task-project-catalog-card-head">
                    <span class="task-project-catalog-title">{project.label}</span>
                    <span class="task-project-kind-badge">
                      {getProjectCategoryLabel(
                        project.project_category_id,
                        props.projectCategories,
                      )}
                    </span>
                  </div>
                  <p class="task-project-catalog-meta">
                    {project.is_done ? "Завершён" : "Активен"} ·{" "}
                    {formatHoursMinutes(project.sum_time_length)} ·{" "}
                    Записей: {project.tasks.length}
                  </p>
                </button>
              )}
            </For>
          </div>
        </Show>
      </article>

      <article class="panel task-project-detail-panel">
        <Show
          when={selectedProject()}
          fallback={
            <div class="task-project-detail-empty">
              <p class="section-label">Проект</p>
              <h2>Выберите проект</h2>
              <p class="panel-text">Выберите проект в списке слева.</p>
            </div>
          }
        >
          {(project) => (
            <div class="task-project-detail-stack">
              <div class="panel-copy">
                <div>
                  <p class="section-label">Проект</p>
                  <h2>{project().label}</h2>
                </div>
                <span class="task-project-kind-badge">
                  {getProjectCategoryLabel(
                    project().project_category_id,
                    props.projectCategories,
                  )}
                </span>
              </div>

              <div class="task-project-detail-grid">
                <div class="task-project-detail-card">
                  <span>Статус</span>
                  <strong>{project().is_done ? "Завершён" : "Активен"}</strong>
                </div>
                <div class="task-project-detail-card">
                  <span>Всего времени</span>
                  <strong>{formatHoursMinutes(project().sum_time_length)}</strong>
                </div>
                <div class="task-project-detail-card">
                  <span>Записей</span>
                  <strong>{project().tasks.length}</strong>
                </div>
                <div class="task-project-detail-card">
                  <span>Период</span>
                  <strong>{formatProjectWindow(project())}</strong>
                </div>
              </div>

              <ProjectCategoryChoices
                categories={eligibleCategories()}
                selected={existingCategoryDraft()}
                onChange={setExistingCategoryDraft}
              />
              <button
                type="button"
                class="analytics-refresh-button"
                disabled={existingCategoryDraft().length === 0 || savingCategoryProjectId() === project().id}
                onClick={() => void saveAllowedCategories(project())}
              >
                Сохранить категории
              </button>
              <Show when={!project().allowed_category_ids?.length}>
                <p class="field-note">Выбери категории, чтобы проект появился в журнале.</p>
              </Show>

              <div class="field">
                <span>Тип проекта</span>
                <div class="task-project-kind-grid">
                  <For each={projectCategoryOptions()}>
                    {(option) => (
                      <button
                        type="button"
                        class="task-project-kind-button"
                        classList={{
                          "is-active": project().project_category_id === option.id,
                        }}
                        disabled={savingCategoryProjectId() === project().id}
                        onClick={() =>
                          void handleProjectCategoryChange(project(), option.id)
                        }
                      >
                        {option.label}
                      </button>
                    )}
                  </For>
                </div>
              </div>

              <div class="field">
                <span>Цели проекта</span>
                <GoalPicker
                  value={projectGoalDraft()}
                  onChange={setProjectGoalDraft}
                  label="Связанные цели"
                />
                <button
                  type="button"
                  class="record-edit-button"
                  disabled={
                    savingGoalsProjectId() === project().id ||
                    JSON.stringify([...projectGoalDraft()].sort()) ===
                      JSON.stringify([...(project().goalIds ?? [])].sort())
                  }
                  onClick={() => void saveProjectGoals(project())}
                >
                  {savingGoalsProjectId() === project().id
                    ? "Сохраняю цели…"
                    : "Сохранить цели"}
                </button>
              </div>

              <div class="field task-project-note-editor">
                <div class="task-project-note-heading">
                  <span>{getProjectNoteLabel(project().is_done)}</span>
                  <span
                    class="task-project-note-state"
                    classList={{ "is-dirty": selectedProjectNoteHasChanges() }}
                  >
                    {selectedProjectNoteHasChanges() ? "Не сохранено" : "Сохранено"}
                  </span>
                </div>
                <textarea
                  class="input-field task-project-note-textarea"
                  value={projectNoteDraft()}
                  placeholder={
                    project().is_done
                      ? "Почему проект закрыт?"
                      : "Контекст, причина паузы, следующий шаг или другая заметка"
                  }
                  onInput={(event) => {
                    setProjectNoteDraft(event.currentTarget.value);
                    setPendingCloseProjectId(null);
                    setCatalogError(null);
                  }}
                />
                <button
                  type="button"
                  class="analytics-refresh-button"
                  disabled={
                    !selectedProjectNoteHasChanges() ||
                    savingNoteProjectId() === project().id
                  }
                  onClick={() => void saveProjectNote(project())}
                >
                  {savingNoteProjectId() === project().id
                    ? "Сохраняем заметку…"
                    : "Сохранить заметку"}
                </button>
              </div>

              <div class="task-project-detail-actions">
                <button
                  type="button"
                  class="action-button"
                  disabled={project().is_done || !project().allowed_category_ids?.length}
                  onClick={() => applyProjectToTaskDraft(project())}
                >
                  Выбрать для новой записи
                </button>
                <button
                  type="button"
                  class="analytics-refresh-button"
                  onClick={() => {
                    setPendingDeleteProjectId(null);
                    props.onReturnToTaskMode();
                  }}
                >
                  Вернуться к записи
                </button>
              </div>

              <div class="task-project-detail-actions">
                <Show
                  when={project().is_done}
                  fallback={
                    <>
                      <button
                        type="button"
                        class="analytics-refresh-button"
                        disabled={
                          closingProjectId() === project().id ||
                          savingNoteProjectId() === project().id
                        }
                        onClick={() => {
                          setPendingDeleteProjectId(null);
                          void handleCloseProject(project());
                        }}
                      >
                        {closingProjectId() === project().id
                          ? "Закрываем…"
                          : selectedProjectNoteHasChanges()
                            ? "Сохранить заметку и закрыть"
                            : "Закрыть проект"}
                      </button>
                      <Show when={pendingCloseProjectId() === project().id}>
                        <div class="task-project-close-note-prompt">
                          <p>
                            Заметка о проекте не сохранена. Добавьте её выше или закройте проект
                            без заметки.
                          </p>
                          <button
                            type="button"
                            class="record-delete-button"
                            disabled={closingProjectId() === project().id}
                            onClick={() =>
                              void handleCloseProject(project(), {
                                skipEmptyNotePrompt: true,
                              })
                            }
                          >
                            Закрыть без заметки
                          </button>
                        </div>
                      </Show>
                    </>
                  }
                >
                  <button
                    type="button"
                    class="record-reopen-button"
                    disabled={reopeningProjectId() === project().id}
                    onClick={() => {
                      setPendingDeleteProjectId(null);
                      void handleReopenProject(project());
                    }}
                  >
                    {reopeningProjectId() === project().id
                      ? "Открываем…"
                      : "Открыть проект заново"}
                  </button>
                </Show>

                <button
                  type="button"
                  class="record-delete-button"
                  classList={{
                    "is-danger-armed": pendingDeleteProjectId() === project().id,
                  }}
                  disabled={deletingProjectId() === project().id}
                  onClick={() => void handleDeleteProject(project())}
                >
                  {deletingProjectId() === project().id
                    ? "Удаляем…"
                    : pendingDeleteProjectId() === project().id
                      ? "Точно удалить?"
                      : "Удалить проект"}
                </button>
              </div>
            </div>
          )}
        </Show>
      </article>
    </section>
  );
}

export default ProjectCatalogWorkspace;
