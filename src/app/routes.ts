export type AppPage = "task-manager" | "planning" | "projects" | "analytics" | "settings";

export const APP_NAV_ITEMS: ReadonlyArray<{ id: AppPage; label: string }> = [
  { id: "task-manager", label: "Журнал" },
  { id: "planning", label: "Планирование" },
  { id: "projects", label: "Проекты" },
  { id: "analytics", label: "Аналитика" },
  { id: "settings", label: "Настройки" },
];
