import {
  For,
  Index,
  Show,
  createEffect,
  createMemo,
  createSignal,
  onMount,
} from "solid-js";
import {
  loadProjectCategoryList,
  saveProjectCategoryList,
  type ProjectCategoryNode,
  type ProjectTypeAction,
} from "../../services/tauri/projectCategories";
import {
  NO_PROJECT_CATEGORY_LABEL,
  getProjectCategoryLabel,
} from "../task-manager/projectCatalogUi";
import "../task-manager/projectCatalogWorkspace.css";
import "./projectCategoryEditor.css";

function createCatalogId(prefix: "project-category" | "action") {
  return `${prefix}-${Date.now().toString(36)}-${Math.random()
    .toString(36)
    .slice(2, 8)}`;
}

export function normalizeProjectCategoryEditorOrder(
  categories: ProjectCategoryNode[],
) {
  return categories.map((category, index) => ({
    ...category,
    order: index,
  }));
}

export function reorderProjectCategoryEditorCategory(
  categories: ProjectCategoryNode[],
  categoryId: string,
  direction: "up" | "down",
) {
  const currentIndex = categories.findIndex((category) => category.id === categoryId);

  if (currentIndex < 0) {
    return categories;
  }

  const targetIndex =
    direction === "up" ? currentIndex - 1 : currentIndex + 1;

  if (targetIndex < 0 || targetIndex >= categories.length) {
    return categories;
  }

  const nextCategories = categories.slice();
  const [movedCategory] = nextCategories.splice(currentIndex, 1);
  nextCategories.splice(targetIndex, 0, movedCategory);

  return normalizeProjectCategoryEditorOrder(nextCategories);
}

export function toggleProjectCategoryArchive(
  categories: ProjectCategoryNode[],
  categoryId: string,
) {
  return categories.map((category) => category.id === categoryId
    ? { ...category, isArchived: !category.isArchived }
    : category);
}

