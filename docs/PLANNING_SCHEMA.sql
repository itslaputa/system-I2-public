-- System-I2. Проект добавочных таблиц для SQLite v3. Только документация.
-- Не подключён к приложению. Проверять в памяти с включёнными foreign_keys.
-- Транзакция, проверка версии, проверка правил продукта и смена user_version принадлежат Rust.
-- date(...,'+0 days') нормализует невозможные дни. IS исключает проход NULL в CHECK.
-- Внешние таблицы tasks(id), projects(id) уже существуют.
-- Календарные даты YYYY-MM-DD. Метки времени RFC3339 UTC.
-- INTEGER для сумм в минимальных долях, минут, идентификаторов и весов.
-- Проверки между строками и инварианты, зависящие от справочников, см. PLANNING_SPEC.md.

CREATE TABLE goals (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    title TEXT NOT NULL CHECK(length(trim(title)) > 0),
    direction_id TEXT,
    motivation TEXT,
    notes TEXT,
    due_date TEXT NOT NULL CHECK(date(due_date,'+0 days') IS due_date),
    kind TEXT NOT NULL CHECK(kind IN ('number','steps','minutes')),
    unit TEXT,
    scale INTEGER NOT NULL DEFAULT 0 CHECK(scale BETWEEN 0 AND 6),
    start_value INTEGER,
    target_value INTEGER,
    state TEXT NOT NULL DEFAULT 'open' CHECK(state IN ('open','closed')),
    archived_at TEXT,
    revision INTEGER NOT NULL DEFAULT 1 CHECK(revision > 0),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE(id,kind),
    CHECK (
        (kind='number' AND unit IS NOT NULL AND length(trim(unit))>0
         AND start_value IS NOT NULL AND target_value IS NOT NULL AND start_value<>target_value)
        OR (kind='minutes' AND unit IS NULL AND scale=0 AND start_value IS NOT NULL
            AND start_value=0 AND target_value IS NOT NULL AND target_value>0)
        OR (kind='steps' AND unit IS NULL AND scale=0 AND start_value IS NULL AND target_value IS NULL)
    )
) STRICT;
CREATE INDEX idx_goals_deadline ON goals(archived_at, state, due_date);

CREATE TABLE goal_steps (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    goal_id INTEGER NOT NULL,
    goal_kind TEXT GENERATED ALWAYS AS ('steps') VIRTUAL,
    title TEXT NOT NULL CHECK(length(trim(title))>0),
    position INTEGER NOT NULL CHECK(position>=0),
    done INTEGER NOT NULL DEFAULT 0 CHECK(done IN (0,1)),
    removed_at TEXT,
    FOREIGN KEY(goal_id,goal_kind) REFERENCES goals(id,kind) ON DELETE RESTRICT
) STRICT;
CREATE INDEX idx_goal_steps ON goal_steps(goal_id, removed_at, position, id);

CREATE TABLE goal_results (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    goal_id INTEGER NOT NULL,
    goal_kind TEXT GENERATED ALWAYS AS ('number') VIRTUAL,
    fact_date TEXT NOT NULL CHECK(date(fact_date,'+0 days') IS fact_date),
    operation TEXT NOT NULL CHECK(operation IN ('add','set')),
    amount INTEGER NOT NULL CHECK(typeof(amount)='integer'),
    project_id INTEGER REFERENCES projects(id) ON DELETE SET NULL,
    project_label_at_entry TEXT,
    note TEXT,
    author TEXT NOT NULL CHECK(author IN ('user','agent','import')),
    created_at TEXT NOT NULL,
    voided_at TEXT,
    void_reason TEXT,
    FOREIGN KEY(goal_id,goal_kind) REFERENCES goals(id,kind) ON DELETE RESTRICT,
    CHECK ((voided_at IS NULL AND void_reason IS NULL) OR
           (voided_at IS NOT NULL AND void_reason IS NOT NULL AND length(trim(void_reason))>0))
) STRICT;
CREATE INDEX idx_goal_results ON goal_results(goal_id, fact_date, id);
CREATE INDEX idx_goal_results_project ON goal_results(project_id);

-- Предложения в черновике и фактические связи разделены.
CREATE TABLE project_goals (
    project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    goal_id INTEGER NOT NULL REFERENCES goals(id) ON DELETE RESTRICT,
    PRIMARY KEY(project_id, goal_id)
) STRICT;
CREATE INDEX idx_project_goals_goal ON project_goals(goal_id, project_id);

CREATE TABLE task_goals (
    task_id INTEGER NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    goal_id INTEGER NOT NULL REFERENCES goals(id) ON DELETE RESTRICT,
    PRIMARY KEY(task_id, goal_id)
) STRICT;
CREATE INDEX idx_task_goals_goal ON task_goals(goal_id, task_id);

-- История изменений, включая шаги, срок и изменение вклада записи.
-- Сохранять минимальные старые/новые значения, без полного текста записи журнала.
CREATE TABLE goal_history (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    goal_id INTEGER NOT NULL REFERENCES goals(id) ON DELETE RESTRICT,
    revision INTEGER NOT NULL CHECK(revision>0),
    event_kind TEXT NOT NULL,
    author TEXT NOT NULL CHECK(author IN ('user','agent','import')),
    created_at TEXT NOT NULL,
    change_json TEXT NOT NULL CHECK(json_valid(change_json)),
    UNIQUE(goal_id, revision)
) STRICT;

