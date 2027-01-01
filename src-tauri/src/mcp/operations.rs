// Keep the published operation names, argument hints and read-only allowlist together.
use serde_json::{json, Value};

type Operation = (&'static str, &'static str);

pub const READ: &[Operation] = &[
    ("categories_read", "{}"),
    ("project_types_read", "{}"),
    ("category_log", "limit? (1–200)"),
    (
        "dashboard",
        "fromDate, toDate — аналитика, динамика, проекты, люди",
    ),
    ("people_analytics", "fromDate, toDate"),
];

const WRITE: &[Operation] = &[
    ("project_create", "requestId, label, allowedCategoryIds[], projectCategoryId?, goalIds?"),
    ("project_rename", "projectId, label"),
    ("project_categories", "projectId, categoryIds[]"),
    ("project_type", "projectId, projectTypeId (или null)"),
    ("project_note", "projectId, note (или null)"),
    ("project_close", "projectId"),
    ("project_reopen", "projectId"),
    ("project_delete", "projectId"),
    ("record_update", "taskId, categoryId, projectId, taskDate, durationMinutes, isProjectClosingTask, note, goalIds?, relationship? {action: keep|clear|set, interactionTypeId?, personIds?}"),
    ("record_delete", "taskId"),
    ("record_set_created_at", "taskId, createdAt (RFC3339 или null)"),
    ("records_batch_update", "records[] (1–100 как record_update)"),
    ("records_batch_delete", "taskIds[] (1–100)"),
    ("person_create", "requestId, name, relationshipLabel"),
    ("person_update", "personId, name, relationshipLabel"),
    ("person_archive", "personId, archived"),
    ("person_delete", "personId"),
    ("interaction_create", "label"),
    ("interaction_update", "typeId, label"),
    ("category_upsert", "id, label?, parentId?, archived?"),
    ("project_type_upsert", "id, label?, archived?"),
    ("action_upsert", "projectTypeId, id, label?, archived?"),
    ("categories_save", "tree[] (полное дерево)"),
    ("project_types_save", "types[] (полный список)"),
    ("backup", "targetPath (ZIP)"),
    ("export_excel", "targetPath (XLSX)"),
];

const PLAN_READ: &[Operation] = &[
    ("goals", "includeArchived?, status?"),
    ("goal", "goalId"),
    ("goal_history", "goalId, limit?, cursor?"),
    (
        "goal_records",
        "goalId, fromDate?, toDate?, limit?, cursor?",
    ),
    ("project_goals", "projectId"),
    ("periods", "includeArchived?"),
    ("period", "periodId"),
    ("progress", "periodId, throughDate?, includeToday?"),
    (
        "progress_records",
        "periodId, throughDate?, includeToday?, targetId?, outsideOnly?, limit?, cursor?",
    ),
    ("report", "periodId, version?"),
    ("report_versions", "periodId"),
    ("comments", "goalId или periodId, section?, limit?, cursor?"),
];

const PLAN_WRITE: &[Operation] = &[
    ("goal_create", "title, dueDate, kind: number|steps|minutes, unit?, scale?, startValue?, targetValue?, steps?, directionId?, motivation?, notes?"),
    ("goal_update", "goalId, title?, dueDate?, directionId?, motivation?, notes?, expectedRevision?"),
    ("goal_state", "goalId, action: close|reopen|archive|restore, expectedRevision?"),
    ("steps_save", "goalId, steps[{id?,title,done?,removed?}], expectedRevision?"),
    ("result_add", "goalId, operation: add|set, value (строка), factDate, requestId?, projectId?, note?, expectedRevision?"),
    ("result_void", "goalId, resultId, reason, replacement? {operation,value,factDate?,projectId?,note?}, requestId?, expectedRevision?"),
    ("project_goals_set", "targetId, goalIds[], previousGoalIds?, requestId?"),
    ("task_goals_set", "targetId, goalIds[], previousGoalIds?, requestId?"),
    ("period_create", "title, startDate, endDate, focus?, notes?, availableMinutes?, reservedMinutes?, items?, targets?[{title,mode: minimum|maximum|reference,targetMinutes,categoryId?,members?,weights?,exclusions?}]"),
    ("period_update", "periodId, expectedRevision?, изменённые поля period_create"),
    ("period_archive", "periodId, archived, expectedRevision?"),
    ("report_draft_save", "periodId, successes?, obstacles?, nextSteps?, expectedRevision?"),
    ("report_finalize", "periodId, previewToken из report, expectedRevision?"),
    ("report_reopen", "periodId, expectedRevision?"),
    ("comment_add", "goalId или periodId, section: goal|plan|progress|report, body"),
];

fn tool(name: &str, description: &str, ops: &[Operation]) -> Value {
    let names: Vec<_> = ops.iter().map(|(name, _)| name).collect();
    let hints = ops
        .iter()
        .map(|(op, fields)| format!("{op}: {fields}"))
        .collect::<Vec<_>>()
        .join("\n");
    json!({
        "name": name, "description": description,
        "inputSchema":{"type":"object","properties":{
            "operation":{"type":"string","enum":names},
            "input":{"type":"object","description":format!("Поля input по операциям. ID — строки, даты YYYY-MM-DD. ? — необязательно.\n{hints}")}
        },"required":["operation","input"],"additionalProperties":false},
        "outputSchema":{"type":"object"}
    })
}

pub fn append(tools: &mut Vec<Value>, writable: bool) {
    let mut manage = READ.to_vec();
    if writable {
        manage.extend_from_slice(WRITE);
    }
    tools.push(tool("i2_manage", if writable {
        "Журнал, проекты, справочники, аналитика и экспорт. Удаление и замена справочников требуют явного согласия пользователя."
    } else {
        "Чтение справочников, истории категорий и аналитики."
    }, &manage));
    tools.push(tool(
        "i2_planning_read",
        "Чтение целей, планов, прогресса, отчётов и комментариев. Списки в items.",
        PLAN_READ,
    ));
    if writable {
        tools.push(tool("i2_planning_write", "Изменение целей, планов, отчётов и комментариев. Для повтора используйте прежний requestId.", PLAN_WRITE));
    }
}
