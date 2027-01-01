import { For, Show, createMemo, createResource, createSignal } from "solid-js";
import "./categoryChangeLogView.css";
import {
  buildTaskCategoryLabelMap,
  loadTaskCategoryTree,
} from "../../services/tauri/taskCategories";
import {
  deleteTaskProject,
  loadTaskProjectList,
  reopenTaskProject,
} from "../../services/tauri/taskProjects";
import {
  deleteTaskRecord,
  loadTaskRecords,
} from "../../services/tauri/taskRecords";
import { loadStorageInspectorSnapshot } from "../../services/tauri/storageInspector";
import { formatHoursMinutes } from "../../utils/formatDuration";
import TaskRecordInlineEditor from "../task-manager/TaskRecordInlineEditor";

type StorageInspectorViewProps = {
  onBack: () => void;
};

function formatProjectSummary(sumTimeLength: number, isDone: boolean) {
  return `${formatHoursMinutes(sumTimeLength)}${isDone ? " · Done" : " · Active"}`;
}

function formatTaskType(isClosingTask: boolean) {
  return isClosingTask ? "Closes project" : "Regular";
}

function formatTaskCount(taskIds: string[]) {
  const count = taskIds.length;

  if (count === 0) {
    return "None";
  }

  return count === 1 ? "1 task" : `${count} tasks`;
}

function formatArchiveState(isArchived: boolean) {
  return isArchived ? "Archived" : "Active";
}

function getErrorMessage(error: unknown, fallback: string) {
  if (error instanceof Error && error.message) {
    return error.message;
  }

  if (typeof error === "string" && error.trim()) {
    return error;
  }

  return fallback;
}