CREATE TABLE planning_periods (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    title TEXT NOT NULL CHECK(length(trim(title))>0),
    start_date TEXT NOT NULL CHECK(date(start_date,'+0 days') IS start_date),
    end_exclusive TEXT NOT NULL CHECK(date(end_exclusive,'+0 days') IS end_exclusive AND start_date<end_exclusive),
    focus TEXT,
    notes TEXT,
    available_minutes INTEGER CHECK(available_minutes IS NULL OR available_minutes>=0),
    reserved_minutes INTEGER NOT NULL DEFAULT 0 CHECK(reserved_minutes>=0),
    locked INTEGER NOT NULL DEFAULT 0 CHECK(locked IN (0,1)),
    archived_at TEXT,
    revision INTEGER NOT NULL DEFAULT 1 CHECK(revision>0),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    CHECK(available_minutes IS NULL OR reserved_minutes<=available_minutes),
    CHECK(coalesce(available_minutes,reserved_minutes) <= (julianday(end_exclusive)-julianday(start_date))*1440)
) STRICT;
CREATE INDEX idx_planning_dates ON planning_periods(archived_at, start_date, end_exclusive);

CREATE TABLE planning_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    period_id INTEGER NOT NULL REFERENCES planning_periods(id) ON DELETE RESTRICT,
    kind TEXT NOT NULL CHECK(kind IN ('priority','task')),
    title TEXT NOT NULL CHECK(length(trim(title))>0),
    due_date TEXT CHECK(due_date IS NULL OR date(due_date,'+0 days') IS due_date),
    done INTEGER NOT NULL DEFAULT 0 CHECK(done IN (0,1)),
    position INTEGER NOT NULL CHECK(position>=0)
) STRICT;
CREATE INDEX idx_planning_items ON planning_items(period_id, position, id);

CREATE TRIGGER planning_item_dates_insert BEFORE INSERT ON planning_items
WHEN NEW.due_date IS NOT NULL AND NOT EXISTS (
    SELECT 1 FROM planning_periods WHERE id=NEW.period_id AND NEW.due_date>=start_date AND NEW.due_date<end_exclusive
)
BEGIN SELECT RAISE(ABORT,'item outside planning period'); END;
CREATE TRIGGER planning_item_dates_update BEFORE UPDATE OF due_date,period_id ON planning_items
WHEN NEW.due_date IS NOT NULL AND NOT EXISTS (
    SELECT 1 FROM planning_periods WHERE id=NEW.period_id AND NEW.due_date>=start_date AND NEW.due_date<end_exclusive
)
BEGIN SELECT RAISE(ABORT,'item outside planning period'); END;
CREATE TRIGGER planning_period_dates_update BEFORE UPDATE OF start_date,end_exclusive ON planning_periods
WHEN EXISTS (
    SELECT 1 FROM planning_items WHERE period_id=OLD.id AND (due_date<NEW.start_date OR due_date>=NEW.end_exclusive)
)
BEGIN SELECT RAISE(ABORT,'review item dates before period change'); END;

CREATE TABLE planning_targets (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    period_id INTEGER NOT NULL REFERENCES planning_periods(id) ON DELETE RESTRICT,
    title TEXT NOT NULL CHECK(length(trim(title))>0),
    mode TEXT NOT NULL CHECK(mode IN ('minimum','maximum','reference')),
    target_minutes INTEGER NOT NULL CHECK(target_minutes>0 OR (mode='maximum' AND target_minutes=0)),
    category_id TEXT CHECK(category_id IS NULL OR length(trim(category_id))>0),
    is_group INTEGER GENERATED ALWAYS AS (category_id IS NULL) VIRTUAL,
    position INTEGER NOT NULL CHECK(position>=0),
    notes TEXT,
    unresolved_rule TEXT,
    UNIQUE(period_id, id, is_group),
    UNIQUE(period_id, category_id)
) STRICT;
-- Вычисляемые признаки запрещают вложенные группы и смешивание периодов.
CREATE TABLE planning_members (
    period_id INTEGER NOT NULL,
    group_id INTEGER NOT NULL,
    member_id INTEGER NOT NULL CHECK(member_id<>group_id),
    parent_kind INTEGER GENERATED ALWAYS AS (1) VIRTUAL,
    child_kind INTEGER GENERATED ALWAYS AS (0) VIRTUAL,
    PRIMARY KEY(group_id, member_id),
    FOREIGN KEY(period_id, group_id, parent_kind) REFERENCES planning_targets(period_id, id, is_group) ON DELETE CASCADE,
    FOREIGN KEY(period_id, member_id, child_kind) REFERENCES planning_targets(period_id, id, is_group) ON DELETE RESTRICT
) STRICT;
CREATE INDEX idx_planning_members_child ON planning_members(period_id, member_id);

