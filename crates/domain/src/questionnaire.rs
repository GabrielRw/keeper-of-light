//! The IPIP-50 questionnaire (Goldberg's Big Five factor markers) and its
//! score. The items are public domain: <https://ipip.ori.org/>, wording and
//! key checked against `new_ipip-50-item-scale.htm` on 2026-12-22.
//!
//! The map is drawn from these answers only (ADR 0021). A score is a percent
//! of the maximum, never a percentile: IPIP publishes no norms.

use crate::DomainError;

/// The five factors, in the questionnaire's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Factor {
    Extraversion,
    Agreeableness,
    Conscientiousness,
    Stability,
    Intellect,
}

impl Factor {
    pub const ALL: [Factor; 5] = [
        Factor::Extraversion,
        Factor::Agreeableness,
        Factor::Conscientiousness,
        Factor::Stability,
        Factor::Intellect,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Factor::Extraversion => "extraversion",
            Factor::Agreeableness => "agreeableness",
            Factor::Conscientiousness => "conscientiousness",
            Factor::Stability => "stability",
            Factor::Intellect => "intellect",
        }
    }

    pub fn from_code(code: &str) -> Result<Self, DomainError> {
        Self::ALL
            .into_iter()
            .find(|f| f.code() == code)
            .ok_or_else(|| DomainError::UnknownValue {
                kind: "factor",
                value: code.to_owned(),
            })
    }
}

/// One statement. `reversed`: agreeing with it lowers the score.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Item {
    pub text: &'static str,
    pub factor: Factor,
    pub reversed: bool,
}

const fn item(factor: Factor, key: char, text: &'static str) -> Item {
    Item {
        text,
        factor,
        reversed: key == '-',
    }
}

pub const ITEM_COUNT: usize = 50;
/// Answers go from 1 (very inaccurate) to 5 (very accurate).
pub const MAX_ANSWER: u8 = 5;

use Factor::{Agreeableness as A, Conscientiousness as C, Extraversion as E, Intellect as I, Stability as S};

#[rustfmt::skip]
pub const ITEMS: [Item; ITEM_COUNT] = [
    item(E, '+', "Am the life of the party."),
    item(A, '-', "Feel little concern for others."),
    item(C, '+', "Am always prepared."),
    item(S, '-', "Get stressed out easily."),
    item(I, '+', "Have a rich vocabulary."),
    item(E, '-', "Don't talk a lot."),
    item(A, '+', "Am interested in people."),
    item(C, '-', "Leave my belongings around."),
    item(S, '+', "Am relaxed most of the time."),
    item(I, '-', "Have difficulty understanding abstract ideas."),
    item(E, '+', "Feel comfortable around people."),
    item(A, '-', "Insult people."),
    item(C, '+', "Pay attention to details."),
    item(S, '-', "Worry about things."),
    item(I, '+', "Have a vivid imagination."),
    item(E, '-', "Keep in the background."),
    item(A, '+', "Sympathize with others' feelings."),
    item(C, '-', "Make a mess of things."),
    item(S, '+', "Seldom feel blue."),
    item(I, '-', "Am not interested in abstract ideas."),
    item(E, '+', "Start conversations."),
    item(A, '-', "Am not interested in other people's problems."),
    item(C, '+', "Get chores done right away."),
    item(S, '-', "Am easily disturbed."),
    item(I, '+', "Have excellent ideas."),
    item(E, '-', "Have little to say."),
    item(A, '+', "Have a soft heart."),
    item(C, '-', "Often forget to put things back in their proper place."),
    item(S, '-', "Get upset easily."),
    item(I, '-', "Do not have a good imagination."),
    item(E, '+', "Talk to a lot of different people at parties."),
    item(A, '-', "Am not really interested in others."),
    item(C, '+', "Like order."),
    item(S, '-', "Change my mood a lot."),
    item(I, '+', "Am quick to understand things."),
    item(E, '-', "Don't like to draw attention to myself."),
    item(A, '+', "Take time out for others."),
    item(C, '-', "Shirk my duties."),
    item(S, '-', "Have frequent mood swings."),
    item(I, '+', "Use difficult words."),
    item(E, '+', "Don't mind being the center of attention."),
    item(A, '+', "Feel others' emotions."),
    item(C, '+', "Follow a schedule."),
    item(S, '-', "Get irritated easily."),
    item(I, '+', "Spend time reflecting on things."),
    item(E, '-', "Am quiet around strangers."),
    item(A, '+', "Make people feel at ease."),
    item(C, '+', "Am exacting in my work."),
    item(S, '-', "Often feel blue."),
    item(I, '+', "Am full of ideas."),
];

/// A complete, valid set of answers, in item order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Answers([u8; ITEM_COUNT]);

impl Answers {
    /// Refused unless there are 50 answers, each from 1 to 5.
    pub fn new(answers: &[u8]) -> Result<Self, DomainError> {
        let answers: [u8; ITEM_COUNT] = answers
            .try_into()
            .map_err(|_| DomainError::InvalidAnswers("every statement needs an answer"))?;
        if answers.iter().all(|a| (1..=MAX_ANSWER).contains(a)) {
            Ok(Self(answers))
        } else {
            Err(DomainError::InvalidAnswers("answers go from 1 to 5"))
        }
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.0
    }

    /// Percent of the maximum for one factor: 0 when all ten answers point to
    /// its low end, 100 when all point to its high end.
    pub fn percent(&self, factor: Factor) -> u8 {
        let sum: u32 = ITEMS
            .iter()
            .zip(self.0)
            .filter(|(i, _)| i.factor == factor)
            .map(|(i, a)| u32::from(if i.reversed { MAX_ANSWER + 1 - a } else { a }))
            .sum();
        // Ten items, so the sum goes from 10 to 50; rounded to the nearest percent.
        (((sum - 10) * 100 + 20) / 40) as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_factor_has_ten_items_keyed_as_published() {
        let keyed = |f: Factor| {
            let items: Vec<_> = ITEMS.iter().filter(|i| i.factor == f).collect();
            (items.len(), items.iter().filter(|i| !i.reversed).count())
        };
        assert_eq!(
            Factor::ALL.map(keyed),
            [(10, 5), (10, 6), (10, 6), (10, 2), (10, 7)]
        );
    }

    #[test]
    fn answers_must_be_complete_and_in_range() {
        assert!(Answers::new(&[3; 50]).is_ok());
        assert!(Answers::new(&[3; 49]).is_err());
        let mut a = [3; 50];
        a[7] = 0;
        assert!(Answers::new(&a).is_err());
        a[7] = 6;
        assert!(Answers::new(&a).is_err());
    }

    #[test]
    fn reversed_items_count_the_other_way() {
        for f in Factor::ALL {
            assert_eq!(Answers::new(&[3; 50]).unwrap().percent(f), 50);
            let toward = |high: bool| {
                let a: Vec<u8> = ITEMS
                    .iter()
                    .map(|i| match (i.factor == f, i.reversed != high) {
                        (false, _) => 3,
                        (true, true) => 5,
                        (true, false) => 1,
                    })
                    .collect();
                Answers::new(&a).unwrap()
            };
            assert_eq!(toward(true).percent(f), 100);
            assert_eq!(toward(false).percent(f), 0);
        }
        // Agreeing with everything only shows the keying, not a high score.
        assert_eq!(Answers::new(&[5; 50]).unwrap().percent(Factor::Stability), 20);
    }

    #[test]
    fn codes_round_trip() {
        for f in Factor::ALL {
            assert_eq!(Factor::from_code(f.code()), Ok(f));
        }
        assert!(Factor::from_code("mood").is_err());
    }
}
