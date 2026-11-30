//! Privacy scopes and authorship (PRODUCT_SPEC.md §6, PRIVACY_AND_SECURITY.md §4).

use std::fmt;
use std::str::FromStr;

use crate::DomainError;

/// Who may use a piece of content. Ordered from most to least restrictive.
///
/// New journal content is always [`PrivacyScope::PrivateOnly`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PrivacyScope {
    /// Intimate reflections. Never used outside private reflection.
    PrivateOnly,
    /// Approved general personal conversations with the agent.
    PersonalAgent,
    /// Work-related use. Not automatically public.
    Professional,
    /// Eligible for externally publishable drafts.
    PublicContentApproved,
}

impl PrivacyScope {
    pub const ALL: [Self; 4] = [
        Self::PrivateOnly,
        Self::PersonalAgent,
        Self::Professional,
        Self::PublicContentApproved,
    ];

    /// Stable storage/IPC code. Never change these strings.
    pub const fn code(self) -> &'static str {
        match self {
            Self::PrivateOnly => "private_only",
            Self::PersonalAgent => "personal_agent",
            Self::Professional => "professional",
            Self::PublicContentApproved => "public_content_approved",
        }
    }

    /// `true` if moving to `to` lets more uses see the content.
    pub fn is_widened_by(self, to: Self) -> bool {
        to > self
    }
}

impl fmt::Display for PrivacyScope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl FromStr for PrivacyScope {
    type Err = DomainError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|scope| scope.code() == s)
            .ok_or_else(|| DomainError::UnknownValue {
                kind: "privacy scope",
                value: s.to_owned(),
            })
    }
}

/// Who changes a scope. Adapters and background jobs act as `System`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeOrigin {
    /// An explicit action by the user in the UI.
    User,
    /// Any automated process: imports, consolidation, adapters.
    System,
}

/// Decide whether a scope change is allowed.
///
/// Anyone may make content *more* private. Only the user may make it *less*
/// private (architecture invariant 2: an adapter cannot expand permissions).
pub fn change_scope(
    from: PrivacyScope,
    to: PrivacyScope,
    origin: ChangeOrigin,
) -> Result<PrivacyScope, DomainError> {
    if from.is_widened_by(to) && origin != ChangeOrigin::User {
        return Err(DomainError::ScopeWideningNotAllowed { from, to });
    }
    Ok(to)
}

/// Who actually wrote a piece of text. Only `User` text can ever become
/// authentic style data (architecture invariant 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Authorship {
    User,
    ThirdParty,
    AiGenerated,
    Unknown,
}

impl Authorship {
    pub const ALL: [Self; 4] = [Self::User, Self::ThirdParty, Self::AiGenerated, Self::Unknown];

    pub const fn code(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::ThirdParty => "third_party",
            Self::AiGenerated => "ai_generated",
            Self::Unknown => "unknown",
        }
    }
}

impl FromStr for Authorship {
    type Err = DomainError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|a| a.code() == s)
            .ok_or_else(|| DomainError::UnknownValue {
                kind: "authorship",
                value: s.to_owned(),
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use PrivacyScope::*;

    #[test]
    fn scopes_are_ordered_from_most_to_least_private() {
        assert!(PrivateOnly < PersonalAgent);
        assert!(PersonalAgent < Professional);
        assert!(Professional < PublicContentApproved);
    }

    #[test]
    fn system_can_narrow_but_never_widen() {
        assert_eq!(
            change_scope(Professional, PrivateOnly, ChangeOrigin::System),
            Ok(PrivateOnly)
        );
        assert_eq!(
            change_scope(PrivateOnly, PublicContentApproved, ChangeOrigin::System),
            Err(DomainError::ScopeWideningNotAllowed {
                from: PrivateOnly,
                to: PublicContentApproved
            })
        );
    }

    #[test]
    fn user_can_widen_and_narrow() {
        assert_eq!(
            change_scope(PrivateOnly, Professional, ChangeOrigin::User),
            Ok(Professional)
        );
        assert_eq!(
            change_scope(Professional, PrivateOnly, ChangeOrigin::User),
            Ok(PrivateOnly)
        );
    }

    #[test]
    fn codes_round_trip_and_unknown_codes_fail() {
        for scope in PrivacyScope::ALL {
            assert_eq!(scope.code().parse::<PrivacyScope>(), Ok(scope));
        }
        for a in Authorship::ALL {
            assert_eq!(a.code().parse::<Authorship>(), Ok(a));
        }
        assert!("public".parse::<PrivacyScope>().is_err());
    }
}
