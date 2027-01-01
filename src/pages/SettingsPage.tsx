import BackupSettings from "../features/settings/BackupSettings";
import { Match, Switch, createSignal } from "solid-js";
import CategoryChangeLogView from "../features/settings/CategoryChangeLogView";
import CategoryTreeEditor from "../features/settings/CategoryTreeEditor";
import PeopleCatalogWorkspace from "../features/people/PeopleCatalogWorkspace";
import McpSettings from "../features/settings/McpSettings";
import StorageInspectorView from "../features/settings/StorageInspectorView";

type SettingsView =
  | "task-categories"
  | "people"
  | "change-log"
  | "storage"
  | "backups"
  | "mcp";

function SettingsPage() {
  const [settingsView, setSettingsView] =
    createSignal<SettingsView>("task-categories");

  return (
    <section class="content-page task-page settings-page" aria-label="Настройки">
      <h1>Настройки</h1>
      <div
        class="task-manager-mode-strip settings-mode-strip"
        aria-label="Settings view switch"
      >
        <button
          type="button"
          class="task-manager-mode-button"
          classList={{ "is-active": settingsView() === "task-categories" }}
          onClick={() => setSettingsView("task-categories")}
        >
          Категории
        </button>
        <button
          type="button"
          class="task-manager-mode-button"
          classList={{ "is-active": settingsView() === "people" }}
          onClick={() => setSettingsView("people")}
        >
          Люди
        </button>
        <button
          type="button"
          class="task-manager-mode-button"
          classList={{ "is-active": settingsView() === "change-log" }}
          onClick={() => setSettingsView("change-log")}
        >
          История изменений
        </button>
        <button
          type="button"
          class="task-manager-mode-button"
          classList={{ "is-active": settingsView() === "storage" }}
          onClick={() => setSettingsView("storage")}
        >
          Хранилище
        </button>
        <button
          type="button"
          class="task-manager-mode-button"
          classList={{ "is-active": settingsView() === "mcp" }}
          onClick={() => setSettingsView("mcp")}
        >
          MCP
        </button>
        <button type="button" class="task-manager-mode-button"
          classList={{ "is-active": settingsView() === "backups" }}
          onClick={() => setSettingsView("backups")}>Копии</button>
      </div>

      <Switch>
        <Match when={settingsView() === "task-categories"}>
          <CategoryTreeEditor
            onOpenChangeLog={() => setSettingsView("change-log")}
            onOpenStorageView={() => setSettingsView("storage")}
          />
        </Match>
        <Match when={settingsView() === "people"}>
          <PeopleCatalogWorkspace />
        </Match>
        <Match when={settingsView() === "change-log"}>
          <CategoryChangeLogView
            onBack={() => setSettingsView("task-categories")}
          />
        </Match>
        <Match when={settingsView() === "storage"}>
          <StorageInspectorView onBack={() => setSettingsView("task-categories")} />
        </Match>
        <Match when={settingsView() === "mcp"}>
          <McpSettings />
        </Match>
        <Match when={settingsView() === "backups"}><BackupSettings /></Match>
      </Switch>
    </section>
  );
}

export default SettingsPage;
