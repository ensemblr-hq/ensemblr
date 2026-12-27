//! Answers to the requests about Concierge Skills (ADR 0090).

use concierge_protocol::{Failure, Response, SkillRequest};

use crate::registry::Registry;

/// Answers a request about Concierge Skills.
pub(super) async fn answer_skills(
    registry: &Registry,
    request: SkillRequest,
) -> Result<Response, Failure> {
    Ok(match request {
        SkillRequest::List => Response::Skills {
            skills: registry.skills().await?,
        },
        SkillRequest::Read { name } => Response::SkillText {
            text: registry.read_skill(name).await?,
        },
        SkillRequest::Save {
            previous,
            text,
            account,
        } => Response::Skills {
            skills: registry.save_skill(previous, text, account).await?,
        },
        SkillRequest::SetEnabled { name, enabled } => Response::Skills {
            skills: registry.set_skill_enabled(name, enabled).await?,
        },
        SkillRequest::Delete { name } => Response::Skills {
            skills: registry.delete_skill(name).await?,
        },
    })
}
