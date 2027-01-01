import { For, Show, createMemo, createResource, createSignal } from "solid-js";
import { loadPlanningGoals } from "../../services/tauri/goals";
import "./goalPicker.css";

export type GoalPickerOption = {
  id: string;
  title: string;
  status: string;
  directionId: string | null;
};

type GoalPickerProps = {
  value: string[];
  extraOptions?: GoalPickerOption[];
  loadError?: unknown;
  onRetry?: () => void;
  disabled?: boolean;
  onChange: (goalIds: string[]) => void;
  label?: string;
};

function formatGoalOption(option: GoalPickerOption) {
  const suffix =
    option.status === "archived"
      ? " (архив)"
      : option.status === "achieved"
        ? " (достигнута)"
        : option.status === "closed"
          ? " (закрыта)"
          : option.status === "overdue"
            ? " (просрочена)"
            : "";
  return `${option.title}${suffix}`;
}

export function GoalPicker(props: GoalPickerProps) {
  const [isOpen, setIsOpen] = createSignal(false);
  const [query, setQuery] = createSignal("");
  let trigger: HTMLButtonElement | undefined;
  const [goalsResource, { refetch }] = createResource(() => loadPlanningGoals());

  const activeOptions = createMemo<GoalPickerOption[]>(() => {
    if (goalsResource.error || !goalsResource()) return [];
    return (goalsResource()?.items ?? []).map((goal) => ({
      id: goal.id,
      title: goal.title,
      status: goal.status,
      directionId: goal.directionId,
    }));
  });

  const options = createMemo(() => {
    const map = new Map<string, GoalPickerOption>();
    for (const option of props.extraOptions ?? []) map.set(option.id, option);
    for (const option of activeOptions()) {
      if (!map.has(option.id)) map.set(option.id, option);
    }
    return [...map.values()];
  });

  const selectedOptions = createMemo(() =>
    props.value
      .map((id) => options().find((option) => option.id === id))
      .filter((option): option is GoalPickerOption => Boolean(option)),
  );

  const visibleOptions = createMemo(() => {
    const normalized = query().trim().toLowerCase();
    if (!normalized) return options();
    return options().filter((option) => option.title.toLowerCase().includes(normalized));
  });

  const loadFailed = () => Boolean(goalsResource.error || props.loadError);

  function toggle(id: string) {
    if (props.disabled) return;
    if (props.value.includes(id)) {
      props.onChange(props.value.filter((item) => item !== id));
    } else {
      props.onChange([...props.value, id]);
    }
  }

  return (
    <div class="field journal-dependent-field goal-picker" onKeyDown={(event) => {
      if (event.key === "Escape" && isOpen()) {
        event.preventDefault();
        setIsOpen(false);
        trigger?.focus();
      }
    }}>
      <span>{props.label ?? "Цели"} <small>необязательно</small></span>
      <div class="goal-picker-control">
        <button
          type="button"
          ref={trigger}
          class="goal-picker-trigger"
          disabled={props.disabled}
          aria-expanded={isOpen()}
          aria-haspopup="dialog"
          onClick={() => {
            if (!isOpen()) void refetch();
            setIsOpen(!isOpen());
            trigger?.focus();
          }}
        >
          <Show
            when={selectedOptions().length > 0}
            fallback={
              <span class="goal-picker-placeholder">
                {loadFailed() ? "Цели недоступны — можно сохранить без целей" : "Выбрать цели"}
              </span>
            }
          >
            <span class="goal-picker-chips">
              <For each={selectedOptions()}>
                {(option) => (
                  <span class="goal-picker-chip">
                    {option.title}
                    <Show when={option.status !== "active" && option.status !== "overdue"}>
                      <em> · {option.status === "archived" ? "архив" : option.status === "achieved" ? "достигнута" : option.status === "closed" ? "закрыта" : ""}</em>
                    </Show>
                    <span
                      class="goal-picker-chip-remove"
                      role="button"
                      tabIndex={0}
                      aria-label={`Убрать цель ${option.title}`}
                      onClick={(event) => {
                        event.stopPropagation();
                        if (!props.disabled) props.onChange(props.value.filter((id) => id !== option.id));
                      }}
                      onKeyDown={(event) => {
                        if (event.key === "Enter" || event.key === " ") {
                          event.preventDefault();
                          event.stopPropagation();
                          if (!props.disabled) props.onChange(props.value.filter((id) => id !== option.id));
                        }
                      }}
                    >
                      ×
                    </span>
                  </span>
                )}
              </For>
            </span>
          </Show>
          <span class="goal-picker-trigger-meta" aria-hidden="true">
            {isOpen() ? "▴" : "▾"}
          </span>
        </button>
        <Show when={props.value.length > 0 && !props.disabled}>
          <button
            type="button"
            class="goal-picker-clear"
            onClick={() => props.onChange([])}
          >
            Очистить
          </button>
        </Show>
      </div>
      <Show when={loadFailed()}>
        <p class="goal-picker-error" role="alert">
          Не удалось загрузить цели.{" "}
          <button
            type="button"
            class="goal-picker-retry"
            onClick={() => {
              void refetch();
              props.onRetry?.();
            }}
          >
            Повторить
          </button>
          {" "}— можно сохранить запись без целей.
        </p>
      </Show>
      <Show when={isOpen()}>
        <div class="goal-picker-panel" role="dialog" aria-label="Выбор целей">
          <input
            class="input-field goal-picker-search"
            placeholder="Поиск цели"
            value={query()}
            onInput={(event) => setQuery(event.currentTarget.value)}
          />
          <Show when={goalsResource.loading && !goalsResource()}>
            <p class="goal-picker-status">Загружаю цели…</p>
          </Show>
          <Show when={!goalsResource.loading && visibleOptions().length === 0}>
            <p class="goal-picker-status">
              {loadFailed() ? "Список целей недоступен." : "Целей пока нет."}
            </p>
          </Show>
          <div class="goal-picker-options">
            <For each={visibleOptions()}>
              {(option) => {
                const isSelected = () => props.value.includes(option.id);
                const isArchived = () => option.status === "archived";
                return (
                  <button
                    type="button"
                    class="goal-picker-option"
                    classList={{ "is-selected": isSelected(), "is-archived": isArchived() }}
                    disabled={isArchived() && !isSelected()}
                    aria-pressed={isSelected()}
                    onClick={() => toggle(option.id)}
                  >
                    <span class="goal-picker-check" aria-hidden="true">{isSelected() ? "✓" : ""}</span>
                    <span class="goal-picker-option-title">{formatGoalOption(option)}</span>
                  </button>
                );
              }}
            </For>
          </div>
        </div>
      </Show>
    </div>
  );
}

