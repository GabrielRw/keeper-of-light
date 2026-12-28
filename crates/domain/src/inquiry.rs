//! Choosing a question worth asking (ADR 0019): expected information gain
//! over competing accounts of the same observations.
//!
//! Given rival hypotheses with prior weights, and candidate questions (or
//! things the user could go and look at) with the probability of each
//! answer under each hypothesis, the most useful question is the one whose
//! answer is expected to reduce uncertainty the most (Lindley 1956; the
//! standard Bayesian experimental design criterion).
//!
//! The numbers come from a model's judgement, so the gain is an estimate:
//! its use here is to *rank* questions and to stay silent when no question
//! is worth the user's attention ([`choose_probe`] returns `None`). Asking is
//! a cost, not a free action: the threshold keeps a conversation from
//! becoming an interrogation.

use crate::DomainError;

/// Below this expected gain (bits) a question is not worth asking.
/// Provisional: to be set from the korzybski-v1 eval and user feedback.
pub const MIN_GAIN_BITS: f64 = 0.25;
/// Below this remaining uncertainty (bits) the hypotheses are settled enough.
pub const SETTLED_BITS: f64 = 0.3;

/// A question (or observation) and the probability of each of its answers
/// under each hypothesis: `likelihoods[answer][hypothesis]`.
#[derive(Debug, Clone, PartialEq)]
pub struct Probe {
    pub question: String,
    pub likelihoods: Vec<Vec<f64>>,
}

/// Shannon entropy in bits of a distribution (zeros ignored).
pub fn entropy(p: &[f64]) -> f64 {
    p.iter().filter(|x| **x > 0.0).map(|x| -x * x.log2()).sum()
}

fn normalised(weights: &[f64]) -> Result<Vec<f64>, DomainError> {
    if weights.is_empty() || weights.iter().any(|w| !w.is_finite() || *w < 0.0) {
        return Err(DomainError::InvalidInference(
            "weights must be finite and not negative",
        ));
    }
    let total: f64 = weights.iter().sum();
    if total <= 0.0 {
        return Err(DomainError::InvalidInference("weights must not all be zero"));
    }
    Ok(weights.iter().map(|w| w / total).collect())
}

/// Check a probe against `n` hypotheses: every column (hypothesis) is a
/// distribution over the answers (normalised here).
fn columns(probe: &Probe, n: usize) -> Result<Vec<Vec<f64>>, DomainError> {
    if probe.likelihoods.len() < 2 || probe.likelihoods.iter().any(|row| row.len() != n) {
        return Err(DomainError::InvalidInference(
            "a question needs two or more answers, each with a probability per hypothesis",
        ));
    }
    let mut cols = Vec::with_capacity(n);
    for h in 0..n {
        let col: Vec<f64> = probe.likelihoods.iter().map(|row| row[h]).collect();
        cols.push(normalised(&col)?);
    }
    Ok(cols)
}

/// Posterior over the hypotheses after `answer`. `None` when the answer is
/// impossible under every hypothesis.
pub fn posterior(priors: &[f64], probe: &Probe, answer: usize) -> Result<Option<Vec<f64>>, DomainError> {
    let prior = normalised(priors)?;
    let cols = columns(probe, prior.len())?;
    if answer >= probe.likelihoods.len() {
        return Err(DomainError::InvalidInference("no such answer"));
    }
    let joint: Vec<f64> = prior.iter().zip(&cols).map(|(p, c)| p * c[answer]).collect();
    let total: f64 = joint.iter().sum();
    Ok((total > 0.0).then(|| joint.iter().map(|j| j / total).collect()))
}

/// Expected reduction of uncertainty (bits) from asking `probe`:
/// H(prior) − Σ_answers P(answer) · H(posterior | answer).
pub fn expected_information_gain(priors: &[f64], probe: &Probe) -> Result<f64, DomainError> {
    let prior = normalised(priors)?;
    let cols = columns(probe, prior.len())?;
    let mut expected_after = 0.0;
    for a in 0..probe.likelihoods.len() {
        let joint: Vec<f64> = prior.iter().zip(&cols).map(|(p, c)| p * c[a]).collect();
        let p_answer: f64 = joint.iter().sum();
        if p_answer > 0.0 {
            let post: Vec<f64> = joint.iter().map(|j| j / p_answer).collect();
            expected_after += p_answer * entropy(&post);
        }
    }
    Ok((entropy(&prior) - expected_after).max(0.0))
}

