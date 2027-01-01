import {
  For,
  Show,
  createMemo,
  type Resource,
  createSignal,
} from "solid-js";
import "./taskCategoryField.css";
import {
  type TaskCategoryNode,
} from "../../services/tauri/taskCategories";
import { isRelationshipRootCategory } from "./relationshipCategoryRules";
import {
  createSelection,
  getNewTaskCategoryTree,
  isNodeOnSelectedPath,
  resolveNodesByPath,
} from "./taskCategorySelection";

export type TaskCategorySelection = {
  id: string;
  pathIds: string[];
  pathLabels: string[];
  displayPath: string;
};

type TaskCategoryFieldProps = {
  tree: Resource<TaskCategoryNode[]>;
  value: TaskCategorySelection | null;
  onChange: (selection: TaskCategorySelection) => void;
  placeholder?: string;
};

function TaskCategoryField(props: TaskCategoryFieldProps) {
  const [isOpen, setIsOpen] = createSignal(false);
  const categoryTree = props.tree;
  const [activePath, setActivePath] = createSignal<TaskCategoryNode[]>([]);
  let trigger: HTMLButtonElement | undefined;
  const captureTree = createMemo(() => getNewTaskCategoryTree(categoryTree.error ? [] : categoryTree() ?? []));

  const currentBranchBasePath = createMemo(() => {
    const path = activePath();

    if (!path.length) {
      return [] as TaskCategoryNode[];
    }

    const selectedNode = path[path.length - 1];
    return !isRelationshipRootCategory(selectedNode.id) && selectedNode.children?.length
      ? path
      : path.slice(0, -1);
  });

  const currentOptions = createMemo(() => {
    const path = currentBranchBasePath();
    return !path.length ? captureTree() : path[path.length - 1]?.children ?? [];
  });

  function openSelector() {
    setActivePath(resolveNodesByPath(props.value?.pathIds ?? [], captureTree()));
    setIsOpen(true);
    trigger?.focus();
  }

  function closeSelector() {
    setIsOpen(false);
  }

  function handleNodeClick(node: TaskCategoryNode) {
    const nextPath = [...currentBranchBasePath(), node];
    setActivePath(nextPath);
    props.onChange(createSelection(nextPath));

    if (isRelationshipRootCategory(node.id) || !node.children?.length) {
      closeSelector();
    }
    trigger?.focus();
  }

  function jumpToPath(index: number) {
    if (index < 0) {
      setActivePath([]);
      return;
    }

    setActivePath(activePath().slice(0, index + 1));
  }

  return (
    <div class="task-category-field" onKeyDown={(event) => {
      if (event.key === "Escape" && isOpen()) {
        event.preventDefault();
        closeSelector();
        trigger?.focus();
      }
    }}>
      <button
        type="button"
        ref={trigger}
        class="task-category-trigger"
        aria-expanded={isOpen()}
        aria-haspopup="dialog"
        onClick={() => (isOpen() ? closeSelector() : openSelector())}
      >
        <span
          class="task-category-trigger-label"
          classList={{ "is-placeholder": !props.value }}
        >
          {props.value?.displayPath ?? props.placeholder ?? "Выбрать категорию"}
        </span>
        <span class="task-category-trigger-meta" aria-hidden="true">
          {isOpen() ? "▴" : "▾"}
        </span>
      </button>

      <Show when={isOpen()}>
        <div class="task-category-panel" role="dialog" aria-label="Выбор категории">
          <Show when={categoryTree.loading}>
            <p class="task-category-status">Загрузка категорий…</p>
          </Show>

          <Show when={categoryTree.error}>
            <p class="task-category-status is-error">
              Не удалось загрузить категории.
            </p>
          </Show>

          <Show when={activePath().length > 0}>
            <div class="task-category-breadcrumbs">
              <button
                type="button"
                class="task-category-crumb"
                onClick={() => jumpToPath(-1)}
              >
                Все категории
              </button>
            </div>
          </Show>

          <Show when={!categoryTree.loading && !categoryTree.error}>
            <div class="task-category-options">
              <For each={currentOptions()}>
                {(node) => (
                  <button
                    type="button"
                    class="task-category-option"
                    classList={{
                      "is-selected": isNodeOnSelectedPath(
                        node,
                        props.value?.pathIds,
                      ),
                    }}
                    aria-pressed={isNodeOnSelectedPath(
                      node,
                      props.value?.pathIds,
                    )}
                    onClick={() => handleNodeClick(node)}
                  >
                    <span class="task-category-option-title">{node.label}</span>
                    <span class="task-category-option-meta">
                      {isRelationshipRootCategory(node.id)
                        ? "Люди и взаимодействие"
                        : node.children?.length
                          ? "Подкатегории ▸"
                          : ""}
                    </span>
                  </button>
                )}
              </For>
            </div>
          </Show>
        </div>
      </Show>
    </div>
  );
}

export default TaskCategoryField;
