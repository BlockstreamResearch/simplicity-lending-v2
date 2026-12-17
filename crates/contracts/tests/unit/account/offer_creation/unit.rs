use simplex::Rejection::{self, Assertion, Unwrap};
use simplex::elements::{TestContext, UnitMode};

use lending_contracts_v2::lending_offer::{OfferTerms, SECONDS_PER_YEAR};
use lending_contracts_v2::utils::rate::RATE_SCALE;

use crate::support::case::DispatchCase;

use super::case::{self, Case};

const MAX_DURATION: u64 = OfferTerms::MAX_OFFER_DURATION;
const FIVE_PERCENT: u64 = RATE_SCALE / 20;

/// The SDK accepts the case, and so does the program.
#[track_caller]
fn assert_accepts(context: &TestContext<UnitMode>, case: Case) {
    assert!(case.sdk_accepts());

    case.accepts(context);
}

/// The SDK rejects the case, and the program rejects it for `reason`.
#[track_caller]
fn assert_rejects(context: &TestContext<UnitMode>, case: Case, reason: Rejection) {
    assert!(!case.sdk_accepts());

    case.rejects(context, reason);
}

#[simplex::unit]
fn rejects_unknown_function(context: TestContext<UnitMode>) {
    case::max_offer_duration_reference()
        .unknown_function()
        .rejects(&context, Assertion);
}

// 0. max_offer_duration
#[simplex::unit]
fn max_offer_duration_matches_sdk(context: TestContext<UnitMode>) {
    let case = case::max_offer_duration_reference();
    let expected_amount = case.expected_amount();

    case.accepts(&context);

    for other in [expected_amount + 1, expected_amount - 1] {
        case.clone()
            .expect_amount(other)
            .rejects(&context, Assertion);
    }
}

// 1. assert_serviceable_terms
#[simplex::unit]
fn serviceable_terms_accepts(context: TestContext<UnitMode>) {
    for (principal_amount, offer_duration, interest_rate) in [
        (1_000_000, SECONDS_PER_YEAR / 12, FIVE_PERCENT),
        // The longest duration
        (1_000_000, MAX_DURATION, FIVE_PERCENT),
        // No interest: no duration, no rate or no principal. The debt over the term is at most
        // the top of u64.
        (u64::MAX, 0, FIVE_PERCENT),
        (u64::MAX, MAX_DURATION, 0),
        (0, MAX_DURATION, u64::MAX),
    ] {
        assert_accepts(
            &context,
            case::serviceable_terms(principal_amount, offer_duration, interest_rate),
        );
    }
}

#[simplex::unit]
fn serviceable_terms_rejects_too_long_duration(context: TestContext<UnitMode>) {
    for offer_duration in [MAX_DURATION + 1, u64::MAX] {
        assert_rejects(
            &context,
            case::serviceable_terms(1, offer_duration, 0),
            Assertion,
        );
    }
}

/// The interest over the whole term does not fit in u64.
#[simplex::unit]
fn serviceable_terms_rejects_interest_overflow(context: TestContext<UnitMode>) {
    assert_rejects(
        &context,
        case::serviceable_terms(u64::MAX, SECONDS_PER_YEAR, 2 * RATE_SCALE),
        Assertion,
    );
}

/// The interest over the whole term fits in u64, the debt does not.
#[simplex::unit]
fn serviceable_terms_rejects_debt_overflow(context: TestContext<UnitMode>) {
    for (principal_amount, offer_duration, interest_rate) in [
        (u64::MAX - 10, SECONDS_PER_YEAR, FIVE_PERCENT),
        (u64::MAX, MAX_DURATION, 1),
    ] {
        assert_rejects(
            &context,
            case::serviceable_terms(principal_amount, offer_duration, interest_rate),
            Unwrap,
        );
    }
}
