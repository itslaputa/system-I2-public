pub mod decimal;
pub mod service;
#[cfg(test)]
mod tests;
pub mod types;

pub use service::{
    add_result, create_goal, load_goal, load_goal_history, load_goal_list, load_goal_records,
    save_steps, set_goal_state, set_project_goals, set_task_goals, update_goal, void_result,
};
pub use types::*;

pub use service::{add_result_in_transaction, create_goal_in_transaction};
pub(crate) use service::{
    bump_goal_for_record_change, load_goal_detail_from_connection,
    load_goal_history_from_connection, load_goal_list_from_connection,
    load_goal_records_from_connection, load_project_goal_ids, load_task_goal_ids,
    normalize_goal_id_list, save_steps_in_transaction, set_goal_state_in_transaction,
    set_project_goals_in_transaction, set_task_goals_in_transaction, update_goal_in_transaction,
    void_result_in_transaction,
};
