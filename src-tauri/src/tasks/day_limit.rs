use rusqlite::Connection;

use super::TaskRecord;

const DAILY_LIMIT: i64 = 24 * 60;

pub(super) fn validate_task_date(date: &str) -> Result<(), String> {
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    if date > today.as_str() {
        return Err("Дата записи не может быть в будущем.".to_string());
    }
    Ok(())
}

pub(super) fn validate_task_duration(
    connection: &Connection,
    date: &str,
    minutes: i64,
    existing: Option<&TaskRecord>,
) -> Result<(), String> {
    let minutes_to_replace = existing
        .filter(|record| record.date == date)
        .map(|record| record.time_length);

    if minutes < 0 || (minutes == 0 && minutes_to_replace != Some(0)) {
        return Err("Укажи длительность больше нуля.".to_string());
    }

    if minutes_to_replace.is_some_and(|current| minutes <= current) {
        return Ok(());
    }

    let daily_total: i64 = connection
        .query_row(
            "SELECT COALESCE(SUM(time_length), 0) FROM tasks WHERE date = ?1",
            [date],
            |row| row.get(0),
        )
        .map_err(|error| format!("failed to load daily task total: {error}"))?;
    let already_logged = daily_total - minutes_to_replace.unwrap_or(0);
    let remaining = (DAILY_LIMIT - already_logged).max(0);
    if minutes > remaining {
        return Err(format!(
            "За {date} уже записано {already_logged} мин. Доступно для этой записи: {remaining} мин."
        ));
    }
    Ok(())
}