function ProjectCategoryEditor() {
  const [categories, setCategories] = createSignal<ProjectCategoryNode[]>([]);
  const [baselineCategories, setBaselineCategories] = createSignal<
    ProjectCategoryNode[]
  >([]);
  const [selectedCategoryId, setSelectedCategoryId] = createSignal<string | null>(
    null,
  );
  const [newCategoryLabel, setNewCategoryLabel] = createSignal("");
  const [newActionLabel, setNewActionLabel] = createSignal("");
  const [statusMessage, setStatusMessage] = createSignal(
    "Редактор типов проектов готов.",
  );
  const [errorMessage, setErrorMessage] = createSignal<string | null>(null);
  const [isLoading, setIsLoading] = createSignal(true);
  const [isSaving, setIsSaving] = createSignal(false);

  const orderedCategories = createMemo(() =>
    categories()
      .slice()
      .sort((left, right) => left.order - right.order),
  );
  const selectedCategory = createMemo(
    () =>
      orderedCategories().find(
        (category) => category.id === selectedCategoryId(),
      ) ?? null,
  );
  const selectedCategoryIndex = createMemo(() =>
    orderedCategories().findIndex((category) => category.id === selectedCategoryId()),
  );
  const hasUnsavedChanges = createMemo(
    () =>
      JSON.stringify(orderedCategories()) !== JSON.stringify(baselineCategories()),
  );

  onMount(() => {
    void reloadCategories();
  });

  createEffect(() => {
    const currentSelectedCategoryId = selectedCategoryId();
    const currentCategories = orderedCategories();

    if (
      currentSelectedCategoryId &&
      currentCategories.some((category) => category.id === currentSelectedCategoryId)
    ) {
      return;
    }

    setSelectedCategoryId(currentCategories[0]?.id ?? null);
  });

  createEffect(() => {
    selectedCategoryId();
    setNewActionLabel("");
  });

  async function reloadCategories() {
    const previousId = selectedCategoryId();
    setIsLoading(true);
    setErrorMessage(null);

    try {
      const loadedCategories = await loadProjectCategoryList();
      const nextCategories = normalizeProjectCategoryEditorOrder(loadedCategories);
      setCategories(nextCategories);
      setBaselineCategories(nextCategories);
      setSelectedCategoryId(nextCategories.some((item) => item.id === previousId)
        ? previousId
        : nextCategories[0]?.id ?? null);
      setNewCategoryLabel("");
      setStatusMessage("Типы проектов загружены.");
    } catch (error) {
      setErrorMessage(getErrorMessage(error, "Не удалось загрузить типы проектов."));
    } finally {
      setIsLoading(false);
    }
  }

  async function handleSave() {
    setIsSaving(true);
    setErrorMessage(null);

    try {
      await saveProjectCategoryList(orderedCategories());
      await reloadCategories();
      setStatusMessage("Типы проектов сохранены.");
    } catch (error) {
      setErrorMessage(getErrorMessage(error, "Не удалось сохранить типы проектов."));
    } finally {
      setIsSaving(false);
    }
  }

  function handleAddCategory() {
    const normalizedLabel = newCategoryLabel().trim();

    if (!normalizedLabel) {
      setErrorMessage("Введите название типа.");
      return;
    }

    const createdCategory: ProjectCategoryNode = {
      id: createCatalogId("project-category"),
      label: normalizedLabel,
      order: orderedCategories().length,
    };
    const nextCategories = normalizeProjectCategoryEditorOrder([
      ...orderedCategories(),
      createdCategory,
    ]);

    setCategories(nextCategories);
    setSelectedCategoryId(createdCategory.id);
    setNewCategoryLabel("");
    setErrorMessage(null);
    setStatusMessage("Тип добавлен. Не забудьте сохранить изменения.");
  }

  function handleSelectedCategoryLabelChange(nextLabel: string) {
    const categoryId = selectedCategoryId();

    if (!categoryId) {
      return;
    }

    setCategories((currentCategories) =>
      currentCategories.map((category) =>
        category.id === categoryId
          ? { ...category, label: nextLabel }
          : category,
      ),
    );
    setErrorMessage(null);
  }

  function handleMove(direction: "up" | "down") {
    const categoryId = selectedCategoryId();

    if (!categoryId) {
      return;
    }

    setCategories((currentCategories) =>
      reorderProjectCategoryEditorCategory(currentCategories, categoryId, direction),
    );
    setStatusMessage(
      direction === "up"
        ? "Тип перемещён вверх. Сохраните изменения."
        : "Тип перемещён вниз. Сохраните изменения.",
    );
  }

  function editActions(update: (actions: ProjectTypeAction[]) => ProjectTypeAction[]) {
    const id = selectedCategoryId();
    setCategories((items) => items.map((category) => category.id === id
      ? { ...category, actions: update(category.actions ?? []) }
      : category));
    setErrorMessage(null);
  }

  function addAction() {
    const label = newActionLabel().trim();
    if (!label) return;
    editActions((current) => [...current, { id: createCatalogId("action"), label }]);
    setNewActionLabel("");
  }

  function toggleArchive() {
    const id = selectedCategoryId();
    if (id) setCategories((items) => toggleProjectCategoryArchive(items, id));
  }

  return (
    <section class="dashboard task-project-catalog-layout">
      <article class="panel task-project-catalog-panel">
        <div class="panel-copy">
          <div>
            <p class="section-label">Типы проектов</p>
            <h2>Список типов проектов</h2>
          </div>
          <span class="stat-pill">Типов: {orderedCategories().length}</span>
        </div>

        <div class="task-project-composer">
          <label class="field">
            <span>Новый тип</span>
            <input
              class="input-field"
              type="text"
              value={newCategoryLabel()}
              placeholder="Название типа проекта"
              onInput={(event) => {
                setNewCategoryLabel(event.currentTarget.value);
                setErrorMessage(null);
              }}
              onKeyDown={(event) => {
                if (event.key === "Enter") {
                  event.preventDefault();
                  handleAddCategory();
                }
              }}
            />
          </label>

          <button
            type="button"
            class="action-button"
            disabled={isLoading() || isSaving()}
            onClick={handleAddCategory}
          >
            Добавить тип
          </button>
        </div>

        <Show when={errorMessage()}>
          <p class="task-project-catalog-status is-error">{errorMessage()}</p>
        </Show>

        <Show when={!errorMessage()}>
          <p class="task-project-catalog-status">{statusMessage()}</p>
        </Show>

        <Show when={isLoading()}>
          <p class="task-project-catalog-status">Загрузка типов проектов…</p>
        </Show>

        <Show when={!isLoading() && orderedCategories().length === 0}>
          <p class="task-project-catalog-status">
            Типов проектов пока нет.
          </p>
        </Show>

        <Show when={!isLoading() && orderedCategories().length > 0}>
          <div class="task-project-catalog-list">
            <For each={orderedCategories()}>
              {(category) => (
                <button
                  type="button"
                  class="task-project-catalog-card"
                  classList={{
                    "is-selected": selectedCategoryId() === category.id,
                  }}
                  onClick={() => setSelectedCategoryId(category.id)}
                >
                  <div class="task-project-catalog-card-head">
                    <span class="task-project-catalog-title">{category.label}</span>
                    <Show when={category.isArchived}>
                      <span class="task-project-kind-badge">Архив</span>
                    </Show>
                  </div>
                  <p class="task-project-catalog-meta">
                    id: {category.id}
                  </p>
                </button>
              )}
            </For>
          </div>
        </Show>
      </article>

      <article class="panel task-project-detail-panel">
        <div class="task-project-detail-stack">
          <div class="project-category-system-card">
            <div class="panel-copy">
              <div>
                <p class="section-label">Проект без типа</p>
                <h2>{NO_PROJECT_CATEGORY_LABEL}</h2>
              </div>
              <span class="task-project-kind-badge">
                {getProjectCategoryLabel(null, orderedCategories())}
              </span>
            </div>
            <p class="panel-text">
              Проект может существовать без типа. Этот вариант встроен в систему
              и не редактируется.
            </p>
          </div>

          <Show
            when={selectedCategory()}
            fallback={
              <div class="task-project-detail-empty">
                <p class="section-label">Редактор типа</p>
                <h2>Выберите тип</h2>
                <p class="panel-text">
                  Выберите тип, чтобы переименовать, архивировать или изменить его действия.
                </p>
              </div>
            }
          >
            {(category) => (
              <div class="task-project-detail-stack">
                <div class="panel-copy">
                  <div>
                    <p class="section-label">Редактор типа</p>
                    <h2>{category().label}</h2>
                  </div>
                  <span class="task-project-kind-badge">#{category().order + 1}</span>
                </div>

                <label class="field">
                  <span>Название</span>
                  <input
                    class="input-field"
                    type="text"
                    value={category().label}
                    onInput={(event) =>
                      handleSelectedCategoryLabelChange(event.currentTarget.value)}
                  />
                </label>

                <fieldset class="field">
                  <legend>Действия типа проекта</legend>
                  <Index each={category().actions ?? []}>
                    {(action) => (
                      <div class="task-project-detail-actions">
                        <input
                          class="input-field"
                          aria-label="Название действия"
                          value={action().label}
                          onInput={(event) => {
                            const label = event.currentTarget.value;
                            editActions((items) => items.map((item) => item.id === action().id
                              ? { ...item, label }
                              : item));
                          }}
                        />
                        <button
                          type="button"
                          class="analytics-refresh-button"
                          onClick={() => editActions((items) => items.map((item) => item.id === action().id
                            ? { ...item, isArchived: !item.isArchived }
                            : item))}
                        >
                          {action().isArchived ? "Вернуть" : "Скрыть"}
                        </button>
                      </div>
                    )}
                  </Index>
                  <div class="task-project-detail-actions">
                    <input
                      class="input-field"
                      aria-label="Новое действие"
                      placeholder="Например, озвучка"
                      value={newActionLabel()}
                      onInput={(event) => setNewActionLabel(event.currentTarget.value)}
                    />
                    <button type="button" class="analytics-refresh-button" disabled={!newActionLabel().trim()} onClick={addAction}>
                      Добавить действие
                    </button>
                  </div>
                </fieldset>

                <div class="task-project-detail-grid">
                  <div class="task-project-detail-card">
                    <span>ID типа</span>
                    <strong>{category().id}</strong>
                  </div>
                  <div class="task-project-detail-card">
                    <span>Порядок</span>
                    <strong>{category().order + 1}</strong>
                  </div>
                </div>

                <div class="task-project-detail-actions">
                  <button
                    type="button"
                    class="analytics-refresh-button"
                    disabled={selectedCategoryIndex() <= 0}
                    onClick={() => handleMove("up")}
                  >
                    Вверх
                  </button>
                  <button
                    type="button"
                    class="analytics-refresh-button"
                    disabled={
                      selectedCategoryIndex() < 0 ||
                      selectedCategoryIndex() >= orderedCategories().length - 1
                    }
                    onClick={() => handleMove("down")}
                  >
                    Вниз
                  </button>
                </div>

                <div class="task-project-detail-actions">
                  <button
                    type="button"
                    class="analytics-refresh-button"
                    disabled={isLoading() || isSaving()}
                    onClick={() => void reloadCategories()}
                  >
                    Обновить
                  </button>
                  <button
                    type="button"
                    class="action-button"
                    disabled={isLoading() || isSaving() || !hasUnsavedChanges()}
                    onClick={() => void handleSave()}
                  >
                    {isSaving() ? "Сохраняем…" : "Сохранить"}
                  </button>
                </div>

                <div class="task-project-detail-actions">
                  <button
                    type="button"
                    class="analytics-refresh-button"
                    disabled={isLoading() || isSaving()}
                    onClick={toggleArchive}
                  >
                    {category().isArchived ? "Вернуть тип" : "Архивировать тип"}
                  </button>
                </div>
              </div>
            )}
          </Show>
        </div>
      </article>
    </section>
  );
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

export default ProjectCategoryEditor;
