use simplex::Rejection::Assertion;
use simplex::elements::{TestContext, UnitMode};

use lending_contracts_v2::utils::rate::RATE_SCALE;

use crate::support::case::DispatchCase;

use super::case;

#[simplex::unit]
fn rejects_unknown_function(context: TestContext<UnitMode>) {
    case::rate_scale(RATE_SCALE)
        .unknown_function()
        .rejects(&context, Assertion);
}

// 0. apply_rate
#[simplex::unit]
fn apply_rate_matches_sdk(context: TestContext<UnitMode>) {
    for (amount, rate) in [
        // Nothing to take
        (0, 30_000),
        (1_000, 0),
        // The whole amount
        (1_000, RATE_SCALE),
        // Rounds down
        (1, RATE_SCALE - 1),
        (10, 15_000),
        (99_999, 1),
        // The product overflows u64, the result does not
        (u64::MAX, RATE_SCALE),
        (u64::MAX, 1),
    ] {
        let case = case::apply_rate_reference(amount, rate);

        assert!(case.sdk_accepts());

        case.accepts(&context);
        case.off_by_one().rejects(&context, Assertion);
    }
}

/// The result does not fit u64 at a rate above 100%.
#[simplex::unit]
fn apply_rate_rejects_overflow(context: TestContext<UnitMode>) {
    for (amount, rate) in [(u64::MAX, RATE_SCALE + 1), (u64::MAX, u64::MAX)] {
        let case = case::apply_rate(amount, rate, u64::MAX);

        assert!(!case.sdk_accepts());

        case.rejects(&context, Assertion);
    }
}

// 1. rate_scale
#[simplex::unit]
fn rate_scale_is_one_hundred_percent(context: TestContext<UnitMode>) {
    case::rate_scale(RATE_SCALE).accepts(&context);
    case::rate_scale(RATE_SCALE - 1).rejects(&context, Assertion);
}