-- Стабильный ID исключения сохраняется даже после исчезновения объекта.
-- Для удалённых ссылок выдавать предупреждение, не применять фильтр по совпадению имени.
CREATE TABLE planning_exclusions (
    target_id INTEGER NOT NULL REFERENCES planning_targets(id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK(kind IN ('category','project')),
    reference_id TEXT NOT NULL CHECK(length(trim(reference_id))>0),
    PRIMARY KEY(target_id, kind, reference_id)
) STRICT;
CREATE TABLE planning_weights (
    target_id INTEGER NOT NULL REFERENCES planning_targets(id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK(kind IN ('weekday','date')),
    day_key TEXT NOT NULL,
    weight INTEGER NOT NULL CHECK(weight BETWEEN 0 AND 1440),
    PRIMARY KEY(target_id, kind, day_key),
    CHECK((kind='weekday' AND day_key IN ('1','2','3','4','5','6','7'))
        OR (kind='date' AND date(day_key,'+0 days') IS day_key))
) STRICT;

CREATE TABLE planning_revisions (
    period_id INTEGER NOT NULL REFERENCES planning_periods(id) ON DELETE RESTRICT,
    revision INTEGER NOT NULL CHECK(revision>0),
    author TEXT NOT NULL CHECK(author IN ('user','agent','import')),
    created_at TEXT NOT NULL,
    definition_json TEXT NOT NULL CHECK(json_valid(definition_json)),
    PRIMARY KEY(period_id, revision)
) STRICT;
CREATE TABLE planning_report_drafts (
    period_id INTEGER PRIMARY KEY REFERENCES planning_periods(id) ON DELETE RESTRICT,
    revision INTEGER NOT NULL CHECK(revision>0),
    successes TEXT,
    obstacles TEXT,
    next_steps TEXT,
    author TEXT NOT NULL CHECK(author IN ('user','agent')),
    updated_at TEXT NOT NULL
) STRICT;
CREATE TABLE planning_reports (
    period_id INTEGER NOT NULL,
    version INTEGER NOT NULL CHECK(version>0),
    period_revision INTEGER NOT NULL,
    created_at TEXT NOT NULL,
    author TEXT NOT NULL CHECK(author IN ('user','agent')),
    format_version INTEGER NOT NULL CHECK(format_version>0),
    snapshot_json TEXT NOT NULL CHECK(json_valid(snapshot_json)),
    PRIMARY KEY(period_id, version),
    FOREIGN KEY(period_id, period_revision) REFERENCES planning_revisions(period_id, revision) ON DELETE RESTRICT
) STRICT;

-- Защищаем сохранённые версии в том числе от INSERT OR REPLACE.
CREATE TRIGGER planning_reports_no_update BEFORE UPDATE ON planning_reports
BEGIN SELECT RAISE(ABORT,'report is frozen'); END;
CREATE TRIGGER planning_reports_no_delete BEFORE DELETE ON planning_reports
BEGIN SELECT RAISE(ABORT,'report is frozen'); END;
CREATE TRIGGER planning_reports_no_replace BEFORE INSERT ON planning_reports
WHEN EXISTS (SELECT 1 FROM planning_reports WHERE period_id=NEW.period_id AND version=NEW.version)
BEGIN SELECT RAISE(ABORT,'report is frozen'); END;

CREATE TABLE planning_comments (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    goal_id INTEGER REFERENCES goals(id) ON DELETE RESTRICT,
    period_id INTEGER REFERENCES planning_periods(id) ON DELETE RESTRICT,
    section TEXT NOT NULL CHECK(section IN ('goal','plan','progress','report')),
    author TEXT NOT NULL CHECK(author IN ('user','agent')),
    body TEXT NOT NULL CHECK(length(trim(body))>0),
    created_at TEXT NOT NULL,
    CHECK ((section='goal' AND goal_id IS NOT NULL AND period_id IS NULL) OR
           (section<>'goal' AND goal_id IS NULL AND period_id IS NOT NULL))
) STRICT;
CREATE INDEX idx_comments_goal ON planning_comments(goal_id, id);
CREATE INDEX idx_comments_period ON planning_comments(period_id, section, id);

-- Повторы команд отдельно от идентичности исходной заметки.
CREATE TABLE planning_receipts (
    request_id TEXT PRIMARY KEY NOT NULL CHECK(length(trim(request_id))>0),
    operation TEXT NOT NULL,
    fingerprint TEXT NOT NULL,
    result_json TEXT NOT NULL CHECK(json_valid(result_json)),
    created_at TEXT NOT NULL
) STRICT;
CREATE TABLE planning_sources (
    source_key TEXT PRIMARY KEY NOT NULL CHECK(length(trim(source_key))>0),
    content_sha256 TEXT NOT NULL CHECK(length(content_sha256)=64 AND content_sha256 NOT GLOB '*[^0-9a-f]*'),
    goal_id INTEGER UNIQUE REFERENCES goals(id) ON DELETE RESTRICT,
    period_id INTEGER UNIQUE REFERENCES planning_periods(id) ON DELETE RESTRICT,
    imported_at TEXT NOT NULL,
    CHECK((goal_id IS NULL)<>(period_id IS NULL))
) STRICT;
