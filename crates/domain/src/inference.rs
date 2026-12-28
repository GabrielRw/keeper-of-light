//! The inference graph (ADR 0019): which statements about the user rest on
//! which, and how firmly.
//!
//! A conventional memory stores conclusions. This graph stores *derivations*:
//! propositions, and the inferential steps that lead from premises to a
//! conclusion. It applies a few of Korzybski's extensional devices as data
//! rules rather than as wording:
//!
//! - **Non-identification.** A proposition is a description, never the
//!   person or event. Who produced it is kept: a [`Origin::Recorded`] quote
//!   from a source (with that text's real authorship), or
//!   [`Origin::Generated`] text from the system. The type makes it impossible
//!   to store a model's words as the user's.
//! - **Indexing.** Two recorded propositions with identical words are still
//!   two occurrences: [`Proposition::occurrence`] is the quoted span, not the
//!   text.
//! - **Dating.** Every proposition is true *as of* a time; a general claim
//!   whose newest support is old is flagged ([`Finding::Stale`]).
//! - **Non-allness.** A [`Scope`] says how much a statement claims, and
//!   [`Proposition::limits`] what it leaves out.
//!
//! The foundation ("basis") is the recorded, *particular* reports of chosen
//! authors, by default the user. A user's own general statement ("nobody
//! respects me") is recorded as said, but it is not a foundation: its
//! support comes only through derivations. Inferential depth is measured from
//! that basis ([`InferenceGraph::anchoring`]), never from vocabulary.
//!
//! Anchoring is computed, not stored (as in a justification-based truth
//! maintenance system): retracting or rejecting a proposition withdraws
//! everything that depended on it, and [`InferenceGraph::revise`] reports
//! what lost its footing.
//!
//! "Anchored" means *traceable to recorded reports*, not *true*: a report is
//! itself a verbal abstraction, and a valid step from anchored premises can
//! still be wrong. The checks here are structural; judging whether a step's
//! content follows is a model's job (ADR 0019, pipeline stage 3), recorded
//! as findings on the same graph.

use std::collections::{BTreeMap, BTreeSet};

use crate::DomainError;
use crate::ids::{InferenceId, PropositionId, SourceId};
use crate::memory::EvidenceSpan;
use crate::privacy::Authorship;
use crate::time::Timestamp;

/// Longest proposition text accepted (characters).
pub const MAX_PROPOSITION_CHARS: usize = 500;
/// Most limit notes on one proposition.
pub const MAX_LIMITS: usize = 8;
/// Distinct situations (days) a [`Scope::Most`] or [`Scope::All`]
/// generalisation or causal claim needs before it is not flagged as
/// overgeneralised. Provisional: to be set from the korzybski evals.
pub const MIN_SITUATIONS_FOR_GENERAL: usize = 3;
/// Distinct situations (days) a [`Scope::Some`] causal claim ("matcha
/// keeps me awake") needs: one co-occurrence is not a cause.
pub const MIN_SITUATIONS_FOR_CAUSAL: usize = 2;
/// A general claim whose newest support is older than this is flagged stale.
pub const STALE_AFTER_DAYS: i64 = 365;

/// How much a proposition claims (non-allness). Assigned when the
/// proposition is recorded or generated; it is the claim's quantification,
/// not an "abstraction level".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Scope {
    /// One dated occurrence: "On Tuesday Marc talked over me."
    Particular,
    /// Some occurrences: "Marc sometimes talks over me."
    Some,
    /// Most occurrences or people: "People at work usually ignore me."
    Most,
    /// Every occurrence or person: "Nobody respects me."
    All,
}

impl Scope {
    pub const ALL: [Self; 4] = [Self::Particular, Self::Some, Self::Most, Self::All];

    pub const fn code(self) -> &'static str {
        match self {
            Self::Particular => "particular",
            Self::Some => "some",
            Self::Most => "most",
            Self::All => "all",
        }
    }

    /// Claims about most or all occurrences.
    pub const fn is_general(self) -> bool {
        matches!(self, Self::Most | Self::All)
    }
}

impl std::str::FromStr for Scope {
    type Err = DomainError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|x| x.code() == s)
            .ok_or_else(|| DomainError::UnknownValue {
                kind: "scope",
                value: s.to_owned(),
            })
    }
}

/// Where a proposition's words come from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origin {
    /// Quoted from a source. `author` is who wrote that text (the segment's
    /// `actual_author`), so a third party's words or an imported AI text are
    /// never taken for the user's.
    Recorded { span: EvidenceSpan, author: Authorship },
    /// Written by the system: a model (id and prompt version) or a rule.
    /// Never the user's words, whatever it paraphrases.
    Generated { by: String },
}

impl Origin {
    /// Who wrote the proposition's words.
    pub const fn author(&self) -> Authorship {
        match self {
            Self::Recorded { author, .. } => *author,
            Self::Generated { .. } => Authorship::AiGenerated,
        }
    }

    pub const fn is_generated(&self) -> bool {
        matches!(self, Self::Generated { .. })
    }

    /// The source the words were taken from, if recorded.
    pub fn source(&self) -> Option<SourceId> {
        match self {
            Self::Recorded { span, .. } => Some(span.source_id),
            Self::Generated { .. } => None,
        }
    }
}

/// The user's verdict on a proposition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Review {
    Unreviewed,
    Confirmed,
    /// Rejected propositions support nothing, and are never proposed again
    /// silently (ADR 0002).
    Rejected,
}

impl Review {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Unreviewed => "unreviewed",
            Self::Confirmed => "confirmed",
            Self::Rejected => "rejected",
        }
    }
}

impl std::str::FromStr for Review {
    type Err = DomainError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        [Self::Unreviewed, Self::Confirmed, Self::Rejected]
            .into_iter()
            .find(|x| x.code() == s)
            .ok_or_else(|| DomainError::UnknownValue {
                kind: "review",
                value: s.to_owned(),
            })
    }
}

