import {
  For,
  Show,
  createEffect,
  createMemo,
  createSignal,
  onMount,
} from "solid-js";
import { save } from "@tauri-apps/plugin-dialog";
import "./categoryTreeEditor.css";
import {
  loadCategoryTreeEditorTree,
  type CategoryTreeChangeLogTimestamp,
  saveCategoryTreeEditorTree,
  type CategoryTreeEditorNode,
} from "./categoryTreeEditorApi";
import {
  createRuntimeBundleBackupAtPath,
  exportRuntimeExcelToPath,
} from "../../services/tauri/runtime";
import {
  MAX_CATEGORY_DEPTH,
  addChildCategory,
  addRootCategory,
  addSiblingCategory,
  canMoveCategory,
  cloneCategoryTree,
  deleteCategoryAtPath,
  flattenCategoryTree,
  getCategoryNodeAtPath,
  moveCategoryAtPath,
  updateCategoryNodeAtPath,
} from "./categoryTreeEditorTree";
import {
  canAddNestedCategory,
  hasArchivedCategoryAncestor,
  hasCollapsedAncestor,
  initiallyCollapsedHistoricalRoots,
  isCategoryVisibleInEditor,
  isDescendantPath,
} from "./categoryTreeEditorView";
import {
  collectLegacyRelationshipCategoryIds,
  isProtectedRelationshipCategory,
} from "../task-manager/relationshipCategoryRules";

type CategoryTreeEditorProps = {
  onOpenChangeLog: () => void;
  onOpenStorageView: () => void;
};

