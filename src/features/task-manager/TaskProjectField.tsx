import { For, Show, createMemo, createResource, createSignal } from "solid-js";
import "./taskProjectField.css";
import {
  addTaskProject,
  closeTaskProject,
  loadActiveTaskProjectList,
  setTaskProjectNote,
  type TaskProjectNode,
} from "../../services/tauri/taskProjects";
import { formatHoursMinutes } from "../../utils/formatDuration";
import {
  getCloseWithoutSavingNoteLabel,
  normalizeProjectNoteForSave,
  projectNoteHasChanges,
} from "./projectCatalogUi";

export type TaskProjectSelection = {
  id: string;
  label: string;
  projectCategoryId: string | null;
  allowedCategoryIds?: string[];
  goalIds?: string[];
};

type TaskProjectFieldProps = {
  value: TaskProjectSelection | null;
  categoryId: string;
  onChange: (selection: TaskProjectSelection | null) => void;
  placeholder?: string;
};

function TaskProjectField(props: TaskProjectFieldProps) {
  const [isOpen, setIsOpen] = createSignal(false);
  const [newProjectLabel, setNewProjectLabel] = createSignal("");
  const [projectQuery, setProjectQuery] = createSignal("");
  const [addProjectError, setAddProjectError] = createSignal<string | null>(
    null,
  );
  const [isAddingProject, setIsAddingProject] = createSignal(false);
  const [closingProjectId, setClosingProjectId] = createSignal<string | null>(null);
  const [closePromptProjectId, setClosePromptProjectId] =
    createSignal<string | null>(null);
  const [closeNoteDraft, setCloseNoteDraft] = createSignal("");
  const [projectList, { refetch }] = createResource(loadActiveTaskProjectList);
  let trigger: HTMLButtonElement | undefined;
  const visibleProjects = createMemo(() => {
    const query = projectQuery().trim().toLowerCase();
    return (projectList.error ? [] : projectList() ?? []).filter((project) =>
      project.allowed_category_ids?.includes(props.categoryId) &&
      project.label.toLowerCase().includes(query),
    );
  });

  function openSelector() {
    void refetch();
    setAddProjectError(null);
    setProjectQuery("");
    setIsOpen(true);
    trigger?.focus();
  }

  function closeSelector() {
    setAddProjectError(null);
    setClosePromptProjectId(null);
    setCloseNoteDraft("");
    setIsOpen(false);
  }

  function handleProjectClick(project: TaskProjectNode) {
    props.onChange({
      id: project.id,
      label: project.label,
      projectCategoryId: project.project_category_id,
      allowedCategoryIds: project.allowed_category_ids,
      goalIds: project.goalIds,
    });
    setAddProjectError(null);
    setClosePromptProjectId(null);
    setCloseNoteDraft("");
    setIsOpen(false);
  }

  function handleClearProject() {
    props.onChange(null);
    setAddProjectError(null);
    setNewProjectLabel("");
    setClosePromptProjectId(null);
    setCloseNoteDraft("");
    setIsOpen(false);
  }

  function getErrorMessage(error: unknown) {
    if (error instanceof Error && error.message) {
      return error.message;
    }

    if (typeof error === "string" && error.trim()) {
      return error;
    }

    return "Не удалось добавить проект.";
  }

  async function handleAddProject() {
    const normalizedLabel = newProjectLabel().trim();

    if (!normalizedLabel) {
      setAddProjectError("Введите название проекта.");
      return;
    }

    setIsAddingProject(true);
    setAddProjectError(null);

    try {
      const createdProject = await addTaskProject({
        label: normalizedLabel,
        allowedCategoryIds: [props.categoryId],
      });
      setNewProjectLabel("");
      props.onChange({
        id: createdProject.id,
        label: createdProject.label,
        projectCategoryId: createdProject.project_category_id,
        allowedCategoryIds: createdProject.allowed_category_ids,
      });
      await refetch();
    } catch (error) {
      setAddProjectError(getErrorMessage(error));
    } finally {
      setIsAddingProject(false);
    }
  }

  function handleOpenClosePrompt(project: TaskProjectNode) {
    setClosePromptProjectId(project.id);
    setCloseNoteDraft(project.note ?? "");
    setAddProjectError(null);
  }

  async function handleConfirmCloseProject(
    project: TaskProjectNode,
    options: { saveNote: boolean },
  ) {
    setClosingProjectId(project.id);
    setAddProjectError(null);

    try {
      if (options.saveNote && projectNoteHasChanges(closeNoteDraft(), project.note)) {
        await setTaskProjectNote(
          project.id,
          normalizeProjectNoteForSave(closeNoteDraft()),
        );
      }

      await closeTaskProject(project.id);

      if (props.value?.id === project.id) {
        props.onChange(null);
      }

      await refetch();
      setClosePromptProjectId(null);
      setCloseNoteDraft("");
    } catch (error) {
      setAddProjectError(getErrorMessage(error));
    } finally {
      setClosingProjectId(null);
    }
  }

  return (
    <div class="task-project-field" onKeyDown={(event) => {
      if (!isOpen()) return;
      if (event.key === "Escape") {
        event.preventDefault();
        closeSelector();
        trigger?.focus();
      }
      if (event.key === "Enter" && event.target instanceof HTMLInputElement) event.preventDefault();
    }}>
      <button
        type="button"
        ref={trigger}
        class="task-project-trigger"
        aria-expanded={isOpen()}
        aria-haspopup="dialog"
        onClick={() => (isOpen() ? closeSelector() : openSelector())}
      >
        <span
          class="task-project-trigger-label"
          classList={{ "is-placeholder": !props.value }}
        >
          {props.value?.label ?? props.placeholder ?? "Выберите проект"}
        </span>
        <span class="task-project-trigger-meta" aria-hidden="true">
          {isOpen() ? "▴" : "▾"}
        </span>
      </button>

      <Show when={isOpen()}>
        <div class="task-project-panel" role="dialog" aria-label="Выбор проекта">
          <Show when={projectList.loading}>
            <p class="task-project-status">Загрузка проектов…</p>
          </Show>

          <Show when={projectList.error}>
            <p class="task-project-status is-error">Не удалось загрузить список проектов.</p>
          </Show>

          <Show when={!projectList.loading && !projectList.error}>
            <>
              <Show when={props.value}>
                <button
                  type="button"
                  class="task-project-clear-button"
                  onClick={handleClearProject}
                >
                  Убрать проект
                </button>
              </Show>

              <div class="task-project-options">
                <label class="field">
                  <span>Поиск проекта</span>
                  <input class="input-field" value={projectQuery()} onInput={(event) => setProjectQuery(event.currentTarget.value)} />
                </label>
                <For each={visibleProjects()}>
                  {(project) => (
                    <div class="task-project-option-wrap">
                      <div
                        class="task-project-option-row"
                        classList={{ "is-selected": props.value?.id === project.id }}
                      >
                        <button
                          type="button"
                          class="task-project-option"
                          aria-pressed={props.value?.id === project.id}
                          onClick={() => handleProjectClick(project)}
                        >
                          <span class="task-project-option-title">{project.label}</span>
                          <span class="task-project-option-meta">
                            {formatHoursMinutes(project.sum_time_length)} ·{" "}
                            {project.is_done ? "Завершён" : "Активен"}
                          </span>
                        </button>
                        <button
                          type="button"
                          class="task-project-close-button"
                          disabled={closingProjectId() === project.id}
                          onClick={() => handleOpenClosePrompt(project)}
                        >
                          {closingProjectId() === project.id ? "Закрываем…" : "Закрыть"}
                        </button>
                      </div>
                      <Show when={closePromptProjectId() === project.id}>
                        <div class="task-project-close-prompt">
                          <textarea
                            class="task-project-close-note-input"
                            value={closeNoteDraft()}
                            placeholder="Заметка при закрытии, необязательно"
                            onInput={(event) => {
                              setCloseNoteDraft(event.currentTarget.value);
                              setAddProjectError(null);
                            }}
                          />
                          <div class="task-project-close-prompt-actions">
                            <button
                              type="button"
                              class="task-project-add-button"
                              disabled={closingProjectId() === project.id}
                              onClick={() =>
                                void handleConfirmCloseProject(project, {
                                  saveNote: true,
                                })
                              }
                            >
                              {projectNoteHasChanges(closeNoteDraft(), project.note)
                                ? "Сохранить заметку и закрыть"
                                : "Закрыть проект"}
                            </button>
                            <button
                              type="button"
                              class="task-project-close-button"
                              disabled={closingProjectId() === project.id}
                              onClick={() =>
                                void handleConfirmCloseProject(project, {
                                  saveNote: false,
                                })
                              }
                            >
                              {getCloseWithoutSavingNoteLabel(
                                closeNoteDraft(),
                                project.note,
                              )}
                            </button>
                            <button
                              type="button"
                              class="task-project-clear-button"
                              disabled={closingProjectId() === project.id}
                              onClick={() => {
                                setClosePromptProjectId(null);
                                setCloseNoteDraft("");
                              }}
                            >
                              Отмена
                            </button>
                          </div>
                        </div>
                      </Show>
                    </div>
                  )}
                </For>
              </div>

              <div class="task-project-add">
                <input
                  class="task-project-add-input"
                  type="text"
                  value={newProjectLabel()}
                  placeholder="Добавить проект"
                  onInput={(event) => {
                    setNewProjectLabel(event.currentTarget.value);
                    setAddProjectError(null);
                  }}
                  onKeyDown={(event) => {
                    if (event.key === "Enter") {
                      event.preventDefault();
                      void handleAddProject();
                    }
                  }}
                />
                <button
                  type="button"
                  class="task-project-add-button"
                  disabled={isAddingProject()}
                  onClick={() => void handleAddProject()}
                >
                  {isAddingProject() ? "Добавляем…" : "Добавить"}
                </button>
              </div>

              <Show when={addProjectError()}>
                <p class="task-project-status is-error">{addProjectError()}</p>
              </Show>
            </>
          </Show>
        </div>
      </Show>
    </div>
  );
}

export default TaskProjectField;