/// One statement in the graph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proposition {
    pub id: PropositionId,
    pub text: String,
    pub origin: Origin,
    /// When the statement holds (dating): for a report, usually when it was
    /// written; for a derived claim, its newest support when it was derived.
    pub as_of: Timestamp,
    pub scope: Scope,
    pub review: Review,
    /// Withdrawn by a revision. Kept for history, supports nothing.
    pub retracted: bool,
    /// What this statement leaves out or cannot say, one line each
    /// ("only describes the meeting, not the rest of the week").
    pub limits: Vec<String>,
}

impl Proposition {
    /// The occurrence this proposition describes, for indexing: the quoted
    /// span for a recorded one (two identical sentences written on two days
    /// are two occurrences), else the proposition itself.
    pub fn occurrence(&self) -> Occurrence {
        match &self.origin {
            Origin::Recorded { span, .. } => Occurrence::Span {
                source: span.source_id,
                start: span.byte_start,
                end: span.byte_end,
            },
            Origin::Generated { .. } => Occurrence::Generated(self.id),
        }
    }

    const fn usable(&self) -> bool {
        !self.retracted && !matches!(self.review, Review::Rejected)
    }
}

/// See [`Proposition::occurrence`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Occurrence {
    Span {
        source: SourceId,
        start: usize,
        end: usize,
    },
    Generated(PropositionId),
}

/// What kind of step leads from premises to a conclusion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InferenceKind {
    /// Follows necessarily if the premises hold.
    Deduction,
    /// From occurrences to a pattern: "three times → usually".
    Generalisation,
    /// Introduces a cause: "because I slept badly".
    Causal,
    /// Ascribes an intention or attitude to someone: "he wanted to humiliate me".
    Attribution,
    /// Reads a meaning into behaviour: "she looked away → she was annoyed".
    Interpretation,
    /// The best explanation among rivals.
    Abduction,
    /// From a similar case.
    Analogy,
}

impl InferenceKind {
    pub const ALL: [Self; 7] = [
        Self::Deduction,
        Self::Generalisation,
        Self::Causal,
        Self::Attribution,
        Self::Interpretation,
        Self::Abduction,
        Self::Analogy,
    ];

    pub const fn code(self) -> &'static str {
        match self {
            Self::Deduction => "deduction",
            Self::Generalisation => "generalisation",
            Self::Causal => "causal",
            Self::Attribution => "attribution",
            Self::Interpretation => "interpretation",
            Self::Abduction => "abduction",
            Self::Analogy => "analogy",
        }
    }
}

impl std::str::FromStr for InferenceKind {
    type Err = DomainError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|x| x.code() == s)
            .ok_or_else(|| DomainError::UnknownValue {
                kind: "inference kind",
                value: s.to_owned(),
            })
    }
}

/// Whether a step is how someone actually reasoned, or a possible route.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Derivation {
    /// The author stated this reasoning ("…so I think…", "…because…"):
    /// quoted. Only this may be presented as how they reached it.
    Recorded(EvidenceSpan),
    /// Proposed by the system as one possible route. Never presented as the
    /// person's actual history, nor as the model's own reasoning process.
    Reconstructed { by: String },
}

impl Derivation {
    pub const fn is_recorded(&self) -> bool {
        matches!(self, Self::Recorded(_))
    }
}

/// One premise of a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Premise {
    pub proposition: PropositionId,
    /// `false` for an implicit premise: one the step needs but nobody stated
    /// (an enthymeme's missing premise, an assumed norm).
    pub explicit: bool,
}

/// One inferential step: premises → conclusion. A conclusion may have
/// several steps (competing or independent routes); a proposition may be a
/// premise of many.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inference {
    pub id: InferenceId,
    pub premises: Vec<Premise>,
    pub conclusion: PropositionId,
    pub kind: InferenceKind,
    pub derivation: Derivation,
    pub retracted: bool,
}

/// How a proposition stands relative to a basis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    /// A recorded particular report by a basis author: a foundation.
    Basis,
    /// Confirmed by the user as something they hold (a norm, a value, a
    /// reading of themselves). Anchored as *accepted*, never counted as an
    /// observed occurrence.
    Accepted,
    /// Reached from the basis in `depth` steps (the shortest anchored route);
    /// `recorded_route` when some anchored route uses only recorded steps.
    Derived { depth: u32, recorded_route: bool },
    /// No route from the basis.
    Unanchored,
}

impl Anchor {
    pub const fn is_anchored(self) -> bool {
        !matches!(self, Self::Unanchored)
    }

    /// 0 for the basis; `None` when unanchored.
    pub const fn depth(self) -> Option<u32> {
        match self {
            Self::Basis | Self::Accepted => Some(0),
            Self::Derived { depth, .. } => Some(depth),
            Self::Unanchored => None,
        }
    }
}

/// A problem the structural verifier found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Finding {
    /// No route from the basis. `gaps` are where the support runs out:
    /// premises (or the proposition itself) that are neither foundations nor
    /// derived from them. These are what an investigation could look at.
    Unanchored {
        proposition: PropositionId,
        gaps: Vec<PropositionId>,
    },
    /// Anchored only through reconstructed steps: a possible route, not the
    /// person's recorded reasoning.
    OnlyReconstructed { proposition: PropositionId },
    /// A general claim, or a causal claim about more than one occasion, from
    /// too few distinct situations. A situation is a day: two entries about
    /// the same afternoon are one occasion (dating), and two days described
    /// in identical words are two (indexing).
    Overgeneralised {
        inference: InferenceId,
        situations: usize,
        occurrences: usize,
        scope: Scope,
    },
    /// A step leans on an implicit premise that is itself unanchored.
    RestsOnAssumption {
        inference: InferenceId,
        assumption: PropositionId,
    },
    /// A proposition conflicts with an anchored one: a counterexample or a
    /// rival account it must answer. Reported whether or not the
    /// proposition itself is anchored: an unsupported claim with a recorded
    /// counterexample is contradicted, not merely unknown.
    Contested {
        proposition: PropositionId,
        by: PropositionId,
    },
    /// Generated by the system and derived only from other generated
    /// propositions: the system building on its own conclusions.
    SelfReferential { proposition: PropositionId },
    /// Its support passes through itself.
    Circular { proposition: PropositionId },
    /// A general claim whose newest anchored support is older than
    /// [`STALE_AFTER_DAYS`]: a past characteristic treated as permanent.
    Stale {
        proposition: PropositionId,
        newest_support: Timestamp,
    },
}

