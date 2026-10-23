//! Ids for Concierge's own things. Each is a UUID that the daemon generates;
//! they share ensemblr-base's id macro, so every id fails to parse with the
//! same [`ParseIdError`](crate::ParseIdError).

ensemblr_base::id! {
    /// Identifies a Task.
    TaskId
}

ensemblr_base::id! {
    /// Identifies a Project.
    ProjectId
}

ensemblr_base::id! {
    /// Identifies an Automation.
    AutomationId
}

ensemblr_base::id! {
    /// Identifies a Run of an Automation.
    RunId
}

#[cfg(test)]
mod tests {
    use super::TaskId;

    const SAMPLE: &str = "67e55044-10b1-426f-9247-bb680e5fe0c8";

    #[test]
    fn a_task_id_survives_a_round_trip_through_its_string_form() {
        let id: TaskId = SAMPLE.parse().unwrap();

        assert_eq!(id.to_string(), SAMPLE);
        assert_eq!(id.to_string().parse::<TaskId>().unwrap(), id);
    }

    #[test]
    fn parsing_a_task_id_names_it() {
        let error = "x".parse::<TaskId>().unwrap_err();

        assert_eq!(error.to_string(), "not a valid TaskId");
    }
}
