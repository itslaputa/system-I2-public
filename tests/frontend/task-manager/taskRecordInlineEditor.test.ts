import { describe, expect, it } from "vitest";
import { buildTaskCategoryOptions } from "../../../src/features/task-manager/TaskRecordInlineEditor";

describe("historical task category editor options", () => {
  it("keeps archived category paths available for editing historical records", () => {
    expect(buildTaskCategoryOptions([
      {
        id: "10000",
        label: "Деньги",
        children: [{
          id: "demo-order",
          label: "Демо-заказ",
          isArchivedForNewTasks: true,
          children: [{ id: "demo-phase", label: "Старый этап" }],
        }],
      },
    ])).toContainEqual({
      id: "demo-phase",
      label: "Деньги / Демо-заказ / Старый этап",
    });
  });
});