/// The graph. Small (one person's statements), so every query recomputes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InferenceGraph {
    propositions: BTreeMap<PropositionId, Proposition>,
    inferences: BTreeMap<InferenceId, Inference>,
    /// Pairs that cannot both hold, stored with the smaller id first.
    conflicts: BTreeSet<(PropositionId, PropositionId)>,
}

fn invalid(why: &'static str) -> DomainError {
    DomainError::InvalidInference(why)
}

impl InferenceGraph {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn proposition(&self, id: PropositionId) -> Option<&Proposition> {
        self.propositions.get(&id)
    }

    pub fn propositions(&self) -> impl Iterator<Item = &Proposition> {
        self.propositions.values()
    }

    pub fn inferences(&self) -> impl Iterator<Item = &Inference> {
        self.inferences.values()
    }

    pub fn conflicts(&self) -> impl Iterator<Item = (PropositionId, PropositionId)> + '_ {
        self.conflicts.iter().copied()
    }

    /// Steps that conclude `id`.
    pub fn routes_to(&self, id: PropositionId) -> impl Iterator<Item = &Inference> {
        self.inferences.values().filter(move |i| i.conclusion == id)
    }

    pub fn add_proposition(&mut self, p: Proposition) -> Result<(), DomainError> {
        let chars = p.text.trim().chars().count();
        if chars == 0 {
            return Err(invalid("the statement is empty"));
        }
        if chars > MAX_PROPOSITION_CHARS {
            return Err(invalid("the statement is too long"));
        }
        if p.limits.len() > MAX_LIMITS || p.limits.iter().any(|l| l.trim().is_empty() || l.contains('\n')) {
            return Err(invalid("limits are short single lines"));
        }
        match &p.origin {
            Origin::Recorded { span, .. }
                if span.quote.trim().is_empty() || span.byte_end <= span.byte_start =>
            {
                return Err(invalid("a recorded statement needs its quote"));
            }
            Origin::Generated { by } if by.trim().is_empty() => {
                return Err(invalid("a generated statement names what generated it"));
            }
            _ => {}
        }
        if self.propositions.contains_key(&p.id) {
            return Err(invalid("this statement is already in the graph"));
        }
        self.propositions.insert(p.id, p);
        Ok(())
    }

    pub fn add_inference(&mut self, i: Inference) -> Result<(), DomainError> {
        if i.premises.is_empty() {
            return Err(invalid("a step needs at least one premise"));
        }
        if !self.propositions.contains_key(&i.conclusion) {
            return Err(invalid("the conclusion is not in the graph"));
        }
        let mut seen = BTreeSet::new();
        for p in &i.premises {
            if !self.propositions.contains_key(&p.proposition) {
                return Err(invalid("a premise is not in the graph"));
            }
            if p.proposition == i.conclusion {
                return Err(invalid("a step cannot conclude its own premise"));
            }
            if !seen.insert(p.proposition) {
                return Err(invalid("a premise is listed twice"));
            }
        }
        if let Derivation::Reconstructed { by } = &i.derivation
            && by.trim().is_empty()
        {
            return Err(invalid("a reconstructed step names what reconstructed it"));
        }
        if self.inferences.contains_key(&i.id) {
            return Err(invalid("this step is already in the graph"));
        }
        self.inferences.insert(i.id, i);
        Ok(())
    }

    /// Record that `a` and `b` cannot both hold.
    pub fn add_conflict(&mut self, a: PropositionId, b: PropositionId) -> Result<(), DomainError> {
        if a == b {
            return Err(invalid("a statement cannot conflict with itself"));
        }
        if !self.propositions.contains_key(&a) || !self.propositions.contains_key(&b) {
            return Err(invalid("a conflicting statement is not in the graph"));
        }
        self.conflicts.insert((a.min(b), a.max(b)));
        Ok(())
    }

    /// Change a proposition's review or withdraw it, and return the *other*
    /// propositions that were anchored before and are not any more (belief
    /// revision: what has to be reconsidered).
    pub fn revise(
        &mut self,
        id: PropositionId,
        review: Review,
        retracted: bool,
        basis: &[Authorship],
    ) -> Result<Vec<PropositionId>, DomainError> {
        if !self.propositions.contains_key(&id) {
            return Err(invalid("this statement is not in the graph"));
        }
        let before = self.anchoring(basis);
        if let Some(p) = self.propositions.get_mut(&id) {
            p.review = review;
            p.retracted = retracted;
        }
        let after = self.anchoring(basis);
        Ok(before
            .into_iter()
            .filter(|(pid, a)| *pid != id && a.is_anchored() && !after[pid].is_anchored())
            .map(|(pid, _)| pid)
            .collect())
    }

    /// Withdraw a step (the premises stay).
    pub fn retract_inference(&mut self, id: InferenceId) -> Result<(), DomainError> {
        let i = self
            .inferences
            .get_mut(&id)
            .ok_or_else(|| invalid("this step is not in the graph"))?;
        i.retracted = true;
        Ok(())
    }

    fn is_basis(&self, p: &Proposition, basis: &[Authorship]) -> bool {
        p.usable()
            && p.scope == Scope::Particular
            && matches!(&p.origin, Origin::Recorded { author, .. } if basis.contains(author))
    }

    /// Every proposition's standing relative to `basis` (whose recorded
    /// particular reports count as foundations). Forward reasoning: a
    /// least fixed point over the usable steps.
    pub fn anchoring(&self, basis: &[Authorship]) -> BTreeMap<PropositionId, Anchor> {
        let mut out: BTreeMap<PropositionId, Anchor> = self
            .propositions
            .values()
            .map(|p| {
                let a = if self.is_basis(p, basis) {
                    Anchor::Basis
                } else if p.usable() && p.review == Review::Confirmed {
                    Anchor::Accepted
                } else {
                    Anchor::Unanchored
                };
                (p.id, a)
            })
            .collect();
        // Each pass can only lower a depth or anchor something new; depths
        // are bounded by the number of propositions, so this terminates.
        loop {
            let mut changed = false;
            for i in self.inferences.values().filter(|i| !i.retracted) {
                let Some(conclusion) = self.propositions.get(&i.conclusion) else {
                    continue;
                };
                if !conclusion.usable() {
                    continue;
                }
                let mut depth = 0u32;
                let mut recorded = i.derivation.is_recorded();
                let mut all = true;
                for p in &i.premises {
                    let usable = self
                        .propositions
                        .get(&p.proposition)
                        .is_some_and(Proposition::usable);
                    match out.get(&p.proposition) {
                        Some(Anchor::Basis | Anchor::Accepted) if usable => {}
                        Some(Anchor::Derived {
                            depth: d,
                            recorded_route: r,
                        }) if usable => {
                            depth = depth.max(*d);
                            recorded &= *r;
                        }
                        _ => {
                            all = false;
                            break;
                        }
                    }
                }
                if !all {
                    continue;
                }
                let next = match out[&i.conclusion] {
                    Anchor::Unanchored => Anchor::Derived {
                        depth: depth + 1,
                        recorded_route: recorded,
                    },
                    // The shortest route gives the depth; a recorded route at
                    // any depth makes it the person's own reasoning.
                    Anchor::Derived {
                        depth: d,
                        recorded_route: r,
                    } => Anchor::Derived {
                        depth: d.min(depth + 1),
                        recorded_route: r || recorded,
                    },
                    other => other,
                };
                if next != out[&i.conclusion] {
                    out.insert(i.conclusion, next);
                    changed = true;
                }
            }
            if !changed {
                return out;
            }
        }
    }

    /// Backward reasoning: where support for `id` runs out. Walks every
    /// route back from `id` and returns the unanchored propositions that
    /// have no usable route of their own (or `id` itself when nothing at all
    /// concludes it). Empty when `id` is anchored.
    pub fn gaps(&self, id: PropositionId, basis: &[Authorship]) -> Vec<PropositionId> {
        let anchors = self.anchoring(basis);
        self.gaps_with(id, &anchors)
    }

    fn gaps_with(&self, id: PropositionId, anchors: &BTreeMap<PropositionId, Anchor>) -> Vec<PropositionId> {
        if anchors.get(&id).is_none_or(|a| a.is_anchored()) {
            return Vec::new();
        }
        let mut gaps = BTreeSet::new();
        let mut seen = BTreeSet::new();
        let mut stack = vec![id];
        while let Some(p) = stack.pop() {
            if !seen.insert(p) {
                continue;
            }
            let routes: Vec<&Inference> = self.routes_to(p).filter(|i| !i.retracted).collect();
            if routes.is_empty() {
                gaps.insert(p);
                continue;
            }
            for i in routes {
                for pr in &i.premises {
                    if !anchors.get(&pr.proposition).is_some_and(|a| a.is_anchored()) {
                        stack.push(pr.proposition);
                    }
                }
            }
        }
        gaps.into_iter().collect()
    }

    /// The basis (and accepted) propositions an anchored `id` ultimately
    /// rests on, through any anchored route (for tracing a conclusion to its
    /// evidence).
    pub fn foundations(&self, id: PropositionId, basis: &[Authorship]) -> Vec<PropositionId> {
        let anchors = self.anchoring(basis);
        self.foundations_with(id, &anchors)
    }

    fn foundations_with(
        &self,
        id: PropositionId,
        anchors: &BTreeMap<PropositionId, Anchor>,
    ) -> Vec<PropositionId> {
        let mut out = BTreeSet::new();
        let mut seen = BTreeSet::new();
        let mut stack = vec![id];
        while let Some(p) = stack.pop() {
            if !seen.insert(p) {
                continue;
            }
            match anchors.get(&p) {
                Some(Anchor::Basis | Anchor::Accepted) => {
                    out.insert(p);
                }
                Some(Anchor::Derived { .. }) => {
                    for i in self.routes_to(p).filter(|i| !i.retracted) {
                        if i.premises
                            .iter()
                            .all(|pr| anchors.get(&pr.proposition).is_some_and(|a| a.is_anchored()))
                        {
                            stack.extend(i.premises.iter().map(|pr| pr.proposition));
                        }
                    }
                }
                _ => {}
            }
        }
        out.into_iter().collect()
    }

    /// Does `id`'s support pass through `id`?
    fn is_circular(&self, id: PropositionId) -> bool {
        let mut seen = BTreeSet::new();
        let mut stack: Vec<PropositionId> = self
            .routes_to(id)
            .filter(|i| !i.retracted)
            .flat_map(|i| i.premises.iter().map(|p| p.proposition))
            .collect();
        while let Some(p) = stack.pop() {
            if p == id {
                return true;
            }
            if seen.insert(p) {
                stack.extend(
                    self.routes_to(p)
                        .filter(|i| !i.retracted)
                        .flat_map(|i| i.premises.iter().map(|pr| pr.proposition)),
                );
            }
        }
        false
    }

    /// Run every structural check. Findings are ordered by proposition, then
    /// step, so the output is deterministic.
    pub fn verify(&self, basis: &[Authorship], now: Timestamp) -> Vec<Finding> {
        let anchors = self.anchoring(basis);
        let anchored = |id: &PropositionId| anchors.get(id).is_some_and(|a| a.is_anchored());
        let mut findings = Vec::new();

        for p in self.propositions.values().filter(|p| p.usable()) {
            let a = anchors[&p.id];
            match a {
                Anchor::Unanchored => {
                    // A particular report by a non-basis author (a friend's
                    // words) is simply not a foundation; say nothing.
                    let routes: Vec<&Inference> = self.routes_to(p.id).filter(|i| !i.retracted).collect();
                    let is_plain_report =
                        routes.is_empty() && !p.origin.is_generated() && p.scope == Scope::Particular;
                    if !is_plain_report {
                        findings.push(Finding::Unanchored {
                            proposition: p.id,
                            gaps: self.gaps_with(p.id, &anchors),
                        });
                    }
                    if p.origin.is_generated()
                        && !routes.is_empty()
                        && routes.iter().all(|i| {
                            i.premises.iter().all(|pr| {
                                self.propositions
                                    .get(&pr.proposition)
                                    .is_some_and(|q| q.origin.is_generated())
                            })
                        })
                    {
                        findings.push(Finding::SelfReferential { proposition: p.id });
                    }
                    if self.is_circular(p.id) {
                        findings.push(Finding::Circular { proposition: p.id });
                    }
                }
                Anchor::Derived {
                    recorded_route: false,
                    ..
                } if !p.origin.is_generated() => {
                    // A person's own conclusion, reached here only by routes
                    // the system reconstructed.
                    findings.push(Finding::OnlyReconstructed { proposition: p.id });
                }
                _ => {}
            }
            if a.is_anchored() && p.scope.is_general() {
                let newest = self
                    .foundations_with(p.id, &anchors)
                    .iter()
                    .filter_map(|f| self.propositions.get(f))
                    .map(|f| f.as_of)
                    .max_by_key(Timestamp::unix_ms);
                if let Some(newest) = newest
                    && newest.local_date().days_until(now.local_date()) > STALE_AFTER_DAYS
                {
                    findings.push(Finding::Stale {
                        proposition: p.id,
                        newest_support: newest,
                    });
                }
            }
            for (x, y) in &self.conflicts {
                let other = if *x == p.id {
                    *y
                } else if *y == p.id {
                    *x
                } else {
                    continue;
                };
                if anchored(&other) {
                    findings.push(Finding::Contested {
                        proposition: p.id,
                        by: other,
                    });
                }
            }
        }

        for i in self.inferences.values().filter(|i| !i.retracted) {
            let Some(conclusion) = self.propositions.get(&i.conclusion) else {
                continue;
            };
            if !conclusion.usable() {
                continue;
            }
            for pr in i.premises.iter().filter(|pr| !pr.explicit) {
                if !anchored(&pr.proposition) {
                    findings.push(Finding::RestsOnAssumption {
                        inference: i.id,
                        assumption: pr.proposition,
                    });
                }
            }
            let required = match (i.kind, conclusion.scope) {
                (InferenceKind::Generalisation | InferenceKind::Causal, scope) if scope.is_general() => {
                    MIN_SITUATIONS_FOR_GENERAL
                }
                (InferenceKind::Causal, Scope::Some) => MIN_SITUATIONS_FOR_CAUSAL,
                _ => 0,
            };
            if required > 0 {
                let mut occurrences = BTreeSet::new();
                let mut situations = BTreeSet::new();
                for pr in &i.premises {
                    // Only observed reports are occurrences; an accepted norm is not.
                    for f in self.foundations_with(pr.proposition, &anchors) {
                        if anchors.get(&f) != Some(&Anchor::Basis) {
                            continue;
                        }
                        if let Some(fp) = self.propositions.get(&f) {
                            occurrences.insert(fp.occurrence());
                            situations.insert(fp.as_of.local_date());
                        }
                    }
                }
                if situations.len() < required {
                    findings.push(Finding::Overgeneralised {
                        inference: i.id,
                        situations: situations.len(),
                        occurrences: occurrences.len(),
                        scope: conclusion.scope,
                    });
                }
            }
        }
        findings
    }
}