function CategoryTreeEditor(props: CategoryTreeEditorProps) {
  const [tree, setTree] = createSignal<CategoryTreeEditorNode[]>([]);
  const [baselineTree, setBaselineTree] = createSignal<
    CategoryTreeEditorNode[]
  >([]);
  const [collapsedIds, setCollapsedIds] = createSignal<Set<string>>(new Set());
  const [selectedPath, setSelectedPath] = createSignal<number[] | null>(null);
  const [statusMessage, setStatusMessage] = createSignal("Редактор категорий готов.");
  const [errorMessage, setErrorMessage] = createSignal<string | null>(null);
  const [isLoading, setIsLoading] = createSignal(true);
  const [isSaving, setIsSaving] = createSignal(false);
  const [isBackingUp, setIsBackingUp] = createSignal(false);
  const [isExportingExcel, setIsExportingExcel] = createSignal(false);
  const [pendingDeletePath, setPendingDeletePath] = createSignal<number[] | null>(null);
  const [isRenamingLabel, setIsRenamingLabel] = createSignal(false);
  const [labelDraft, setLabelDraft] = createSignal("");
  let labelInputRef: HTMLInputElement | undefined;

  const flatEntries = createMemo(() => flattenCategoryTree(tree()));
  const visibleEntries = createMemo(() =>
    flatEntries().filter((entry) =>
      isCategoryVisibleInEditor(tree(), entry.path) &&
      !collectLegacyRelationshipCategoryIds(tree()).has(entry.node.id) &&
      !hasCollapsedAncestor(tree(), entry.path, collapsedIds()),
    ),
  );
  const selectedEntry = createMemo(() =>
    flatEntries().find((entry) => pathsAreEqual(entry.path, selectedPath())),
  );
  const selectedNode = createMemo(() =>
    selectedPath() ? getCategoryNodeAtPath(tree(), selectedPath() ?? []) : null,
  );
  const hasUnsavedChanges = createMemo(
    () => JSON.stringify(tree()) !== JSON.stringify(baselineTree()),
  );
  const canAddChild = createMemo(
    () => canAddNestedCategory(tree(), selectedPath()) && (selectedPath()?.length ?? 0) < MAX_CATEGORY_DEPTH,
  );
  const canAddSibling = createMemo(() => {
    const path = selectedPath();
    return Boolean(path && (path.length === 1 || canAddNestedCategory(tree(), path)));
  });
  const isHistoricalSelection = createMemo(() =>
    (selectedPath()?.length ?? 0) > 1 && !canAddNestedCategory(tree(), selectedPath()),
  );
  const hasArchivedParent = createMemo(() => hasArchivedCategoryAncestor(tree(), selectedPath()));
  const isDeleteArmed = createMemo(() =>
    pathsAreEqual(selectedPath(), pendingDeletePath()),
  );
  const isMutationLocked = createMemo(
    () => isLoading() || isSaving() || isBackingUp() || isExportingExcel(),
  );
  const isProtectedSelection = createMemo(() =>
    isProtectedRelationshipCategory(
      selectedNode()?.id,
      collectLegacyRelationshipCategoryIds(tree()),
    ),
  );

  onMount(() => {
    void reloadTree();
  });

  createEffect(() => {
    const node = selectedNode();
    setPendingDeletePath(null);
    setIsRenamingLabel(false);
    setLabelDraft(node?.label ?? "");
  });

  createEffect(() => {
    if (isRenamingLabel()) {
      labelInputRef?.focus();
      labelInputRef?.select();
    }
  });

  async function reloadTree() {
    setIsLoading(true);
    setErrorMessage(null);

    try {
      const loadedTree = await loadCategoryTreeEditorTree();
      const nextTree = cloneCategoryTree(loadedTree);
      setTree(nextTree);
      setBaselineTree(cloneCategoryTree(loadedTree));
      setCollapsedIds(initiallyCollapsedHistoricalRoots(loadedTree));
      setSelectedPath(null);
      setPendingDeletePath(null);
      setStatusMessage("Категории загружены.");
    } catch (error) {
      setErrorMessage(getErrorMessage(error));
    } finally {
      setIsLoading(false);
    }
  }

  async function saveTree() {
    if (isRenamingLabel() && !commitLabelRename()) {
      return;
    }

    setIsSaving(true);
    setErrorMessage(null);

    try {
      const changedAt: CategoryTreeChangeLogTimestamp = new Date().toISOString();
      await saveCategoryTreeEditorTree(tree(), changedAt);
      await reloadTree();
      setStatusMessage("Категории сохранены.");
    } catch (error) {
      setErrorMessage(getErrorMessage(error));
    } finally {
      setIsSaving(false);
    }
  }

  async function handleCreateBackup() {
    if (isMutationLocked()) {
      return;
    }

    setIsBackingUp(true);
    setErrorMessage(null);
    setStatusMessage("Выберите, куда сохранить резервную копию…");

    try {
      const targetPath = await pickExportFilePath({
        defaultFileName: `System-I2-runtime-backup-${buildExportTimestamp()}.zip`,
        filterName: "Резервная копия",
        extension: "zip",
      });

      if (!targetPath) {
        setStatusMessage("Создание резервной копии отменено.");
        return;
      }

      setStatusMessage("Создаём резервную копию…");
      const result = await createRuntimeBundleBackupAtPath({ targetPath });
      setStatusMessage(`Резервная копия сохранена: ${result.backupPath}`);
    } catch (error) {
      setErrorMessage(getErrorMessage(error));
      setStatusMessage("Не удалось создать резервную копию.");
    } finally {
      setIsBackingUp(false);
    }
  }

  async function handleExportRuntimeExcel() {
    if (isMutationLocked()) {
      return;
    }

    setIsExportingExcel(true);
    setErrorMessage(null);
    setStatusMessage("Выберите, куда сохранить Excel…");

    try {
      const targetPath = await pickExportFilePath({
        defaultFileName: `System-I2-runtime-export-${buildExportTimestamp()}.xlsx`,
        filterName: "Книга Excel",
        extension: "xlsx",
      });

      if (!targetPath) {
        setStatusMessage("Экспорт отменён.");
        return;
      }

      setStatusMessage("Экспортируем записи в Excel…");
      const result = await exportRuntimeExcelToPath({ targetPath });
      setStatusMessage(`Excel сохранён: ${result.exportPath}`);
    } catch (error) {
      setErrorMessage(getErrorMessage(error));
      setStatusMessage("Не удалось экспортировать данные в Excel.");
    } finally {
      setIsExportingExcel(false);
    }
  }

  function handleAddRoot() {
    if (isMutationLocked()) {
      return;
    }

    const result = addRootCategory(tree());
    setTree(result.tree);
    setSelectedPath(result.selectedPath);
    setStatusMessage("Категория добавлена. Сохраните изменения.");
  }

  function handleAddChild() {
    const path = selectedPath();

    if (isMutationLocked() || isProtectedSelection() || !path || !canAddChild()) {
      return;
    }

    const result = addChildCategory(tree(), path);
    setTree(result.tree);
    setSelectedPath(result.selectedPath);
    setStatusMessage("Подкатегория добавлена. Сохраните изменения.");
  }

  function handleAddSibling() {
    const path = selectedPath();

    if (isMutationLocked() || isProtectedSelection() || !path || !canAddSibling()) {
      return;
    }

    const result = addSiblingCategory(tree(), path);
    setTree(result.tree);
    setSelectedPath(result.selectedPath);
    setStatusMessage("Категория добавлена. Сохраните изменения.");
  }

  function handleDelete() {
    const entry = selectedEntry();

    if (isMutationLocked() || isProtectedSelection() || !entry) {
      return;
    }

    if (!isDeleteArmed()) {
      setPendingDeletePath([...entry.path]);
      setStatusMessage(`Press Delete again to remove "${entry.node.label}" and its nested children.`);
      return;
    }

    const result = deleteCategoryAtPath(tree(), entry.path);
    setTree(result.tree);
    setSelectedPath(result.selectedPath);
    setPendingDeletePath(null);
    setStatusMessage("Категория удалена. Сохраните изменения.");
  }

  function handleMove(direction: "up" | "down") {
    const path = selectedPath();

    if (isMutationLocked() || isProtectedSelection() || !path) {
      return;
    }

    const result = moveCategoryAtPath(tree(), path, direction);
    setTree(result.tree);
    setSelectedPath(result.selectedPath);
    setStatusMessage(
      direction === "up"
        ? "Категория перемещена вверх. Сохраните изменения."
        : "Категория перемещена вниз. Сохраните изменения.",
    );
  }

  function toggleCollapsed(path: number[], categoryId: string) {
    setCollapsedIds((current) => {
      const next = new Set(current);
      const shouldCollapse = !next.has(categoryId);

      if (shouldCollapse) {
        next.add(categoryId);
      } else {
        next.delete(categoryId);
      }

      return next;
    });

    if (selectedPath() && isDescendantPath(selectedPath() ?? [], path)) {
      setSelectedPath(path);
    }
  }

  function startLabelRename() {
    if (isMutationLocked() || isProtectedSelection() || !selectedPath()) {
      return;
    }

    setLabelDraft(selectedNode()?.label ?? "");
    setIsRenamingLabel(true);
    setStatusMessage("Введите новое название категории.");
  }

  function cancelLabelRename() {
    setLabelDraft(selectedNode()?.label ?? "");
    setIsRenamingLabel(false);
  }

  function commitLabelRename() {
    const path = selectedPath();
    const nextLabel = labelDraft().trim();

    if (!path) {
      return false;
    }

    if (!nextLabel) {
      setStatusMessage("Название категории не может быть пустым.");
      return false;
    }

    setTree((currentTree) =>
      updateCategoryNodeAtPath(currentTree, path, (node) => ({
        ...node,
        label: nextLabel,
      })),
    );
    setLabelDraft(nextLabel);
    setIsRenamingLabel(false);
    setStatusMessage("Название изменено. Сохраните изменения.");

    return true;
  }

  function toggleArchivedForNewTasks() {
    const path = selectedPath();

    if (isMutationLocked() || isProtectedSelection() || !path) {
      return;
    }

    const nextArchivedState = !selectedNode()?.isArchivedForNewTasks;
    setTree((currentTree) =>
      updateCategoryNodeAtPath(currentTree, path, (node) => ({
        ...node,
        isArchivedForNewTasks: nextArchivedState,
      })),
    );
    setStatusMessage(
      nextArchivedState
        ? "Категория скрыта для новых записей. Сохраните изменения."
        : "Категория возвращена для новых записей. Сохраните изменения.",
    );
  }

  return (
    <div class="settings-category-editor">
      <section class="dashboard settings-category-editor-shell">
        <article class="panel settings-category-editor-panel">
          <div class="panel-copy">
            <div>
              <h2>Категории</h2>
            </div>
            <span class="stat-pill">
              {flatEntries().filter((entry) => isCategoryVisibleInEditor(tree(), entry.path)).length}
            </span>
          </div>

          <div class="settings-category-editor-toolbar">
            <button
              type="button"
              class="settings-category-editor-button"
              onClick={handleAddRoot}
              disabled={isMutationLocked()}
            >
              Добавить категорию
            </button>
            <button
              type="button"
              class="settings-category-editor-button is-primary"
              onClick={() => void saveTree()}
              disabled={isLoading() || isSaving() || !hasUnsavedChanges()}
            >
              {isSaving() ? "Сохранение…" : "Сохранить"}
            </button>
          </div>

          <Show when={errorMessage()}>
            <p class="settings-category-editor-status is-error">
              {errorMessage()}
            </p>
          </Show>

          <Show when={!errorMessage()}>
            <p class="settings-category-editor-status">{statusMessage()}</p>
          </Show>

          <Show when={isLoading()}>
            <p class="settings-category-editor-status">Загрузка категорий…</p>
          </Show>

          <Show when={!isLoading() && flatEntries().length === 0}>
            <p class="settings-category-editor-empty">
              Категорий пока нет. Добавьте первую категорию.
            </p>
          </Show>

          <Show when={!isLoading() && flatEntries().length > 0}>
            <div class="settings-category-editor-tree">
              <For each={visibleEntries()}>
                {(entry) => (
                  <div
                    class="settings-category-editor-row"
                    classList={{
                      "is-root": entry.depth === 1,
                      "is-nested": entry.depth > 1,
                      "is-selected": pathsAreEqual(entry.path, selectedPath()),
                    }}
                    style={{
                      "--row-offset": `${(entry.depth - 1) * 15}px`,
                    }}
                  >
                    <Show when={canAddNestedCategory(tree(), entry.path) && (entry.node.children?.length ?? 0) > 0}>
                      <button
                        type="button"
                        class="settings-category-editor-row-toggle"
                        classList={{
                          "is-collapsed": collapsedIds().has(entry.node.id),
                        }}
                        aria-label={
                          collapsedIds().has(entry.node.id)
                            ? `Развернуть ${entry.node.label}`
                            : `Свернуть ${entry.node.label}`
                        }
                        aria-expanded={!collapsedIds().has(entry.node.id)}
                        onClick={() => toggleCollapsed(entry.path, entry.node.id)}
                      >
                        {collapsedIds().has(entry.node.id) ? "▸" : "▾"}
                      </button>
                    </Show>

                    <button
                      type="button"
                      class="settings-category-editor-row-select"
                      onClick={() => setSelectedPath(entry.path)}
                    >
                      <span class="settings-category-editor-row-title">
                        {entry.node.label}
                      </span>
                      <span class="settings-category-editor-row-meta">
                        <span>ID: {entry.node.id}</span>
                        <span>Уровень: {entry.depth}</span>
                        <Show when={entry.node.isArchivedForNewTasks}>
                          <span>Скрыта для новых записей</span>
                        </Show>
                        <Show when={entry.depth > 1 && !canAddNestedCategory(tree(), entry.path) && !entry.node.isArchivedForNewTasks}>
                          <span>Историческая категория</span>
                        </Show>
                      </span>
                    </button>
                  </div>
                )}
              </For>
            </div>
          </Show>
        </article>

        <div class="settings-category-editor-inspector-rail">
          <article class="panel settings-category-editor-panel is-inspector">
            <div class="panel-copy">
              <div>
                <p class="section-label">Категория</p>
                <h2>Выбранная категория</h2>
              </div>
              <span class="stat-pill">
                {hasUnsavedChanges() ? "Не сохранено" : "Сохранено"}
              </span>
            </div>

            <Show
              when={selectedEntry()}
              fallback={
                <p class="settings-category-editor-empty">
                  Выберите категорию в списке слева.
                </p>
              }
            >
              <div class="settings-category-editor-inspector">
                <label class="settings-category-editor-field">
                  <span>Название</span>
                  <Show
                    when={isRenamingLabel()}
                    fallback={
                      <div class="settings-category-editor-inline-field">
                        <div class="settings-category-editor-readonly">
                          {selectedNode()?.label ?? ""}
                        </div>
                        <button
                          type="button"
                          class="settings-category-editor-button"
                          onClick={startLabelRename}
                          disabled={isProtectedSelection()}
                        >
                          Переименовать
                        </button>
                      </div>
                    }
                  >
                    <div class="settings-category-editor-inline-field">
                      <input
                        ref={labelInputRef}
                        class="settings-category-editor-input"
                        type="text"
                        value={labelDraft()}
                        onInput={(event) => setLabelDraft(event.currentTarget.value)}
                        onKeyDown={(event) => {
                          if (event.key === "Enter") {
                            event.preventDefault();
                            commitLabelRename();
                          }

                          if (event.key === "Escape") {
                            event.preventDefault();
                            cancelLabelRename();
                          }
                        }}
                      />
                      <button
                        type="button"
                        class="settings-category-editor-button is-primary"
                        onClick={commitLabelRename}
                        disabled={isMutationLocked()}
                      >
                        Готово
                      </button>
                    </div>
                  </Show>
                </label>

                <label class="settings-category-editor-field">
                  <span>ID</span>
                  <div class="settings-category-editor-readonly">
                    {selectedNode()?.id ?? ""}
                  </div>
                </label>

                <div class="settings-category-editor-field">
                  <span>Путь</span>
                  <div class="settings-category-editor-readonly">
                    {selectedEntry()?.displayPath}
                  </div>
                </div>

                <div class="settings-category-editor-field">
                  <span>Уровень</span>
                  <div class="settings-category-editor-readonly">
                    {selectedEntry()?.depth} / {MAX_CATEGORY_DEPTH}
                  </div>
                </div>

                <div class="settings-category-editor-field">
                  <span>Доступность для новых записей</span>
                  <div class="settings-category-editor-inline-field">
                    <div class="settings-category-editor-readonly">
                      {isHistoricalSelection()
                        ? "Историческая категория, недоступна для новых записей"
                        : selectedNode()?.isArchivedForNewTasks || hasArchivedParent()
                        ? "Скрыта для новых записей"
                        : "Доступна для новых записей"}
                    </div>
                    <button
                      type="button"
                      class="settings-category-editor-button"
                      onClick={toggleArchivedForNewTasks}
                      disabled={isMutationLocked() || isProtectedSelection() || isHistoricalSelection() || hasArchivedParent()}
                    >
                      {hasArchivedParent()
                        ? "Родительская категория скрыта"
                        : selectedNode()?.isArchivedForNewTasks
                        ? "Вернуть"
                        : "Скрыть"}
                    </button>
                  </div>
                  <Show when={selectedNode()?.isArchivedForNewTasks || hasArchivedParent()}>
                    <p class="settings-category-editor-note">
                      Категория и её подкатегории недоступны для новых записей. Старые записи можно редактировать.
                    </p>
                  </Show>
                </div>

                <div class="settings-category-editor-actions">
                  <Show when={!canAddNestedCategory(tree(), selectedPath())}>
                    <p class="settings-category-editor-note">Новые подкатегории доступны в «Рутине». Старые категории сохранены для истории.</p>
                  </Show>
                  <Show when={canAddNestedCategory(tree(), selectedPath())}>
                    <button
                      type="button"
                      class="settings-category-editor-button"
                      onClick={handleAddChild}
                      disabled={isMutationLocked() || isProtectedSelection() || !canAddChild()}
                    >
                      Добавить подкатегорию
                    </button>
                  </Show>
                  <button
                    type="button"
                    class="settings-category-editor-button"
                    onClick={handleAddSibling}
                    disabled={isMutationLocked() || isProtectedSelection() || !canAddSibling()}
                  >
                    Добавить категорию на том же уровне
                  </button>
                  <button
                    type="button"
                    class="settings-category-editor-button"
                    onClick={() => handleMove("up")}
                    disabled={
                      isMutationLocked() ||
                      isProtectedSelection() ||
                      !selectedPath() ||
                      !canMoveCategory(tree(), selectedPath() ?? [], "up")
                    }
                  >
                    Вверх
                  </button>
                  <button
                    type="button"
                    class="settings-category-editor-button"
                    onClick={() => handleMove("down")}
                    disabled={
                      isMutationLocked() ||
                      isProtectedSelection() ||
                      !selectedPath() ||
                      !canMoveCategory(tree(), selectedPath() ?? [], "down")
                    }
                  >
                    Вниз
                  </button>
                  <button
                    type="button"
                    class="settings-category-editor-button"
                    classList={{ "is-danger": isDeleteArmed() }}
                    onClick={handleDelete}
                    disabled={isMutationLocked() || isProtectedSelection() || !selectedEntry()}
                  >
                    {isDeleteArmed() ? "Подтвердить удаление" : "Удалить"}
                  </button>
                </div>
              </div>
            </Show>

            <button
              type="button"
              class="settings-category-editor-button settings-category-editor-log-button"
              onClick={props.onOpenChangeLog}
            >
              История изменений
            </button>
            <button
              type="button"
              class="settings-category-editor-button settings-category-editor-log-button"
              onClick={props.onOpenStorageView}
            >
              Открыть хранилище
            </button>
            <button
              type="button"
              class="settings-category-editor-button settings-category-editor-log-button"
              onClick={() => void handleCreateBackup()}
              disabled={isMutationLocked()}
            >
              {isBackingUp() ? "Создаём копию…" : "Создать резервную копию"}
            </button>
            <button
              type="button"
              class="settings-category-editor-button settings-category-editor-log-button"
              onClick={() => void handleExportRuntimeExcel()}
              disabled={isMutationLocked()}
            >
              {isExportingExcel() ? "Экспортируем…" : "Выгрузить в Excel"}
            </button>
          </article>
        </div>
      </section>
    </div>
  );
}