export type GoalDraftState = {
  /** Goals selected manually by the user. */
  manual: string[];
  /** Goals auto-suggested from the currently selected project and not dismissed. */
  auto: string[];
  /** Goals the user explicitly removed per project id; never re-added for the same project. */
  dismissedByProject: Record<string, string[]>;
  /** Project id for which `auto` was computed. */
  autoProjectId: string | null;
};

export function emptyGoalDraft(): GoalDraftState {
  return {
    manual: [],
    auto: [],
    dismissedByProject: {},
    autoProjectId: null,
  };
}

/** Final set sent to the server: manual first, then suggestions, deduplicated. */
export function goalDraftSelection(state: GoalDraftState): string[] {
  const result: string[] = [];
  for (const id of [...state.manual, ...state.auto]) {
    if (!result.includes(id)) result.push(id);
  }
  return result;
}

/**
 * Applies a project selection to the draft. Only auto-suggested labels are
 * replaced; manual labels are preserved. Dismissed suggestions for a project
 * stay dismissed when the same project is selected again.
 */
export function applyProjectToGoalDraft(
  state: GoalDraftState,
  projectId: string | null,
  projectGoalIds: string[],
): GoalDraftState {
  if (projectId === null) {
    return { ...state, auto: [], autoProjectId: null };
  }
  const dismissed = new Set(state.dismissedByProject[projectId] ?? []);
  const manualSet = new Set(state.manual);
  const auto = projectGoalIds.filter((id) => !dismissed.has(id) && !manualSet.has(id));
  return { ...state, auto, autoProjectId: projectId };
}

/** Toggles a goal from the picker. Removing a suggested goal remembers the refusal. */
export function toggleGoalInDraft(state: GoalDraftState, goalId: string): GoalDraftState {
  if (state.auto.includes(goalId)) {
    return removeGoalFromDraft(state, goalId);
  }
  if (state.manual.includes(goalId)) {
    return { ...state, manual: state.manual.filter((id) => id !== goalId) };
  }
  return { ...state, manual: [...state.manual, goalId] };
}

/** Removes a goal from the visible selection. Auto-suggested removals are remembered. */
export function removeGoalFromDraft(state: GoalDraftState, goalId: string): GoalDraftState {
  if (state.auto.includes(goalId)) {
    const projectId = state.autoProjectId;
    return {
      ...state,
      auto: state.auto.filter((id) => id !== goalId),
      dismissedByProject: projectId
        ? {
            ...state.dismissedByProject,
            [projectId]: [...new Set([...(state.dismissedByProject[projectId] ?? []), goalId])],
          }
        : state.dismissedByProject,
    };
  }
  return { ...state, manual: state.manual.filter((id) => id !== goalId) };
}

/** Clears every visible goal. Suggested ones are marked dismissed for the current project. */
export function clearGoalDraft(state: GoalDraftState): GoalDraftState {
  let next = state;
  for (const id of [...state.auto]) {
    next = removeGoalFromDraft(next, id);
  }
  return { ...next, manual: [] };
}

/** Explicit reset: clears labels and remembered refusals. */
export function resetGoalDraft(): GoalDraftState {
  return emptyGoalDraft();
}

/** Applies a saved/loaded set of links to the draft (editor). */
export function loadGoalDraft(goalIds: string[]): GoalDraftState {
  return { manual: [...goalIds], auto: [], dismissedByProject: {}, autoProjectId: null };
}