/// What the verifier says about an approved memory (ADR 0019 phase 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryCheck {
    /// The owner said it is usually or always true, but the entries behind
    /// it show it on fewer than [`MIN_SITUATIONS_FOR_GENERAL`] days.
    Overgeneralised { days: usize, scope: Scope },
    /// Usually or always true, but the newest entry behind it is older than
    /// [`STALE_AFTER_DAYS`].
    Stale { days: i64 },
}

/// Who produced a memory's wording, as the graph names it.
const MEMORY_WORDING: &str = "memory extractor, approved by the user";

/// Check an approved memory against its own evidence: each quote is a
/// recorded particular report by the user, the statement a generated
/// proposition with the scope the owner chose, derived from all the quotes
/// by one reconstructed step. The owner's approval of the wording is not
/// counted as evidence of how often it is true. No scope, no check.
pub fn check_memory(claim: &crate::memory::Claim, now: Timestamp) -> Vec<MemoryCheck> {
    let Some(scope) = claim.scope else {
        return Vec::new();
    };
    let pid = |n: usize| PropositionId::from_uuid(uuid::Uuid::from_u128(n as u128 + 1));
    let clip = |t: &str| t.chars().take(MAX_PROPOSITION_CHARS).collect::<String>();
    let mut g = InferenceGraph::new();
    let mut premises = Vec::new();
    for (i, span) in claim.evidence.iter().enumerate() {
        let id = pid(i + 1);
        let added = g.add_proposition(Proposition {
            id,
            text: clip(&span.quote),
            origin: Origin::Recorded {
                span: span.clone(),
                author: Authorship::User,
            },
            as_of: span.written_at,
            scope: Scope::Particular,
            review: Review::Unreviewed,
            retracted: false,
            limits: Vec::new(),
        });
        if added.is_ok() {
            premises.push(Premise {
                proposition: id,
                explicit: true,
            });
        }
    }
    let statement = pid(0);
    let newest = claim
        .evidence
        .iter()
        .map(|e| e.written_at)
        .max_by_key(Timestamp::unix_ms)
        .unwrap_or(claim.as_of);
    if premises.is_empty()
        || g.add_proposition(Proposition {
            id: statement,
            text: clip(&claim.statement),
            origin: Origin::Generated {
                by: MEMORY_WORDING.into(),
            },
            as_of: newest,
            scope,
            review: Review::Unreviewed,
            retracted: false,
            limits: Vec::new(),
        })
        .is_err()
        || g.add_inference(Inference {
            id: InferenceId::from_uuid(uuid::Uuid::from_u128(1)),
            premises,
            conclusion: statement,
            kind: if scope.is_general() {
                InferenceKind::Generalisation
            } else {
                InferenceKind::Interpretation
            },
            derivation: Derivation::Reconstructed {
                by: MEMORY_WORDING.into(),
            },
            retracted: false,
        })
        .is_err()
    {
        return Vec::new();
    }
    g.verify(&[Authorship::User], now)
        .into_iter()
        .filter_map(|f| match f {
            Finding::Overgeneralised {
                situations, scope, ..
            } => Some(MemoryCheck::Overgeneralised {
                days: situations,
                scope,
            }),
            Finding::Stale { newest_support, .. } => Some(MemoryCheck::Stale {
                days: newest_support.local_date().days_until(now.local_date()),
            }),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;
    use crate::ids::SegmentId;

    const USER: &[Authorship] = &[Authorship::User];
    const DAY_MS: i64 = 86_400_000;

    fn pid(n: u128) -> PropositionId {
        PropositionId::from_uuid(Uuid::from_u128(n))
    }

    fn iid(n: u128) -> InferenceId {
        InferenceId::from_uuid(Uuid::from_u128(1000 + n))
    }

    fn day(n: i64) -> Timestamp {
        Timestamp::new(1_790_000_000_000 + n * DAY_MS, 60).unwrap()
    }

    fn span(source: u128, quote: &str, at: Timestamp) -> EvidenceSpan {
        EvidenceSpan {
            source_id: SourceId::from_uuid(Uuid::from_u128(source)),
            segment_id: SegmentId::from_uuid(Uuid::from_u128(source + 500)),
            byte_start: 0,
            byte_end: quote.len(),
            quote: quote.to_owned(),
            written_at: at,
        }
    }

    /// A report the user wrote, in its own source (entry), on `d`.
    fn report(g: &mut InferenceGraph, n: u128, source: u128, text: &str, scope: Scope, d: i64) {
        g.add_proposition(Proposition {
            id: pid(n),
            text: text.into(),
            origin: Origin::Recorded {
                span: span(source, text, day(d)),
                author: Authorship::User,
            },
            as_of: day(d),
            scope,
            review: Review::Unreviewed,
            retracted: false,
            limits: vec![],
        })
        .unwrap();
    }

    fn generated(g: &mut InferenceGraph, n: u128, text: &str, scope: Scope, d: i64) {
        g.add_proposition(Proposition {
            id: pid(n),
            text: text.into(),
            origin: Origin::Generated {
                by: "qwen3.5-4b/reconstruct-v1".into(),
            },
            as_of: day(d),
            scope,
            review: Review::Unreviewed,
            retracted: false,
            limits: vec![],
        })
        .unwrap();
    }

    fn step(
        g: &mut InferenceGraph,
        n: u128,
        premises: &[(u128, bool)],
        conclusion: u128,
        kind: InferenceKind,
    ) {
        g.add_inference(Inference {
            id: iid(n),
            premises: premises
                .iter()
                .map(|&(p, explicit)| Premise {
                    proposition: pid(p),
                    explicit,
                })
                .collect(),
            conclusion: pid(conclusion),
            kind,
            derivation: Derivation::Reconstructed {
                by: "qwen3.5-4b/reconstruct-v1".into(),
            },
            retracted: false,
        })
        .unwrap();
    }

    /// "Nobody respects me", with one possible reconstruction: two meetings
    /// where the user was interrupted (both in one entry), read as
    /// disrespect through an assumed norm, generalised to everyone.
    fn nobody_respects_me() -> InferenceGraph {
        let mut g = InferenceGraph::new();
        report(
            &mut g,
            1,
            1,
            "Marc talked over me twice in the Monday meeting.",
            Scope::Particular,
            0,
        );
        report(
            &mut g,
            2,
            1,
            "Nobody asked for my view on the roadmap.",
            Scope::Particular,
            0,
        );
        generated(
            &mut g,
            3,
            "Being interrupted means not being respected.",
            Scope::All,
            0,
        );
        generated(
            &mut g,
            4,
            "Colleagues at the meeting did not respect the user.",
            Scope::Some,
            0,
        );
        report(&mut g, 5, 2, "Nobody respects me.", Scope::All, 1);
        step(
            &mut g,
            1,
            &[(1, true), (2, true), (3, false)],
            4,
            InferenceKind::Interpretation,
        );
        step(&mut g, 2, &[(4, true)], 5, InferenceKind::Generalisation);
        g
    }

    #[test]
    fn an_unstated_norm_leaves_the_chain_unanchored_and_says_where() {
        let g = nobody_respects_me();
        let a = g.anchoring(USER);
        assert_eq!(a[&pid(1)], Anchor::Basis);
        assert_eq!(
            a[&pid(5)],
            Anchor::Unanchored,
            "a user's general statement is not a foundation"
        );
        assert_eq!(
            g.gaps(pid(5), USER),
            vec![pid(3)],
            "support runs out at the assumed norm"
        );
        let f = g.verify(USER, day(2));
        assert!(f.contains(&Finding::RestsOnAssumption {
            inference: iid(1),
            assumption: pid(3)
        }));
        assert!(f.contains(&Finding::Unanchored {
            proposition: pid(5),
            gaps: vec![pid(3)]
        }));
    }

    #[test]
    fn confirming_the_norm_anchors_the_chain_but_one_situation_is_still_overgeneralised() {
        let mut g = nobody_respects_me();
        // The user confirms the norm as theirs: accepted, not observed.
        let lost = g.revise(pid(3), Review::Confirmed, false, USER).unwrap();
        assert!(lost.is_empty());
        let a = g.anchoring(USER);
        assert_eq!(a[&pid(3)], Anchor::Accepted);
        assert_eq!(
            a[&pid(5)],
            Anchor::Derived {
                depth: 2,
                recorded_route: false
            }
        );
        let f = g.verify(USER, day(2));
        assert!(f.contains(&Finding::Overgeneralised {
            inference: iid(2),
            situations: 1,
            occurrences: 2,
            scope: Scope::All
        }));
        assert!(
            f.contains(&Finding::OnlyReconstructed { proposition: pid(5) }),
            "the route is the system's reconstruction, not the user's recorded reasoning"
        );
        assert!(!f.iter().any(|x| matches!(x, Finding::RestsOnAssumption { .. })));
    }

    #[test]
    fn identical_words_on_different_days_are_different_occurrences() {
        let mut g = InferenceGraph::new();
        for (n, d) in [(1, 0), (2, 7), (3, 14)] {
            report(&mut g, n, n, "Marc talked over me.", Scope::Particular, d);
        }
        report(&mut g, 4, 9, "Marc always talks over me.", Scope::All, 15);
        step(
            &mut g,
            1,
            &[(1, true), (2, true), (3, true)],
            4,
            InferenceKind::Generalisation,
        );
        let f = g.verify(USER, day(16));
        assert!(
            !f.iter().any(|x| matches!(x, Finding::Overgeneralised { .. })),
            "three dated situations: {f:?}"
        );
        assert_eq!(g.foundations(pid(4), USER).len(), 3);
    }

    #[test]
    fn a_counterexample_contests_an_anchored_generalisation() {
        let mut g = InferenceGraph::new();
        for (n, d) in [(1, 0), (2, 7), (3, 14)] {
            report(&mut g, n, n, "Marc talked over me.", Scope::Particular, d);
        }
        report(&mut g, 4, 9, "Marc always talks over me.", Scope::All, 15);
        step(
            &mut g,
            1,
            &[(1, true), (2, true), (3, true)],
            4,
            InferenceKind::Generalisation,
        );
        report(
            &mut g,
            5,
            5,
            "Marc let me finish and asked a follow-up.",
            Scope::Particular,
            10,
        );
        g.add_conflict(pid(4), pid(5)).unwrap();
        let f = g.verify(USER, day(16));
        assert!(f.contains(&Finding::Contested {
            proposition: pid(4),
            by: pid(5)
        }));
    }

    #[test]
    fn an_unsupported_claim_with_a_recorded_counterexample_is_contested() {
        let mut g = InferenceGraph::new();
        generated(
            &mut g,
            1,
            "Thomas is ignoring me on purpose.",
            Scope::Particular,
            0,
        );
        report(
            &mut g,
            2,
            2,
            "Thomas was at the hospital, phone off.",
            Scope::Particular,
            0,
        );
        g.add_conflict(pid(1), pid(2)).unwrap();
        let f = g.verify(USER, day(1));
        assert!(f.contains(&Finding::Contested {
            proposition: pid(1),
            by: pid(2)
        }));
        assert!(
            !f.iter()
                .any(|x| matches!(x, Finding::Contested { proposition, .. } if *proposition == pid(2))),
            "a report is not contested by an unsupported claim"
        );
    }

    #[test]
    fn a_cause_needs_more_than_one_day() {
        let mut g = InferenceGraph::new();
        // Two entries on the same day: one situation.
        report(&mut g, 1, 1, "Headache all afternoon.", Scope::Particular, 0);
        report(
            &mut g,
            2,
            2,
            "Only one glass of water today.",
            Scope::Particular,
            0,
        );
        generated(&mut g, 3, "Dehydration gives me headaches.", Scope::Some, 0);
        step(&mut g, 1, &[(1, true), (2, true)], 3, InferenceKind::Causal);
        assert!(g.verify(USER, day(1)).contains(&Finding::Overgeneralised {
            inference: iid(1),
            situations: 1,
            occurrences: 2,
            scope: Scope::Some
        }));
        // The same pattern on another day: enough for "some".
        report(
            &mut g,
            4,
            4,
            "Headache again, barely drank.",
            Scope::Particular,
            3,
        );
        step(
            &mut g,
            2,
            &[(1, true), (2, true), (4, true)],
            3,
            InferenceKind::Causal,
        );
        g.retract_inference(iid(1)).unwrap();
        assert!(
            !g.verify(USER, day(4))
                .iter()
                .any(|f| matches!(f, Finding::Overgeneralised { .. }))
        );
    }

    #[test]
    fn retracting_a_foundation_withdraws_what_rested_on_it() {
        let mut g = InferenceGraph::new();
        report(&mut g, 1, 1, "Slept four hours.", Scope::Particular, 0);
        generated(&mut g, 2, "Was tired at work on Tuesday.", Scope::Particular, 0);
        generated(
            &mut g,
            3,
            "The bad meeting was caused by tiredness.",
            Scope::Particular,
            0,
        );
        step(&mut g, 1, &[(1, true)], 2, InferenceKind::Causal);
        step(&mut g, 2, &[(2, true)], 3, InferenceKind::Causal);
        assert!(g.anchoring(USER)[&pid(3)].is_anchored());
        let lost = g.revise(pid(1), Review::Rejected, false, USER).unwrap();
        assert_eq!(lost, vec![pid(2), pid(3)]);
        assert_eq!(g.gaps(pid(3), USER), vec![pid(1)]);
    }

    #[test]
    fn the_system_building_on_its_own_conclusions_is_flagged() {
        let mut g = InferenceGraph::new();
        generated(&mut g, 1, "Seems to avoid conflict.", Scope::Some, 0);
        generated(&mut g, 2, "Is a conflict-avoidant person.", Scope::All, 1);
        step(&mut g, 1, &[(1, true)], 2, InferenceKind::Generalisation);
        let f = g.verify(USER, day(2));
        assert!(f.contains(&Finding::SelfReferential { proposition: pid(2) }));
        assert!(!g.anchoring(USER)[&pid(2)].is_anchored());
    }

    #[test]
    fn circular_support_never_anchors() {
        let mut g = InferenceGraph::new();
        generated(&mut g, 1, "A.", Scope::Some, 0);
        generated(&mut g, 2, "B.", Scope::Some, 0);
        step(&mut g, 1, &[(1, true)], 2, InferenceKind::Deduction);
        step(&mut g, 2, &[(2, true)], 1, InferenceKind::Deduction);
        let f = g.verify(USER, day(1));
        assert!(f.contains(&Finding::Circular { proposition: pid(1) }));
        assert!(f.contains(&Finding::Circular { proposition: pid(2) }));
    }

    #[test]
    fn a_recorded_route_is_the_persons_own_reasoning() {
        let mut g = InferenceGraph::new();
        report(
            &mut g,
            1,
            1,
            "Had matcha at 4pm three days running.",
            Scope::Particular,
            0,
        );
        report(
            &mut g,
            2,
            1,
            "So the matcha is why I wake at 4am.",
            Scope::Some,
            0,
        );
        g.add_inference(Inference {
            id: iid(1),
            premises: vec![Premise {
                proposition: pid(1),
                explicit: true,
            }],
            conclusion: pid(2),
            kind: InferenceKind::Causal,
            derivation: Derivation::Recorded(span(1, "So the matcha is why", day(0))),
            retracted: false,
        })
        .unwrap();
        assert_eq!(
            g.anchoring(USER)[&pid(2)],
            Anchor::Derived {
                depth: 1,
                recorded_route: true
            }
        );
        // Their own reasoning, but from one dated report (which summarises
        // three days in one sentence): still one situation for a cause.
        let f = g.verify(USER, day(1));
        assert!(!f.iter().any(|x| matches!(x, Finding::OnlyReconstructed { .. })));
        assert_eq!(
            f,
            vec![Finding::Overgeneralised {
                inference: iid(1),
                situations: 1,
                occurrences: 1,
                scope: Scope::Some
            }]
        );
    }

    #[test]
    fn old_general_claims_are_stale() {
        let mut g = InferenceGraph::new();
        for (n, d) in [(1, 0), (2, 30), (3, 60)] {
            report(&mut g, n, n, "Skipped the run.", Scope::Particular, d);
        }
        generated(&mut g, 4, "Does not enjoy running.", Scope::Most, 60);
        step(
            &mut g,
            1,
            &[(1, true), (2, true), (3, true)],
            4,
            InferenceKind::Generalisation,
        );
        assert!(
            !g.verify(USER, day(100))
                .iter()
                .any(|f| matches!(f, Finding::Stale { .. }))
        );
        assert!(g.verify(USER, day(60 + 400)).contains(&Finding::Stale {
            proposition: pid(4),
            newest_support: day(60)
        }));
    }

    #[test]
    fn other_peoples_reports_are_not_foundations_unless_chosen() {
        let mut g = InferenceGraph::new();
        g.add_proposition(Proposition {
            id: pid(1),
            text: "Léa said I seemed distant.".into(),
            origin: Origin::Recorded {
                span: span(1, "Léa said I seemed distant.", day(0)),
                author: Authorship::ThirdParty,
            },
            as_of: day(0),
            scope: Scope::Particular,
            review: Review::Unreviewed,
            retracted: false,
            limits: vec!["Léa's impression, one evening".into()],
        })
        .unwrap();
        assert_eq!(g.anchoring(USER)[&pid(1)], Anchor::Unanchored);
        assert!(
            g.verify(USER, day(1)).is_empty(),
            "a plain report is not a problem"
        );
        assert_eq!(
            g.anchoring(&[Authorship::User, Authorship::ThirdParty])[&pid(1)],
            Anchor::Basis
        );
    }

    #[test]
    fn malformed_changes_are_refused() {
        let mut g = nobody_respects_me();
        let dup = g.proposition(pid(1)).unwrap().clone();
        assert!(g.add_proposition(dup).is_err());
        let mut empty = g.proposition(pid(4)).unwrap().clone();
        empty.id = pid(99);
        empty.text = "  ".into();
        assert!(g.add_proposition(empty).is_err());
        let self_step = Inference {
            id: iid(9),
            premises: vec![Premise {
                proposition: pid(5),
                explicit: true,
            }],
            conclusion: pid(5),
            kind: InferenceKind::Deduction,
            derivation: Derivation::Reconstructed { by: "x".into() },
            retracted: false,
        };
        assert!(g.add_inference(self_step).is_err());
        assert!(g.add_conflict(pid(1), pid(1)).is_err());
        assert!(g.add_conflict(pid(1), pid(42)).is_err());
    }

    #[test]
    fn codes_round_trip() {
        for s in Scope::ALL {
            assert_eq!(s.code().parse::<Scope>(), Ok(s));
        }
        for k in InferenceKind::ALL {
            assert_eq!(k.code().parse::<InferenceKind>(), Ok(k));
        }
        for r in [Review::Unreviewed, Review::Confirmed, Review::Rejected] {
            assert_eq!(r.code().parse::<Review>(), Ok(r));
        }
    }

    fn claim(scope: Option<Scope>, days: &[i64]) -> crate::memory::Claim {
        crate::memory::Claim {
            id: crate::ids::ClaimId::from_uuid(Uuid::from_u128(77)),
            kind: crate::memory::MemoryKind::Preference,
            statement: "Can't stand crowded, noisy restaurants.".into(),
            as_of: day(days[0]),
            approved_at: day(days[days.len() - 1]),
            evidence: days
                .iter()
                .enumerate()
                .map(|(i, d)| span(i as u128 + 1, "the place was packed, a bit annoying", day(*d)))
                .collect(),
            superseded_by: None,
            needs_review: false,
            scope,
        }
    }

    #[test]
    fn a_memory_said_to_be_always_true_needs_three_days_of_entries() {
        assert!(
            check_memory(&claim(None, &[0]), day(1)).is_empty(),
            "no scope, no check"
        );
        assert!(check_memory(&claim(Some(Scope::Particular), &[0]), day(1)).is_empty());
        assert!(check_memory(&claim(Some(Scope::Some), &[0]), day(1)).is_empty());
        assert_eq!(
            check_memory(&claim(Some(Scope::All), &[0]), day(1)),
            vec![MemoryCheck::Overgeneralised {
                days: 1,
                scope: Scope::All
            }]
        );
        // Two quotes from the same day are one situation.
        assert_eq!(
            check_memory(&claim(Some(Scope::Most), &[0, 0, 5]), day(6)),
            vec![MemoryCheck::Overgeneralised {
                days: 2,
                scope: Scope::Most
            }]
        );
        assert!(check_memory(&claim(Some(Scope::Most), &[0, 5, 9]), day(10)).is_empty());
    }

    #[test]
    fn an_old_habit_is_stale() {
        assert_eq!(
            check_memory(&claim(Some(Scope::Most), &[0, 5, 9]), day(9 + 400)),
            vec![MemoryCheck::Stale { days: 400 }]
        );
    }
}
