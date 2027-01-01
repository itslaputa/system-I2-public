import TaskManagerForm from "../features/task-manager/TaskManagerForm";
import type { AppPage } from "../app/routes";

function TaskManagerPage(props: { projects: boolean; visible: boolean; onNavigate: (page: AppPage) => void }) {
  return (
    <section class="content-page task-page" aria-label={props.projects ? "Проекты" : "Журнал"}>
      <TaskManagerForm projects={props.projects} visible={props.visible} onNavigate={props.onNavigate} />
    </section>
  );
}

export default TaskManagerPage;