/// The probe with the highest expected gain, if any reaches `min_bits` and
/// the hypotheses are not already settled. Ties go to the earlier probe.
pub fn choose_probe(
    priors: &[f64],
    probes: &[Probe],
    min_bits: f64,
) -> Result<Option<(usize, f64)>, DomainError> {
    if entropy(&normalised(priors)?) < SETTLED_BITS {
        return Ok(None);
    }
    let mut best: Option<(usize, f64)> = None;
    for (i, p) in probes.iter().enumerate() {
        let g = expected_information_gain(priors, p)?;
        if g >= min_bits && best.is_none_or(|(_, b)| g > b + 1e-12) {
            best = Some((i, g));
        }
    }
    Ok(best)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn probe(rows: &[&[f64]]) -> Probe {
        Probe {
            question: "?".into(),
            likelihoods: rows.iter().map(|r| r.to_vec()).collect(),
        }
    }

    #[test]
    fn a_question_that_separates_the_hypotheses_gains_a_full_bit() {
        let decisive = probe(&[&[1.0, 0.0], &[0.0, 1.0]]);
        let g = expected_information_gain(&[0.5, 0.5], &decisive).unwrap();
        assert!((g - 1.0).abs() < 1e-9);
        let useless = probe(&[&[0.7, 0.7], &[0.3, 0.3]]);
        assert!(expected_information_gain(&[0.5, 0.5], &useless).unwrap() < 1e-9);
    }

    #[test]
    fn the_most_informative_question_is_chosen_and_none_when_settled() {
        // "Nobody respects me": (h0) colleagues disrespect the user,
        // (h1) one meeting went badly, (h2) the user is exhausted and reads
        // neutral events negatively.
        let priors = [0.4, 0.35, 0.25];
        let generic = probe(&[&[0.5, 0.5, 0.5], &[0.5, 0.5, 0.5]]); // "Tell me more?"
        let other_meetings = probe(&[&[0.95, 0.1, 0.4], &[0.05, 0.9, 0.6]]); // "Were other meetings like this?"
        let sleep = probe(&[&[0.4, 0.4, 0.8], &[0.6, 0.6, 0.2]]); // "How have you been sleeping?"
        let (best, gain) = choose_probe(&priors, &[generic, other_meetings.clone(), sleep], MIN_GAIN_BITS)
            .unwrap()
            .unwrap();
        assert_eq!(best, 1);
        assert!(gain > MIN_GAIN_BITS);
        assert_eq!(
            choose_probe(&[0.97, 0.02, 0.01], &[other_meetings], MIN_GAIN_BITS).unwrap(),
            None,
            "settled enough: no question"
        );
    }

    #[test]
    fn posteriors_follow_bayes_rule() {
        let p = probe(&[&[0.8, 0.2], &[0.2, 0.8]]);
        let post = posterior(&[0.5, 0.5], &p, 0).unwrap().unwrap();
        assert!((post[0] - 0.8).abs() < 1e-9);
        let impossible = probe(&[&[0.0, 0.0], &[1.0, 1.0]]);
        assert_eq!(posterior(&[0.5, 0.5], &impossible, 0).unwrap(), None);
    }

    #[test]
    fn malformed_inputs_are_refused() {
        assert!(expected_information_gain(&[], &probe(&[&[1.0], &[0.0]])).is_err());
        assert!(expected_information_gain(&[0.5, 0.5], &probe(&[&[1.0, 0.0]])).is_err());
        assert!(expected_information_gain(&[0.5, f64::NAN], &probe(&[&[1.0, 0.0], &[0.0, 1.0]])).is_err());
        assert!(expected_information_gain(&[0.5, 0.5], &probe(&[&[1.0], &[0.0, 1.0]])).is_err());
    }
}
