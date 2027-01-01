use super::types::{CommentAddInput, CommentItem, CommentListInput};
use rusqlite::{params, Connection};

pub fn add_comment(input: CommentAddInput) -> Result<CommentItem, String> {
    let mut connection = crate::storage::open_app_database_connection()?;
    let transaction = connection
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|error| format!("failed to start comment save: {error}"))?;
    let item = add_comment_in_transaction(&transaction, &input)?;
    transaction
        .commit()
        .map_err(|error| format!("failed to commit comment save: {error}"))?;
    Ok(item)
}

pub(crate) fn add_comment_in_transaction(
    connection: &Connection,
    input: &CommentAddInput,
) -> Result<CommentItem, String> {
    let author = match input.author.as_deref().map(str::trim) {
        Some("agent") => "agent",
        Some("user") | None => "user",
        Some(_) => "user",
    };
    let body = input.body.trim();
    if body.is_empty() {
        return Err("comment body cannot be empty".into());
    }
    let (goal_id, period_id): (Option<i64>, Option<i64>) = match input.section.as_str() {
        "goal" => {
            let goal_id = input
                .goal_id
                .as_deref()
                .ok_or("goalId is required for a goal comment")?
                .trim()
                .parse::<i64>()
                .map_err(|_| "invalid goal id".to_string())?;
            let exists: bool = connection
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM goals WHERE id=?1)",
                    [goal_id],
                    |row| row.get(0),
                )
                .map_err(|error| format!("failed to load goal: {error}"))?;
            if !exists {
                return Err(format!("goal id {goal_id} does not exist"));
            }
            if input.period_id.is_some() {
                return Err("goal comment cannot have periodId".into());
            }
            (Some(goal_id), None)
        }
        "plan" | "progress" | "report" => {
            let period_id = input
                .period_id
                .as_deref()
                .ok_or("periodId is required for a plan comment")?
                .trim()
                .parse::<i64>()
                .map_err(|_| "invalid period id".to_string())?;
            let exists: bool = connection
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM planning_periods WHERE id=?1)",
                    [period_id],
                    |row| row.get(0),
                )
                .map_err(|error| format!("failed to load period: {error}"))?;
            if !exists {
                return Err(format!("period id {period_id} does not exist"));
            }
            if input.goal_id.is_some() {
                return Err("plan comment cannot have goalId".into());
            }
            (None, Some(period_id))
        }
        other => return Err(format!("unknown comment section '{other}'")),
    };
    let now = crate::goals::types::now_rfc3339();
    connection
        .execute(
            "INSERT INTO planning_comments (goal_id, period_id, section, author, body, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![goal_id, period_id, input.section, author, body, now],
        )
        .map_err(|error| format!("failed to insert comment: {error}"))?;
    let id = connection.last_insert_rowid();
    Ok(CommentItem {
        id: id.to_string(),
        goal_id: goal_id.map(|id| id.to_string()),
        period_id: period_id.map(|id| id.to_string()),
        section: input.section.clone(),
        author: author.to_string(),
        body: body.to_string(),
        created_at: now,
    })
}

pub fn load_comments(input: CommentListInput) -> Result<Vec<CommentItem>, String> {
    let connection = crate::storage::open_app_database_connection()?;
    load_comments_from_connection(&connection, &input)
}

pub(crate) fn load_comments_from_connection(
    connection: &Connection,
    input: &CommentListInput,
) -> Result<Vec<CommentItem>, String> {
    let limit = input.limit.unwrap_or(100);
    if !(1..=200).contains(&limit) {
        return Err("limit must be between 1 and 200".into());
    }
    let mut sql = String::from(
        "SELECT id, goal_id, period_id, section, author, body, created_at FROM planning_comments WHERE 1=1",
    );
    let mut params_vec: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
    if let Some(goal_id) = &input.goal_id {
        let parsed: i64 = goal_id
            .trim()
            .parse()
            .map_err(|_| "invalid goal id".to_string())?;
        sql.push_str(" AND goal_id = ?");
        params_vec.push(Box::new(parsed));
    }
    if let Some(period_id) = &input.period_id {
        let parsed: i64 = period_id
            .trim()
            .parse()
            .map_err(|_| "invalid period id".to_string())?;
        sql.push_str(" AND period_id = ?");
        params_vec.push(Box::new(parsed));
    }
    if let Some(section) = &input.section {
        sql.push_str(" AND section = ?");
        params_vec.push(Box::new(section.clone()));
    }
    sql.push_str(" ORDER BY id DESC");
    let mut statement = connection
        .prepare(&sql)
        .map_err(|error| format!("failed to prepare comments: {error}"))?;
    let refs: Vec<&dyn rusqlite::ToSql> = params_vec.iter().map(|p| p.as_ref()).collect();
    let all = statement
        .query_map(refs.as_slice(), map_comment_row)
        .map_err(|error| format!("failed to query comments: {error}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to read comments: {error}"))?;
    let binding = serde_json::json!({
        "goalId": input.goal_id, "periodId": input.period_id, "section": input.section,
        "ids": all.iter().map(|item| &item.id).collect::<Vec<_>>()
    });
    let revision = super::periods::hash_json(&binding)?;
    let offset = match input.cursor.as_deref() {
        None => 0,
        Some(cursor) => {
            let (hash, offset) = cursor
                .split_once(':')
                .ok_or("INVALID_INPUT: invalid cursor")?;
            if hash != revision {
                return Err("INVALID_INPUT: cursor no longer matches query".into());
            }
            offset
                .parse::<usize>()
                .map_err(|_| "INVALID_INPUT: invalid cursor".to_string())?
        }
    };
    if offset > all.len() {
        return Err("INVALID_INPUT: invalid cursor".into());
    }
    let end = (offset + limit).min(all.len());
    Ok(all[offset..end].to_vec())
}

pub(crate) fn load_goal_comments(
    connection: &Connection,
    goal_id: i64,
) -> Result<Vec<CommentItem>, String> {
    let mut statement = connection
        .prepare(
            "SELECT id, goal_id, period_id, section, author, body, created_at
             FROM planning_comments WHERE goal_id=?1 ORDER BY id ASC",
        )
        .map_err(|error| format!("failed to prepare goal comments: {error}"))?;
    let items = statement
        .query_map([goal_id], map_comment_row)
        .map_err(|error| format!("failed to query goal comments: {error}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to read goal comments: {error}"))?;
    Ok(items)
}

pub(crate) fn load_period_comments(
    connection: &Connection,
    period_id: i64,
    section: &str,
) -> Result<Vec<CommentItem>, String> {
    let mut statement = connection
        .prepare(
            "SELECT id, goal_id, period_id, section, author, body, created_at
             FROM planning_comments WHERE period_id=?1 AND section=?2 ORDER BY id ASC",
        )
        .map_err(|error| format!("failed to prepare period comments: {error}"))?;
    let items = statement
        .query_map(params![period_id, section], map_comment_row)
        .map_err(|error| format!("failed to query period comments: {error}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("failed to read period comments: {error}"))?;
    Ok(items)
}

fn map_comment_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<CommentItem> {
    Ok(CommentItem {
        id: row.get::<_, i64>(0)?.to_string(),
        goal_id: row.get::<_, Option<i64>>(1)?.map(|id| id.to_string()),
        period_id: row.get::<_, Option<i64>>(2)?.map(|id| id.to_string()),
        section: row.get(3)?,
        author: row.get(4)?,
        body: row.get(5)?,
        created_at: row.get(6)?,
    })
}
