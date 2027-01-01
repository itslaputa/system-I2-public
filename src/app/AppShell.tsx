import { Match, Switch, createSignal } from "solid-js";
import MainLayout from "../layout/MainLayout";
import AnalyticsPage from "../pages/AnalyticsPage";
import SettingsPage from "../pages/SettingsPage";
import PlanningPage from "../pages/PlanningPage";
import TaskManagerPage from "../pages/TaskManagerPage";
import type { AppPage } from "./routes";

function AppShell() {
  const [currentPage, setCurrentPage] = createSignal<AppPage>("task-manager");

  return (
    <MainLayout activePage={currentPage()} onNavigate={setCurrentPage}>
      <Switch>
        <Match when={currentPage() === "planning"}>
          <PlanningPage />
        </Match>
        <Match when={currentPage() === "analytics"}>
          <AnalyticsPage />
        </Match>
        <Match when={currentPage() === "settings"}>
          <SettingsPage />
        </Match>
      </Switch>
      <div class="task-workspace" hidden={currentPage() !== "task-manager" && currentPage() !== "projects"}>
        <TaskManagerPage
          projects={currentPage() === "projects"}
          visible={currentPage() === "task-manager" || currentPage() === "projects"}
          onNavigate={setCurrentPage}
        />
      </div>
    </MainLayout>
  );
}

export default AppShell;
