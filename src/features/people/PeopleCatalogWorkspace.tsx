import {
  For,
  Show,
  createEffect,
  createMemo,
  createResource,
  createSignal,
} from "solid-js";
import {
  addRelationshipPerson,
  addInteractionType,
  deleteRelationshipPerson,
  loadRelationshipPeopleList,
  loadInteractionTypeList,
  setRelationshipPersonArchived,
  updateRelationshipPerson,
  updateInteractionType,
  type RelationshipPersonItem,
  type RelationshipTypeItem,
} from "../../services/tauri/relationships";
import {
  filterPeople,
  filterTypes,
  formatRecordCount,
  type PersonStatusFilter,
} from "./peopleCatalogModel";
import "./peopleCatalog.css";

const STATUS_FILTER_OPTIONS: ReadonlyArray<{
  id: PersonStatusFilter;
  label: string;
}> = [
  { id: "all", label: "Все" },
  { id: "active", label: "Активные" },
  { id: "archived", label: "Архивные" },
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

function PeopleCatalogWorkspace() {
  const [peopleList, { refetch: refetchPeople }] = createResource(
    loadRelationshipPeopleList,
  );
  const [typeList, { refetch: refetchTypes }] =
    createResource(loadInteractionTypeList);

  const [searchQuery, setSearchQuery] = createSignal("");
  const [statusFilter, setStatusFilter] =
    createSignal<PersonStatusFilter>("all");

  const [newPersonName, setNewPersonName] = createSignal("");
  const [newPersonTypeId, setNewPersonTypeId] = createSignal("");
  const [editingPersonId, setEditingPersonId] = createSignal<string | null>(
    null,
  );
  const [editPersonName, setEditPersonName] = createSignal("");
  const [editPersonTypeId, setEditPersonTypeId] = createSignal("");

  const [newTypeLabel, setNewTypeLabel] = createSignal("");
  const [editingTypeId, setEditingTypeId] = createSignal<string | null>(null);
  const [editTypeLabel, setEditTypeLabel] = createSignal("");

  const [catalogError, setCatalogError] = createSignal<string | null>(null);
  const [typeError, setTypeError] = createSignal<string | null>(null);

  const [isAddingPerson, setIsAddingPerson] = createSignal(false);
  const [isAddingType, setIsAddingType] = createSignal(false);
  const [savingPersonId, setSavingPersonId] = createSignal<string | null>(null);
  const [archivingPersonId, setArchivingPersonId] = createSignal<string | null>(
    null,
  );
  const [deletingPersonId, setDeletingPersonId] = createSignal<string | null>(
    null,
  );
  const [pendingDeletePersonId, setPendingDeletePersonId] =
    createSignal<string | null>(null);
  const [savingTypeId, setSavingTypeId] = createSignal<string | null>(null);

  const filteredPeople = createMemo(() =>
    filterPeople(peopleList() ?? [], {
      query: searchQuery(),
      statusFilter: statusFilter(),
    }),
  );

  const filteredTypes = createMemo(() =>
    filterTypes(typeList() ?? [], { query: searchQuery() }),
  );

  createEffect(() => {
    const people = peopleList();
    const editingId = editingPersonId();
    const pendingId = pendingDeletePersonId();

    if (editingId && people && !people.some((p) => p.personId === editingId)) {
      setEditingPersonId(null);
    }

    if (pendingId && people && !people.some((p) => p.personId === pendingId)) {
      setPendingDeletePersonId(null);
    }
  });

  createEffect(() => {
    const types = typeList();
    const editingId = editingTypeId();

    if (editingId && types && !types.some((type) => type.typeId === editingId)) {
      setEditingTypeId(null);
    }

  });

  async function refreshCatalog() {
    await Promise.all([refetchPeople(), refetchTypes()]);

  }

  async function handleAddPerson() {
    const trimmedName = newPersonName().trim();
    const relationshipLabel = newPersonTypeId().trim();

    if (!trimmedName) {
      setCatalogError("Введите имя человека.");
      return;
    }

    if (!relationshipLabel) {
      setCatalogError("Введите, кто этот человек вам.");
      return;
    }

    setIsAddingPerson(true);
    setCatalogError(null);

    try {
      await addRelationshipPerson({ name: trimmedName, relationshipLabel });
      setNewPersonName("");
      await refreshCatalog();
    } catch (error) {
      setCatalogError(getErrorMessage(error, "Не удалось добавить человека."));
    } finally {
      setIsAddingPerson(false);
    }
  }

  function startPersonEdit(person: RelationshipPersonItem) {
    setEditingPersonId(person.personId);
    setEditPersonName(person.name);
    setEditPersonTypeId(person.relationshipTypeLabel);
    setCatalogError(null);
  }

  function cancelPersonEdit() {
    setEditingPersonId(null);
    setCatalogError(null);
  }

  async function handleSavePersonEdit(person: RelationshipPersonItem) {
    const trimmedName = editPersonName().trim();
    const relationshipLabel = editPersonTypeId().trim();

    if (!trimmedName) {
      setCatalogError("Введите имя человека.");
      return;
    }

    if (!relationshipLabel) {
      setCatalogError("Введите, кто этот человек вам.");
      return;
    }

    setSavingPersonId(person.personId);
    setCatalogError(null);

    try {
      await updateRelationshipPerson({
        personId: person.personId,
        name: trimmedName,
        relationshipLabel,
      });
      setEditingPersonId(null);
      await refreshCatalog();
    } catch (error) {
      setCatalogError(getErrorMessage(error, "Не удалось сохранить человека."));
    } finally {
      setSavingPersonId(null);
    }
  }

  async function handleTogglePersonArchive(person: RelationshipPersonItem) {
    setArchivingPersonId(person.personId);
    setCatalogError(null);

    try {
      await setRelationshipPersonArchived({
        personId: person.personId,
        archived: !person.isArchived,
      });
      await refreshCatalog();
    } catch (error) {
      setCatalogError(
        getErrorMessage(error, "Не удалось изменить состояние архива."),
      );
    } finally {
      setArchivingPersonId(null);
    }
  }

  async function handleDeletePerson(person: RelationshipPersonItem) {
    if (pendingDeletePersonId() !== person.personId) {
      setPendingDeletePersonId(person.personId);
      setCatalogError(null);
      return;
    }

    setDeletingPersonId(person.personId);
    setCatalogError(null);

    try {
      await deleteRelationshipPerson({ personId: person.personId });
      await refreshCatalog();
    } catch (error) {
      setCatalogError(getErrorMessage(error, "Не удалось удалить человека."));
    } finally {
      setDeletingPersonId(null);
      setPendingDeletePersonId(null);
    }
  }

  async function handleAddType() {
    const trimmedLabel = newTypeLabel().trim();

    if (!trimmedLabel) {
      setTypeError("Введите название типа.");
      return;
    }

    setIsAddingType(true);
    setTypeError(null);

    try {
      await addInteractionType({ label: trimmedLabel });
      setNewTypeLabel("");
      await refreshCatalog();
    } catch (error) {
      setTypeError(getErrorMessage(error, "Не удалось добавить тип."));
    } finally {
      setIsAddingType(false);
    }
  }

  function startTypeEdit(type: RelationshipTypeItem) {
    setEditingTypeId(type.typeId);
    setEditTypeLabel(type.label);
    setTypeError(null);
  }

  function cancelTypeEdit() {
    setEditingTypeId(null);
    setTypeError(null);
  }

  async function handleSaveTypeEdit(type: RelationshipTypeItem) {
    const trimmedLabel = editTypeLabel().trim();

    if (!trimmedLabel) {
      setTypeError("Введите название типа.");
      return;
    }

    setSavingTypeId(type.typeId);
    setTypeError(null);

    try {
      await updateInteractionType({ typeId: type.typeId, label: trimmedLabel });
      setEditingTypeId(null);
      await refreshCatalog();
    } catch (error) {
      setTypeError(getErrorMessage(error, "Не удалось сохранить тип."));
    } finally {
      setSavingTypeId(null);
    }
  }


  return (
    <section class="dashboard people-catalog-layout">
      <article class="panel people-catalog-panel">
        <div class="panel-copy">
          <div>
            <p class="section-label">People Catalog</p>
            <h2>Люди</h2>
          </div>
          <span class="stat-pill">{filteredPeople().length} показано</span>
        </div>

        <div class="people-catalog-composer">
          <div class="people-catalog-composer-head">
            <div>
              <p class="section-label">Новая карточка</p>
              <h3>Добавить человека</h3>
            </div>
            <p class="people-catalog-composer-hint">
              Человек появится в каталоге и в выборе при записи «Отношения».
            </p>
          </div>

          <div class="people-catalog-composer-grid">
            <label class="field">
              <span>Имя человека</span>
              <input
                class="input-field"
                type="text"
                value={newPersonName()}
                placeholder="Новое имя"
                onInput={(event) => {
                  setNewPersonName(event.currentTarget.value);
                  setCatalogError(null);
                }}
                onKeyDown={(event) => {
                  if (event.key === "Enter") {
                    event.preventDefault();
                    void handleAddPerson();
                  }
                }}
              />
            </label>

            <label class="field">
              <span>Кто этот человек мне</span>
              <input class="input-field" type="text" value={newPersonTypeId()}
                placeholder="Например: коллега, сестра, сосед"
                onInput={(event) => { setNewPersonTypeId(event.currentTarget.value); setCatalogError(null); }} />
            </label>

            <button
              type="button"
              class="people-catalog-composer-submit"
              disabled={
                isAddingPerson() ||
                newPersonName().trim().length === 0 ||
                newPersonTypeId().trim().length === 0
              }
              onClick={() => void handleAddPerson()}
            >
              {isAddingPerson() ? "Добавление..." : "Добавить"}
            </button>
          </div>

          <Show when={catalogError()}>
            <p class="people-catalog-status is-error">{catalogError()}</p>
          </Show>
        </div>

        <div class="people-catalog-filter-stack">
          <label class="field">
            <span>Поиск</span>
            <input
              class="input-field"
              type="text"
              value={searchQuery()}
              placeholder="Имя или тип"
              onInput={(event) => setSearchQuery(event.currentTarget.value)}
            />
          </label>

          <div class="field">
            <span>Статус</span>
            <div class="people-catalog-filter-group">
              <For each={STATUS_FILTER_OPTIONS}>
                {(option) => (
                  <button
                    type="button"
                    class="people-filter-chip"
                    classList={{ "is-active": statusFilter() === option.id }}
                    onClick={() => setStatusFilter(option.id)}
                  >
                    {option.label}
                  </button>
                )}
              </For>
            </div>
          </div>
        </div>

        <Show when={catalogError()}>
          <p class="people-catalog-status is-error">{catalogError()}</p>
        </Show>

        <Show when={peopleList.loading}>
          <p class="people-catalog-status">Загрузка людей...</p>
        </Show>

        <Show when={peopleList.error}>
          <p class="people-catalog-status is-error">
            Не удалось загрузить список людей.
          </p>
        </Show>

        <Show
          when={
            !peopleList.loading &&
            !peopleList.error &&
            filteredPeople().length === 0
          }
        >
          <p class="people-catalog-status">Нет людей по текущим фильтрам.</p>
        </Show>

        <Show
          when={
            !peopleList.loading &&
            !peopleList.error &&
            filteredPeople().length > 0
          }
        >
          <div class="people-catalog-list">
            <For each={filteredPeople()}>
              {(person) => (
                <div
                  class="people-catalog-row"
                  classList={{ "is-archived": person.isArchived }}
                >
                  <Show
                    when={editingPersonId() === person.personId}
                    fallback={
                      <>
                        <div class="people-catalog-row-head">
                          <span class="people-catalog-title">{person.name}</span>
                          <Show when={person.isArchived}>
                            <span class="people-archived-badge">В архиве</span>
                          </Show>
                        </div>
                        <p class="people-catalog-meta">
                          {person.relationshipTypeLabel} ·{" "}
                          {formatRecordCount(person.taskCount)}
                        </p>
                        <div class="people-catalog-actions">
                          <button
                            type="button"
                            class="people-action-button"
                            onClick={() => startPersonEdit(person)}
                          >
                            Редактировать
                          </button>
                          <button
                            type="button"
                            class="people-action-button"
                            disabled={
                              archivingPersonId() === person.personId
                            }
                            onClick={() =>
                              void handleTogglePersonArchive(person)}
                          >
                            {archivingPersonId() === person.personId
                              ? "Сохранение..."
                              : person.isArchived
                                ? "Вернуть"
                                : "Архивировать"}
                          </button>
                          <button
                            type="button"
                            class="people-action-button is-danger"
                            classList={{
                              "is-danger-armed":
                                pendingDeletePersonId() === person.personId,
                            }}
                            disabled={deletingPersonId() === person.personId}
                            onClick={() => void handleDeletePerson(person)}
                          >
                            {deletingPersonId() === person.personId
                              ? "Удаление..."
                              : pendingDeletePersonId() === person.personId
                                ? "Точно удалить?"
                                : "Удалить"}
                          </button>
                        </div>
                      </>
                    }
                  >
                    <div class="people-catalog-edit">
                      <label class="field">
                        <span>Имя</span>
                        <input
                          class="input-field"
                          type="text"
                          value={editPersonName()}
                          onInput={(event) =>
                            setEditPersonName(event.currentTarget.value)}
                        />
                      </label>
                      <label class="field">
                        <span>Кто этот человек мне</span>
                        <input class="input-field" type="text" value={editPersonTypeId()}
                          onInput={(event) => setEditPersonTypeId(event.currentTarget.value)} />
                      </label>
                      <div class="people-catalog-actions">
                        <button
                          type="button"
                          class="action-button"
                          disabled={savingPersonId() === person.personId}
                          onClick={() => void handleSavePersonEdit(person)}
                        >
                          {savingPersonId() === person.personId
                            ? "Сохранение..."
                            : "Сохранить"}
                        </button>
                        <button
                          type="button"
                          class="people-action-button"
                          onClick={cancelPersonEdit}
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
        </Show>
      </article>

      <article class="panel people-types-panel">
        <div class="panel-copy">
          <div>
            <p class="section-label">Interaction Types</p>
            <h2>Типы взаимодействия</h2>
          </div>
          <span class="stat-pill">{filteredTypes().length} показано</span>
        </div>

        <div class="people-catalog-composer">
          <label class="field">
            <span>Название типа</span>
            <input
              class="input-field"
              type="text"
              value={newTypeLabel()}
              placeholder="Например: Коллега"
              onInput={(event) => {
                setNewTypeLabel(event.currentTarget.value);
                setTypeError(null);
              }}
              onKeyDown={(event) => {
                if (event.key === "Enter") {
                  event.preventDefault();
                  void handleAddType();
                }
              }}
            />
          </label>

          <button
            type="button"
            class="action-button"
            disabled={isAddingType() || newTypeLabel().trim().length === 0}
            onClick={() => void handleAddType()}
          >
            {isAddingType() ? "Добавление..." : "Добавить тип"}
          </button>
        </div>

        <Show when={typeError()}>
          <p class="people-catalog-status is-error">{typeError()}</p>
        </Show>

        <Show when={typeList.loading}>
          <p class="people-catalog-status">Загрузка типов...</p>
        </Show>

        <Show when={typeList.error}>
          <p class="people-catalog-status is-error">
            Не удалось загрузить типы взаимоотношений.
          </p>
        </Show>

        <Show
          when={
            !typeList.loading && !typeList.error && filteredTypes().length === 0
          }
        >
          <p class="people-catalog-status">Нет типов по текущему поиску.</p>
        </Show>

        <Show
          when={
            !typeList.loading && !typeList.error && filteredTypes().length > 0
          }
        >
          <div class="people-catalog-list">
            <For each={filteredTypes()}>
              {(type) => (
                <div
                  class="people-catalog-row"
                  classList={{ "is-archived": type.isArchived }}
                >
                  <Show
                    when={editingTypeId() === type.typeId}
                    fallback={
                      <>
                        <div class="people-catalog-row-head">
                          <span class="people-catalog-title">{type.label}</span>
                          <Show when={type.isArchived}>
                            <span class="people-archived-badge">В архиве</span>
                          </Show>
                        </div>
                        <p class="people-catalog-meta">
                          {type.peopleCount} чел.
                        </p>
                        <div class="people-catalog-actions">
                          <button
                            type="button"
                            class="people-action-button"
                            onClick={() => startTypeEdit(type)}
                          >
                            Редактировать
                          </button>
                        </div>
                      </>
                    }
                  >
                    <div class="people-catalog-edit">
                      <label class="field">
                        <span>Название типа</span>
                        <input
                          class="input-field"
                          type="text"
                          value={editTypeLabel()}
                          onInput={(event) =>
                            setEditTypeLabel(event.currentTarget.value)}
                        />
                      </label>
                      <div class="people-catalog-actions">
                        <button
                          type="button"
                          class="action-button"
                          disabled={savingTypeId() === type.typeId}
                          onClick={() => void handleSaveTypeEdit(type)}
                        >
                          {savingTypeId() === type.typeId
                            ? "Сохранение..."
                            : "Сохранить"}
                        </button>
                        <button
                          type="button"
                          class="people-action-button"
                          onClick={cancelTypeEdit}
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
        </Show>
      </article>
    </section>
  );
}

export default PeopleCatalogWorkspace;
