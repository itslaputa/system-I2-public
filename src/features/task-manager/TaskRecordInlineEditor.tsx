import { For, Show, createMemo, createResource, createSignal } from "solid-js";
import type { TaskCategoryNode } from "../../services/tauri/taskCategories";
import {
  loadTaskProjectList,
  type TaskProjectNode,
} from "../../services/tauri/taskProjects";
import {
  type TaskRecord,
  updateTaskRecord,
} from "../../services/tauri/taskRecords";
import {
  GoalPicker,
  loadGoalDraft,
  type GoalDraftState,
} from "./GoalPicker";
import {
  loadActiveInteractionTypes,
  loadActiveRelationshipPeople,
} from "../../services/tauri/relationships";
import { parseTaskDurationToMinutes } from "./taskManagerFormatting";
import RelationshipTaskFields from "./RelationshipTaskFields";
import {
  collectLegacyRelationshipCategoryIds,
  isRelationshipRootCategory,
} from "./relationshipCategoryRules";
import {
  isRelationshipReferenceDataUnavailable,
  mergeReferenceOptions,
  sameIds,
} from "./relationshipReferenceState";

type TaskCategoryOption = {
  id: string;
  label: string;
};

type TaskRecordInlineEditorProps = {
  task: TaskRecord;
  categoryTree: TaskCategoryNode[];
  onCancel: () => void;
  onSaved: (task: TaskRecord) => void | Promise<void>;
};

export function buildTaskCategoryOptions(
  nodes: TaskCategoryNode[],
  parentLabels: string[] = [],
): TaskCategoryOption[] {
  return nodes.flatMap((node) => {
    const pathLabels = [...parentLabels, node.label];
    const option = {
      id: node.id,
      label: pathLabels.join(" / "),
    };

    return [option, ...buildTaskCategoryOptions(node.children ?? [], pathLabels)];
  });
}

