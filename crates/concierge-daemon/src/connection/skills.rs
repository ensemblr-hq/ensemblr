//! Answers to the requests about Concierge Skills (ADR 0090).

use concierge_protocol::{Failure, Request, Response};

use super::misrouted;
use crate::registry::Registry;

/// Answers a request about Concierge Skills.
pub(super) async fn answer_skills(
    registry: &Registry,
    request: Request,
) -> Result<Response, Failure> {
    Ok(match request {
        Request::ListSkills => Response::Skills {
            skills: registry.skills().await?,
        },
        Request::ReadSkill { name } => Response::SkillText {
            text: registry.read_skill(name).await?,
        },
        Request::SaveSkill {
            previous,
            text,
            account,
        } => Response::Skills {
            skills: registry.save_skill(previous, text, account).await?,
        },
        Request::SetSkillEnabled { name, enabled } => Response::Skills {
            skills: registry.set_skill_enabled(name, enabled).await?,
        },
        Request::DeleteSkill { name } => Response::Skills {
            skills: registry.delete_skill(name).await?,
        },
        other => return Err(misrouted(&other)),
    })
}
