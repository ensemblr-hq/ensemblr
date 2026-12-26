//! Local update status and restart controls, as
//! [`ensemblr_socket::update_operations`] writes them.

use crate::{Client, ClientError};

ensemblr_socket::update_operations!(concierge_protocol);
