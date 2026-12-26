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