function StorageInspectorView(props: StorageInspectorViewProps) {
  const [projectActionError, setProjectActionError] = createSignal<string | null>(
    null,
  );
  const [taskDeleteError, setTaskDeleteError] = createSignal<string | null>(null);
  const [editingTaskId, setEditingTaskId] = createSignal<string | null>(null);
  const [deletingProjectId, setDeletingProjectId] = createSignal<string | null>(
    null,
  );
  const [reopeningProjectId, setReopeningProjectId] = createSignal<string | null>(
    null,
  );
  const [deletingTaskId, setDeletingTaskId] = createSignal<string | null>(null);
  const [projects, { refetch: refetchProjects }] = createResource(
    () => true,
    () => loadTaskProjectList(),
  );
  const [taskRecords, { refetch: refetchTaskRecords }] = createResource(
    loadTaskRecords,
  );
  const [inspectorSnapshot, { refetch: refetchInspectorSnapshot }] = createResource(
    loadStorageInspectorSnapshot,
  );
  const [categoryTree] = createResource(loadTaskCategoryTree);
  const categoryLabelMap = createMemo(() =>
    buildTaskCategoryLabelMap(categoryTree() ?? []),
  );
  const inspectedTaskById = createMemo(() =>
    new Map((inspectorSnapshot()?.tasks ?? []).map((task) => [task.id, task])),
  );

  function formatCategoryLabel(categoryId: string) {
    return categoryLabelMap().get(categoryId) ?? categoryId;
  }

  async function refreshStorageLists() {
    await Promise.all([refetchProjects(), refetchTaskRecords(), refetchInspectorSnapshot()]);
  }

  async function handleDeleteProject(projectId: string) {
    setDeletingProjectId(projectId);
    setProjectActionError(null);

    try {
      await deleteTaskProject(projectId);
      await refreshStorageLists();
    } catch (error) {
      setProjectActionError(getErrorMessage(error, "Failed to delete project."));
    } finally {
      setDeletingProjectId(null);
    }
  }

  async function handleReopenProject(projectId: string) {
    setReopeningProjectId(projectId);
    setProjectActionError(null);

    try {
      await reopenTaskProject(projectId);
      await refreshStorageLists();
    } catch (error) {
      setProjectActionError(getErrorMessage(error, "Failed to reopen project."));
    } finally {
      setReopeningProjectId(null);
    }
  }

  async function handleDeleteTask(taskId: string) {
    setDeletingTaskId(taskId);
    setTaskDeleteError(null);

    try {
      await deleteTaskRecord(taskId);
      await refreshStorageLists();
    } catch (error) {
      setTaskDeleteError(getErrorMessage(error, "Failed to delete task."));
    } finally {
      setDeletingTaskId(null);
    }
  }

  return (
    <div class="settings-category-log">
      <section class="hero">
        <p class="eyebrow">Settings</p>
        <h1>Live SQLite storage view.</h1>
      </section>

      <section class="dashboard">
        <article class="panel settings-category-log-panel">
          <div class="panel-copy">
            <div>
              <p class="section-label">Storage Tools</p>
              <h2>Runtime SQLite inspector</h2>
            </div>
            <span class="stat-pill">
              {(projects()?.length ?? 0) + (taskRecords()?.length ?? 0)} rows
            </span>
          </div>

          <div class="settings-category-log-toolbar">
            <button
              type="button"
              class="settings-category-log-button"
              onClick={props.onBack}
            >
              Back to editor
            </button>
            <button
              type="button"
              class="settings-category-log-button is-primary"
              onClick={() => {
                setProjectActionError(null);
                setTaskDeleteError(null);
                void refreshStorageLists();
              }}
            >
              Refresh both
            </button>
          </div>
        </article>
      </section>

      <section class="dashboard analytics-records-layout">
        <article class="panel analytics-record-panel">
          <div class="panel-copy">
            <div>
              <p class="section-label">SQLite Projects</p>
              <h2>Projects in storage</h2>
              <p class="panel-text analytics-panel-text">
                Live project rows with derived totals, date window, and linked task counts.
              </p>
            </div>
            <span class="stat-pill">{projects()?.length ?? 0} projects</span>
          </div>

          <div class="analytics-record-toolbar">
            <button
              class="analytics-refresh-button"
              type="button"
              onClick={() => {
                setProjectActionError(null);
                void refetchProjects();
              }}
            >
              Refresh projects
            </button>
          </div>

          <Show when={projectActionError()}>
            <p class="response">{projectActionError()}</p>
          </Show>

          <Show when={projects.loading}>
            <p class="panel-text">Loading projects from SQLite...</p>
          </Show>

          <Show when={projects.error}>
            <p class="response">Failed to load projects from SQLite.</p>
          </Show>

          <Show
            when={
              !projects.loading && !projects.error && (projects()?.length ?? 0) === 0
            }
          >
            <p class="panel-text">No projects stored yet.</p>
          </Show>

          <Show
            when={!projects.loading && !projects.error && (projects()?.length ?? 0) > 0}
          >
            <div class="analytics-record-list">
              <For each={projects() ?? []}>
                {(project) => (
                  <div class="analytics-record-row">
                    <div class="analytics-record-copy">
                      <div class="analytics-record-head">
                        <p class="analytics-record-title">{project.label}</p>
                        <span
                          class="analytics-record-tag"
                          classList={{
                            "is-done": project.is_done,
                            "is-active": !project.is_done,
                          }}
                        >
                          {project.is_done ? "Done" : "Active"}
                        </span>
                      </div>

                      <div class="analytics-record-grid">
                        <p class="analytics-record-meta">
                          <span class="analytics-record-key">Total</span>
                          <span class="analytics-record-value">
                            {formatProjectSummary(project.sum_time_length, project.is_done)}
                          </span>
                        </p>
                        <p class="analytics-record-meta">
                          <span class="analytics-record-key">Window</span>
                          <span class="analytics-record-value">
                            {project.start_date ?? "None"} {"->"} {project.end_date ?? "None"}
                          </span>
                        </p>
                        <p class="analytics-record-meta">
                          <span class="analytics-record-key">Task count</span>
                          <span class="analytics-record-value">
                            {formatTaskCount(project.tasks)}
                          </span>
                        </p>
                      </div>
                      <Show when={project.note}>
                        <p class="storage-task-note">{project.note}</p>
                      </Show>
                    </div>
                    <div class="analytics-record-actions">
                      <Show when={project.is_done}>
                        <button
                          class="record-reopen-button"
                          type="button"
                          disabled={
                            reopeningProjectId() === project.id ||
                            deletingProjectId() === project.id
                          }
                          onClick={() => void handleReopenProject(project.id)}
                        >
                          {reopeningProjectId() === project.id
                            ? "Reopening..."
                            : "Reopen"}
                        </button>
                      </Show>
                      <button
                        class="record-delete-button"
                        type="button"
                        disabled={
                          deletingProjectId() === project.id ||
                          reopeningProjectId() === project.id
                        }
                        onClick={() => void handleDeleteProject(project.id)}
                      >
                        {deletingProjectId() === project.id ? "Deleting..." : "Delete"}
                      </button>
                    </div>
                  </div>
                )}
              </For>
            </div>
          </Show>
        </article>

        <article class="panel analytics-record-panel">
          <div class="panel-copy">
            <div>
              <p class="section-label">SQLite Tasks</p>
              <h2>Tasks in storage</h2>
              <p class="panel-text analytics-panel-text">
                Live task rows with category, project link, and closing-task state.
              </p>
            </div>
            <span class="stat-pill">{taskRecords()?.length ?? 0} tasks</span>
          </div>

          <div class="analytics-record-toolbar">
            <button
              class="analytics-refresh-button"
              type="button"
              onClick={() => {
                setTaskDeleteError(null);
                void Promise.all([refetchTaskRecords(), refetchInspectorSnapshot()]);
              }}
            >
              Refresh tasks
            </button>
          </div>

          <Show when={taskDeleteError()}>
            <p class="response">{taskDeleteError()}</p>
          </Show>

          <Show when={taskRecords.loading}>
            <p class="panel-text">Loading tasks from SQLite...</p>
          </Show>

          <Show when={taskRecords.error}>
            <p class="response">Failed to load tasks from SQLite.</p>
          </Show>

          <Show
            when={
              !taskRecords.loading &&
              !taskRecords.error &&
              (taskRecords()?.length ?? 0) === 0
            }
          >
            <p class="panel-text">No tasks stored yet.</p>
          </Show>

          <Show
            when={
              !taskRecords.loading &&
              !taskRecords.error &&
              (taskRecords()?.length ?? 0) > 0
            }
          >
            <div class="storage-task-list">
              <For each={taskRecords() ?? []}>
                {(task) => (
                  <div class="storage-task-row">
                    <Show
                      when={editingTaskId() === task.id}
                      fallback={
                        <>
                          <div class="storage-task-main">
                            <p class="storage-task-title">
                              <span>{task.date}</span>
                              <span>·</span>
                              <span>{task.time_length} min</span>
                            </p>
                            <div class="storage-task-meta-line">
                              <span class="storage-task-chip is-muted">
                                Task ID: {task.id}
                              </span>
                              <span class="storage-task-chip">
                                {formatCategoryLabel(task.category_id)} ({task.category_id})
                              </span>
                              <span class="storage-task-chip is-muted">
                                {task.project_label ?? "No project"}
                                {task.project_id ? ` (${task.project_id})` : ""}
                              </span>
                              <span
                                class="storage-task-chip"
                                classList={{
                                  "is-closing": task.is_project_closing_task,
                                }}
                              >
                                {formatTaskType(task.is_project_closing_task)}
                              </span>
                              <Show when={inspectedTaskById().get(task.id)?.interaction_type_id}>
                                {(interactionTypeId) => (
                                  <span class="storage-task-chip is-muted">
                                    Interaction: {inspectedTaskById().get(task.id)?.interaction_type_label ?? interactionTypeId()} ({interactionTypeId()})
                                  </span>
                                )}
                              </Show>
                            </div>
                            <Show when={task.note}>
                              <p class="storage-task-note">{task.note}</p>
                            </Show>
                          </div>
                          <div class="storage-task-actions">
                            <button
                              class="record-edit-button"
                              type="button"
                              disabled={deletingTaskId() === task.id}
                              onClick={() => setEditingTaskId(task.id)}
                            >
                              Edit
                            </button>
                            <button
                              class="record-delete-button storage-task-delete"
                              type="button"
                              disabled={deletingTaskId() === task.id}
                              onClick={() => void handleDeleteTask(task.id)}
                            >
                              {deletingTaskId() === task.id ? "Deleting..." : "Delete"}
                            </button>
                          </div>
                        </>
                      }
                    >
                      <TaskRecordInlineEditor
                        task={task}
                        categoryTree={categoryTree() ?? []}
                        onCancel={() => setEditingTaskId(null)}
                        onSaved={async () => {
                          await refreshStorageLists();
                          setEditingTaskId(null);
                        }}
                      />
                    </Show>
                  </div>
                )}
              </For>
            </div>
          </Show>
        </article>
      </section>

      <section class="dashboard analytics-records-layout">
        <article class="panel analytics-record-panel">
          <div class="panel-copy">
            <div>
              <p class="section-label">Relationship People</p>
              <h2>People in storage</h2>
              <p class="panel-text analytics-panel-text">
                Immutable diagnostic view of person IDs, relationship types, and archive state.
              </p>
            </div>
            <span class="stat-pill">{inspectorSnapshot()?.relationship_people.length ?? 0} people</span>
          </div>

          <Show when={inspectorSnapshot.loading}>
            <p class="panel-text">Loading relationship diagnostics...</p>
          </Show>
          <Show when={inspectorSnapshot.error}>
            <p class="response">Failed to load relationship diagnostics.</p>
          </Show>
          <Show when={!inspectorSnapshot.loading && !inspectorSnapshot.error && (inspectorSnapshot()?.relationship_people.length ?? 0) === 0}>
            <p class="panel-text">No people stored yet.</p>
          </Show>
          <Show when={!inspectorSnapshot.loading && !inspectorSnapshot.error && (inspectorSnapshot()?.relationship_people.length ?? 0) > 0}>
            <div class="analytics-record-list">
              <For each={inspectorSnapshot()?.relationship_people ?? []}>
                {(person) => (
                  <div class="analytics-record-row">
                    <div class="analytics-record-copy">
                      <p class="analytics-record-title">{person.name}</p>
                      <div class="analytics-record-grid">
                        <p class="analytics-record-meta"><span class="analytics-record-key">Person ID</span><span class="analytics-record-value">{person.id}</span></p>
                        <p class="analytics-record-meta"><span class="analytics-record-key">Relationship</span><span class="analytics-record-value">{person.relationship_type_label} ({person.relationship_type_id})</span></p>
                        <p class="analytics-record-meta"><span class="analytics-record-key">State</span><span class="analytics-record-value">{formatArchiveState(person.is_archived)}</span></p>
                      </div>
                    </div>
                  </div>
                )}
              </For>
            </div>
          </Show>
        </article>

        <article class="panel analytics-record-panel">
          <div class="panel-copy">
            <div>
              <p class="section-label">Relationship Links</p>
              <h2>Participants by task</h2>
              <p class="panel-text analytics-panel-text">
                Separate link rows preserve one time row per task in the main task list.
              </p>
            </div>
            <span class="stat-pill">{inspectorSnapshot()?.participant_links.length ?? 0} links</span>
          </div>

          <Show when={!inspectorSnapshot.loading && !inspectorSnapshot.error && (inspectorSnapshot()?.participant_links.length ?? 0) === 0}>
            <p class="panel-text">No participant links stored yet.</p>
          </Show>
          <Show when={!inspectorSnapshot.loading && !inspectorSnapshot.error && (inspectorSnapshot()?.participant_links.length ?? 0) > 0}>
            <div class="analytics-record-list">
              <For each={inspectorSnapshot()?.participant_links ?? []}>
                {(link) => (
                  <div class="analytics-record-row">
                    <div class="analytics-record-copy">
                      <p class="analytics-record-title">{link.person_name}</p>
                      <div class="analytics-record-grid">
                        <p class="analytics-record-meta"><span class="analytics-record-key">Task ID</span><span class="analytics-record-value">{link.task_id}</span></p>
                        <p class="analytics-record-meta"><span class="analytics-record-key">Person ID</span><span class="analytics-record-value">{link.person_id}</span></p>
                      </div>
                    </div>
                  </div>
                )}
              </For>
            </div>
          </Show>
        </article>

        <article class="panel analytics-record-panel">
          <div class="panel-copy">
            <div>
              <p class="section-label">Relationship Reference Data</p>
              <h2>Types in storage</h2>
              <p class="panel-text analytics-panel-text">
                Read-only relationship and interaction type dictionaries.
              </p>
            </div>
            <span class="stat-pill">{(inspectorSnapshot()?.relationship_types.length ?? 0) + (inspectorSnapshot()?.interaction_types.length ?? 0)} types</span>
          </div>

          <Show when={!inspectorSnapshot.loading && !inspectorSnapshot.error}>
            <div class="analytics-record-list">
              <For each={inspectorSnapshot()?.relationship_types ?? []}>
                {(type) => (
                  <div class="analytics-record-row"><div class="analytics-record-copy"><p class="analytics-record-title">Relationship: {type.label}</p><div class="analytics-record-grid"><p class="analytics-record-meta"><span class="analytics-record-key">ID</span><span class="analytics-record-value">{type.id}</span></p><p class="analytics-record-meta"><span class="analytics-record-key">State</span><span class="analytics-record-value">{formatArchiveState(type.is_archived)}</span></p></div></div></div>
                )}
              </For>
              <For each={inspectorSnapshot()?.interaction_types ?? []}>
                {(type) => (
                  <div class="analytics-record-row"><div class="analytics-record-copy"><p class="analytics-record-title">Interaction: {type.label}</p><div class="analytics-record-grid"><p class="analytics-record-meta"><span class="analytics-record-key">ID</span><span class="analytics-record-value">{type.id}</span></p><p class="analytics-record-meta"><span class="analytics-record-key">State</span><span class="analytics-record-value">{formatArchiveState(type.is_archived)}</span></p></div></div></div>
                )}
              </For>
            </div>
          </Show>
        </article>
      </section>
    </div>
  );
}

export default StorageInspectorView;