function pathsAreEqual(firstPath: number[] | null, secondPath: number[] | null) {
  if (!firstPath || !secondPath) {
    return false;
  }

  if (firstPath.length !== secondPath.length) {
    return false;
  }

  return firstPath.every((segment, index) => segment === secondPath[index]);
}

function getErrorMessage(error: unknown) {
  if (error instanceof Error && error.message) {
    return error.message;
  }

  if (typeof error === "string" && error.trim()) {
    return error;
  }

  return "Не удалось открыть редактор категорий.";
}

type ExportFileDialogOptions = {
  defaultFileName: string;
  filterName: string;
  extension: string;
};

async function pickExportFilePath(options: ExportFileDialogOptions) {
  const selectedPath = await save({
    defaultPath: options.defaultFileName,
    filters: [
      {
        name: options.filterName,
        extensions: [options.extension],
      },
    ],
  });

  if (!selectedPath?.trim()) {
    return null;
  }

  return ensureFileExtension(selectedPath, options.extension);
}

function ensureFileExtension(path: string, extension: string) {
  const normalizedExtension = extension.startsWith(".")
    ? extension.toLowerCase()
    : `.${extension.toLowerCase()}`;

  if (path.toLowerCase().endsWith(normalizedExtension)) {
    return path;
  }

  return `${path}${normalizedExtension}`;
}

function buildExportTimestamp() {
  return Math.floor(Date.now() / 1000);
}

export default CategoryTreeEditor;
