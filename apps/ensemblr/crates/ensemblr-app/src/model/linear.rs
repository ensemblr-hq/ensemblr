//! Linear's own state in the app: its browser sign-in and its Work on issue
//! script row. The issues it holds are the Issues view's, in `model::issues`.

use ensemblr_core::integrations::SignInId;

use crate::model::linear_script::ScriptRow;

/// What only Linear's connect flow and Settings row keep.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct LinearModel {
    /// Linear's custom script file, as Settings shows it (phase 26).
    pub(crate) script: ScriptRow,
    /// The browser sign-in waiting on its loopback callback.
    pub(crate) sign_in: Option<SignInId>,
    /// The request to bind a callback and make the browser URL is running.
    pub(crate) sign_in_starting: bool,
    /// The organization requested by an in-flight reconnect.
    pub(crate) reconnect_organization: Option<String>,
}
