import { For, Show, createSignal } from "solid-js";
import type {
  InteractionTypeOption,
  RelationshipPersonOption,
} from "../../services/tauri/taskRecords";
import { formatSelectedPeopleLabel } from "./relationshipReferenceState";
import "./peoplePicker.css";

type RelationshipTaskFieldsProps = {
  people: RelationshipPersonOption[];
  interactionTypes: InteractionTypeOption[];
  peopleLoading: boolean;
  interactionTypesLoading: boolean;
  peopleError: unknown;
  interactionTypesError: unknown;
  selectedPersonIds: string[];
  interactionTypeId: string | null;
  onSelectedPersonIdsChange: (ids: string[]) => void;
  onInteractionTypeIdChange: (id: string | null) => void;
};

function RelationshipTaskFields(props: RelationshipTaskFieldsProps) {
  const isLoading = () => props.peopleLoading || props.interactionTypesLoading;
  const hasError = () => Boolean(props.peopleError || props.interactionTypesError);
  const [isPeopleOpen, setIsPeopleOpen] = createSignal(false);
  const [isInteractionOpen, setIsInteractionOpen] = createSignal(false);
  let peopleTrigger: HTMLButtonElement | undefined;
  let interactionTrigger: HTMLButtonElement | undefined;

  const selectedPeople = () =>
    props.people.filter((person) => props.selectedPersonIds.includes(person.id));

  const selectedInteraction = () =>
    props.interactionTypes.find((type) => type.id === props.interactionTypeId) ?? null;

  function togglePerson(personId: string) {
    const selected = new Set(props.selectedPersonIds);
    if (selected.has(personId)) selected.delete(personId);
    else selected.add(personId);
    props.onSelectedPersonIdsChange([...selected]);
  }

  function selectInteraction(typeId: string) {
    props.onInteractionTypeIdChange(typeId);
    setIsInteractionOpen(false);
  }

  return (
    <>
      <div class="field journal-dependent-field" onKeyDown={(event) => {
        if (event.key === "Escape" && isPeopleOpen()) {
          event.preventDefault();
          setIsPeopleOpen(false);
          peopleTrigger?.focus();
        }
      }}>
        <span>Люди</span>
        <Show when={isLoading()}>
          <p class="field-note">Loading people...</p>
        </Show>
        <Show when={hasError()}>
          <p class="response">Failed to load people. Relationship entry cannot be saved.</p>
        </Show>
        <Show when={!isLoading() && !hasError()}>
          <div class="task-people-picker">
            <button
              type="button"
              ref={peopleTrigger}
              class="task-people-picker-trigger"
              aria-expanded={isPeopleOpen()}
              aria-haspopup="dialog"
              onClick={() => {
                setIsPeopleOpen(!isPeopleOpen());
                peopleTrigger?.focus();
              }}
            >
              <span
                class="task-people-picker-trigger-label"
                classList={{ "is-placeholder": selectedPeople().length === 0 }}
              >
                {formatSelectedPeopleLabel(selectedPeople()) ?? "Выбрать людей"}
              </span>
              <span class="task-people-picker-trigger-meta">
                {isPeopleOpen() ? "Закрыть" : "▾"}
              </span>
            </button>

            <Show when={isPeopleOpen()}>
              <div
                class="task-people-picker-panel"
                role="dialog"
                aria-label="People selector"
              >
                <Show
                  when={props.people.length > 0}
                  fallback={
                    <p class="task-people-picker-status">
                      No active people are available.
                    </p>
                  }
                >
                  <div class="task-people-picker-options">
                    <For each={props.people}>
                      {(person) => {
                        const isSelected = () =>
                          props.selectedPersonIds.includes(person.id);
                        return (
                          <button
                            type="button"
                            class="task-people-picker-option"
                            classList={{ "is-selected": isSelected() }}
                            aria-pressed={isSelected()}
                            onClick={() => togglePerson(person.id)}
                          >
                            <span
                              class="task-people-picker-check"
                              classList={{ "is-checked": isSelected() }}
                              aria-hidden="true"
                            >
                              {isSelected() ? "✓" : ""}
                            </span>
                            <span class="task-people-picker-option-title">
                              {person.name}
                            </span>
                            <span class="task-people-picker-option-meta">
                              {person.relationship_type_label}
                            </span>
                          </button>
                        );
                      }}
                    </For>
                  </div>
                  <div class="task-people-picker-footer">
                    <span class="task-people-picker-summary">
                      {props.selectedPersonIds.length === 0
                        ? "No people selected"
                        : `${props.selectedPersonIds.length} selected`}
                    </span>
                    <button
                      type="button"
                      class="task-people-picker-done"
                      onClick={() => setIsPeopleOpen(false)}
                    >
                      Done
                    </button>
                  </div>
                </Show>
              </div>
            </Show>
          </div>
        </Show>
      </div>

      <div class="field journal-dependent-field" onKeyDown={(event) => {
        if (event.key === "Escape" && isInteractionOpen()) {
          event.preventDefault();
          setIsInteractionOpen(false);
          interactionTrigger?.focus();
        }
      }}>
        <span>Взаимодействие</span>
        <Show when={isLoading()}>
          <p class="field-note">Loading interaction types...</p>
        </Show>
        <Show when={hasError()}>
          <p class="response">Failed to load interaction types. Relationship entry cannot be saved.</p>
        </Show>
        <Show when={!isLoading() && !hasError()}>
          <div class="task-interaction-picker">
            <button
              type="button"
              class="task-interaction-picker-trigger"
              ref={interactionTrigger}
              aria-expanded={isInteractionOpen()}
              aria-haspopup="dialog"
              onClick={() => {
                setIsInteractionOpen(!isInteractionOpen());
                interactionTrigger?.focus();
              }}
            >
              <span
                class="task-interaction-picker-trigger-label"
                classList={{ "is-placeholder": !selectedInteraction() }}
              >
                {selectedInteraction()?.label ?? "Выбрать тип"}
              </span>
              <span class="task-interaction-picker-trigger-meta">
                {isInteractionOpen() ? "Закрыть" : "▾"}
              </span>
            </button>

            <Show when={isInteractionOpen()}>
              <div
                class="task-interaction-picker-panel"
                role="dialog"
                aria-label="Interaction type selector"
              >
                <Show
                  when={props.interactionTypes.length > 0}
                  fallback={
                    <p class="task-interaction-picker-status">
                      No active interaction types are available.
                    </p>
                  }
                >
                  <div class="task-interaction-picker-options">
                    <For each={props.interactionTypes}>
                      {(type) => {
                        const isSelected = () => type.id === props.interactionTypeId;
                        return (
                          <button
                            type="button"
                            class="task-interaction-picker-option"
                            classList={{ "is-selected": isSelected() }}
                            aria-pressed={isSelected()}
                            onClick={() => selectInteraction(type.id)}
                          >
                            <span
                              class="task-interaction-picker-check"
                              classList={{ "is-checked": isSelected() }}
                              aria-hidden="true"
                            >
                              {isSelected() ? "✓" : ""}
                            </span>
                            <span class="task-interaction-picker-option-title">
                              {type.label}
                            </span>
                          </button>
                        );
                      }}
                    </For>
                  </div>
                </Show>
              </div>
            </Show>
          </div>
        </Show>
      </div>
    </>
  );
}

export default RelationshipTaskFields;