function formatProjectOption(project: TaskProjectNode) {
  return `${project.label}${project.is_done ? " (done)" : ""}`;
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

function TaskRecordInlineEditor(props: TaskRecordInlineEditorProps) {
  const [categoryId, setCategoryId] = createSignal(props.task.category_id);
  const [projectId, setProjectId] = createSignal<string | null>(
    props.task.project_id,
  );
  const [date, setDate] = createSignal(props.task.date);
  const [duration, setDuration] = createSignal(String(props.task.time_length));
  const [note, setNote] = createSignal(props.task.note ?? "");
  const [isClosingTask, setIsClosingTask] = createSignal(
    props.task.is_project_closing_task,
  );
  const [selectedPersonIds, setSelectedPersonIds] = createSignal(
    props.task.relationship?.participants.map((person) => person.id) ?? [],
  );
  const [interactionTypeId, setInteractionTypeId] = createSignal<string | null>(
    props.task.relationship?.interaction_type.id ?? null,
  );
  const [isLegacyRootConversion, setIsLegacyRootConversion] = createSignal(false);
  const [goalDraft, setGoalDraft] = createSignal<GoalDraftState>(loadGoalDraft(props.task.goalIds ?? []));
  const [isSaving, setIsSaving] = createSignal(false);
  const [errorText, setErrorText] = createSignal<string | null>(null);
  const [projects] = createResource(loadTaskProjectList);
  const [relationshipPeople] = createResource(loadActiveRelationshipPeople);
  const [interactionTypes] = createResource(loadActiveInteractionTypes);
  const legacyCategoryIds = createMemo(() =>
    collectLegacyRelationshipCategoryIds(props.categoryTree),
  );
  const integrityError = createMemo(() =>
    props.task.relationship_integrity_error ||
    (props.task.relationship && props.task.relationship.participants.length === 0
      ? "Запись об отношениях неполная, поэтому её нельзя редактировать обычным способом."
      : null),
  );
  const isStructured = () => Boolean(props.task.relationship && !integrityError());
  const isLegacyRoot = () =>
    isRelationshipRootCategory(props.task.category_id) && !props.task.relationship;
  const isRelationshipDraft = () =>
    isRelationshipRootCategory(categoryId()) &&
    (isStructured() || !isLegacyRoot() || isLegacyRootConversion());
  const categoryOptions = createMemo(() => {
    const options = buildTaskCategoryOptions(props.categoryTree).filter(
      (option) =>
        !legacyCategoryIds().has(option.id) || option.id === props.task.category_id,
    );

    if (!options.some((option) => option.id === props.task.category_id)) {
      return [
        {
          id: props.task.category_id,
          label: `Unknown category (${props.task.category_id})`,
        },
        ...options,
      ];
    }

    return options;
  });
  const parsedDuration = createMemo(() => parseTaskDurationToMinutes(duration()));
  const availablePeople = createMemo(() => mergeReferenceOptions(
    relationshipPeople() ?? [],
    props.task.relationship?.participants ?? [],
  ));
  const availableInteractionTypes = createMemo(() => mergeReferenceOptions(
    interactionTypes() ?? [],
    props.task.relationship?.interaction_type
      ? [props.task.relationship.interaction_type]
      : [],
  ));
  const relationshipReferenceDataUnavailable = () =>
    isRelationshipReferenceDataUnavailable({
      peopleLoading: relationshipPeople.loading,
      interactionTypesLoading: interactionTypes.loading,
      peopleError: relationshipPeople.error,
      interactionTypesError: interactionTypes.error,
      peopleCount: availablePeople().length,
      interactionTypeCount: availableInteractionTypes().length,
    });

  function handleCategoryChange(nextCategoryId: string) {
    setCategoryId(nextCategoryId);
    if (!isRelationshipRootCategory(nextCategoryId)) {
      setSelectedPersonIds([]);
      setInteractionTypeId(null);
      setIsLegacyRootConversion(false);
    }
    if (isRelationshipRootCategory(nextCategoryId)) {
      setProjectId(null);
      setIsClosingTask(false);
    }
  }

  async function handleSave() {
    if (integrityError()) {
      setErrorText(integrityError());
      return;
    }
    const minutes = parsedDuration();

    if (minutes === null) {
      setErrorText("Enter minutes like 90 or hours.minutes like 1.30.");
      return;
    }

    if (!isRelationshipDraft() && isClosingTask() && !projectId()) {
      setErrorText("Чтобы закрыть проект записью, выберите проект.");
      return;
    }

    if (
      isRelationshipDraft() &&
      (relationshipReferenceDataUnavailable() || !interactionTypeId() || selectedPersonIds().length === 0)
    ) {
      setErrorText("После загрузки справочников выберите хотя бы одного человека и тип взаимодействия.");
      return;
    }

    const relationship = isRelationshipDraft()
      ? isStructured() &&
        interactionTypeId() === props.task.relationship?.interaction_type.id &&
        sameIds(selectedPersonIds(), props.task.relationship?.participants.map((person) => person.id) ?? [])
        ? { action: "keep" as const }
        : {
            action: "set" as const,
            interactionTypeId: interactionTypeId()!,
            personIds: selectedPersonIds(),
          }
      : isStructured()
        ? { action: "clear" as const }
        : undefined;

    setIsSaving(true);
    setErrorText(null);

    try {
      const updatedTask = await updateTaskRecord({
        taskId: props.task.id,
        categoryId: categoryId(),
        projectId: isRelationshipDraft() ? null : projectId(),
        taskDate: date(),
        durationMinutes: minutes,
        isProjectClosingTask: isRelationshipDraft() ? false : isClosingTask(),
        note: note().trim() ? note().trim() : null,
        relationship,
        goalIds: goalDraft().manual,
      });
      await props.onSaved(updatedTask);
    } catch (error) {
      setErrorText(getErrorMessage(error, "Не удалось обновить запись."));
    } finally {
      setIsSaving(false);
    }
  }

  return (
    <div class="task-record-editor">
      <div class="task-record-editor-grid">
        <label class="task-record-editor-field">
          <span>Категория</span>
          <select
            class="input-field task-record-select"
            value={categoryId()}
            onChange={(event) => handleCategoryChange(event.currentTarget.value)}
          >
            <For each={categoryOptions()}>
              {(option) => <option value={option.id}>{option.label}</option>}
            </For>
          </select>
        </label>

        <Show when={isLegacyRoot() && !isLegacyRootConversion()}>
          <div class="task-record-editor-field">
            <span>Формат отношений</span>
            <button
              type="button"
              class="record-edit-button"
              onClick={() => setIsLegacyRootConversion(true)}
            >
              Перевести запись в новый формат отношений
            </button>
          </div>
        </Show>

        <Show when={isRelationshipDraft()}>
          <RelationshipTaskFields
            people={availablePeople()}
            interactionTypes={availableInteractionTypes()}
            peopleLoading={relationshipPeople.loading}
            interactionTypesLoading={interactionTypes.loading}
            peopleError={relationshipPeople.error}
            interactionTypesError={interactionTypes.error}
            selectedPersonIds={selectedPersonIds()}
            interactionTypeId={interactionTypeId()}
            onSelectedPersonIdsChange={setSelectedPersonIds}
            onInteractionTypeIdChange={setInteractionTypeId}
          />
        </Show>

        <Show when={!isRelationshipDraft()}>
        <label class="task-record-editor-field">
          <span>Проект</span>
          <select
            class="input-field task-record-select"
            value={projectId() ?? ""}
            onChange={(event) => {
              const nextProjectId = event.currentTarget.value || null;
              setProjectId(nextProjectId);

              if (!nextProjectId) {
                setIsClosingTask(false);
              }
            }}
          >
            <option value="">Без проекта</option>
            <For each={projects() ?? []}>
              {(project) => (
                <option value={project.id}>{formatProjectOption(project)}</option>
              )}
            </For>
          </select>
        </label>
        </Show>

        <label class="task-record-editor-field">
          <span>Дата</span>
          <input
            class="input-field"
            type="date"
            value={date()}
            onInput={(event) => setDate(event.currentTarget.value)}
          />
        </label>

        <label class="task-record-editor-field">
          <span>Длительность</span>
          <input
            class="input-field"
            type="text"
            inputMode="decimal"
            value={duration()}
            onInput={(event) => setDuration(event.currentTarget.value)}
          />
        </label>
      </div>

      <label class="task-record-editor-field">
        <span>Заметка</span>
        <textarea
          class="input-field textarea-field"
          rows="2"
          value={note()}
          onInput={(event) => setNote(event.currentTarget.value)}
        />
      </label>

      <GoalPicker
        value={goalDraft().manual}
        onChange={(nextIds) => setGoalDraft({ ...goalDraft(), manual: nextIds })}
        label="Цели"
      />

      <div class="task-record-editor-footer">
        <Show when={!isRelationshipDraft()}>
        <label class="task-record-editor-check">
          <input
            type="checkbox"
            checked={isClosingTask()}
            disabled={!projectId()}
            onChange={(event) => setIsClosingTask(event.currentTarget.checked)}
          />
          <span>Закрыть проект этой записью</span>
        </label>
        </Show>

        <div class="task-record-editor-actions">
          <button
            type="button"
            class="record-edit-button"
            disabled={
              isSaving() ||
              Boolean(integrityError()) ||
              (isRelationshipDraft() && relationshipReferenceDataUnavailable())
            }
            onClick={() => void handleSave()}
          >
            {isSaving() ? "Сохраняем…" : "Сохранить"}
          </button>
          <button
            type="button"
            class="settings-category-log-button"
            disabled={isSaving()}
            onClick={props.onCancel}
          >
            Отмена
          </button>
        </div>
      </div>

      <Show when={projects.loading}>
        <p class="task-record-editor-note">Загрузка проектов…</p>
      </Show>
      <Show when={projects.error}>
        <p class="task-record-editor-error">Не удалось загрузить список проектов.</p>
      </Show>
      <Show when={integrityError()}>
        <p class="task-record-editor-error">{integrityError()}</p>
      </Show>
      <Show when={errorText()}>
        <p class="task-record-editor-error">{errorText()}</p>
      </Show>
    </div>
  );
}

export default TaskRecordInlineEditor;
