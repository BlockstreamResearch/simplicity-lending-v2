use simplex::Rejection::{self, Assertion, Unwrap};
use simplex::elements::{TestContext, UnitMode};

use lending_contracts_v2::lending_offer::{LendingOfferStorageTuple, SECONDS_PER_YEAR};
use lending_contracts_v2::utils::rate::RATE_SCALE;

use crate::offer::samples::{accepted, distinct, repaid, with_state, with_terms};
use crate::support::case::DispatchCase;

use super::case::{self, Case};

const FIVE_PERCENT: u64 = RATE_SCALE / 20;

/// The program accepts the SDK's value, and rejects another.
#[track_caller]
fn assert_amount_matches_sdk(context: &TestContext<UnitMode>, case: Case) {
    assert!(case.sdk_accepts());

    case.accepts(context);

    let other = case.expected_amount().wrapping_add(1);

    case.expect_amount(other).rejects(context, Assertion);
}

/// The SDK fails on the case, and the program rejects it for `reason`.
#[track_caller]
fn assert_rejects(context: &TestContext<UnitMode>, case: Case, reason: Rejection) {
    assert!(!case.sdk_accepts());

    case.rejects(context, reason);
}

fn acceptance_time() -> u64 {
    accepted().state.offer_acceptance_time
}

fn last_repayment_time() -> u64 {
    repaid().state.last_repayment_time
}

#[simplex::unit]
fn rejects_unknown_function(context: TestContext<UnitMode>) {
    case::seconds_per_year_reference()
        .unknown_function()
        .rejects(&context, Assertion);
}

// 0. seconds_per_year
#[simplex::unit]
fn seconds_per_year_matches_sdk(context: TestContext<UnitMode>) {
    assert_amount_matches_sdk(&context, case::seconds_per_year_reference());
}

// 1. get_accumulated_fees
#[simplex::unit]
fn accumulated_fees_matches_sdk(context: TestContext<UnitMode>) {
    let time = acceptance_time();

    for (remaining_principal, interest_rate, start_time, end_time) in [
        (1_000_000, FIVE_PERCENT, time, time + 12_345),
        // Nothing elapsed, no rate or no principal
        (1_000_000, FIVE_PERCENT, time, time),
        (1_000_000, 0, time, time + SECONDS_PER_YEAR),
        (0, FIVE_PERCENT, time, time + SECONDS_PER_YEAR),
        // Rounds down
        (1, 1, 0, 1),
        // A rate above 100%
        (1_000_000, 3 * RATE_SCALE, time, time + SECONDS_PER_YEAR),
        // Times at the top of u64
        (
            1_000_000,
            FIVE_PERCENT,
            u64::MAX - SECONDS_PER_YEAR,
            u64::MAX,
        ),
    ] {
        assert_amount_matches_sdk(
            &context,
            case::accumulated_fees_reference(
                remaining_principal,
                interest_rate,
                start_time,
                end_time,
            ),
        );
    }
}

/// The interest is the rate of the principal for each whole year, prorated by the second and
/// rounded down.
#[simplex::unit]
fn accumulated_fees_gives_annual_interest(context: TestContext<UnitMode>) {
    for (remaining_principal, interest_rate, elapsed, interest) in [
        (1_000_000, FIVE_PERCENT, SECONDS_PER_YEAR, 50_000),
        (1_000_000, FIVE_PERCENT, SECONDS_PER_YEAR / 2, 25_000),
        (1_000_000, FIVE_PERCENT, 2 * SECONDS_PER_YEAR, 100_000),
        (RATE_SCALE, 1, SECONDS_PER_YEAR, 1),
        (RATE_SCALE, 1, SECONDS_PER_YEAR - 1, 0),
        (u64::MAX, RATE_SCALE, SECONDS_PER_YEAR, u64::MAX),
    ] {
        let case = case::accumulated_fees_reference(
            remaining_principal,
            interest_rate,
            acceptance_time(),
            acceptance_time() + elapsed,
        );

        assert_eq!(case.expected_amount(), interest);

        case.accepts(&context);
    }
}

#[simplex::unit]
fn accumulated_fees_rejects_end_before_start(context: TestContext<UnitMode>) {
    for (start_time, end_time) in [(u64::MAX, 0), (acceptance_time(), acceptance_time() - 1)] {
        assert_rejects(
            &context,
            case::accumulated_fees(1_000_000, FIVE_PERCENT, start_time, end_time),
            Unwrap,
        );
    }
}

#[simplex::unit]
fn accumulated_fees_rejects_overflow(context: TestContext<UnitMode>) {
    for (remaining_principal, interest_rate, end_time) in [
        // Just above u64
        (u64::MAX, RATE_SCALE, SECONDS_PER_YEAR + 1),
        // Far above u128
        (u64::MAX, u64::MAX, u64::MAX),
    ] {
        assert_rejects(
            &context,
            case::accumulated_fees(remaining_principal, interest_rate, 0, end_time),
            Assertion,
        );
    }
}

// 2. interest_start_time
#[simplex::unit]
fn interest_start_time_matches_sdk(context: TestContext<UnitMode>) {
    for storage in [
        // From the acceptance until the first repayment
        accepted(),
        // From the last repayment after it
        repaid(),
        distinct(),
    ] {
        assert_amount_matches_sdk(&context, case::interest_start_time_reference(&storage));
    }
}

// 3. accrued_interest
#[simplex::unit]
fn accrued_interest_matches_sdk(context: TestContext<UnitMode>) {
    for (storage, now) in [
        (accepted(), acceptance_time() + SECONDS_PER_YEAR),
        (repaid(), last_repayment_time() + 12_345),
        // Nothing accrues at the start
        (repaid(), last_repayment_time()),
        // Nor on a repaid principal
        (
            with_state(repaid(), |state| {
                state.already_repaid_principal = repaid().terms.principal_amount;
            }),
            last_repayment_time() + SECONDS_PER_YEAR,
        ),
    ] {
        assert_amount_matches_sdk(&context, case::accrued_interest_reference(&storage, now));
    }
}

#[simplex::unit]
fn accrued_interest_rejects(context: TestContext<UnitMode>) {
    let over_repaid = with_state(repaid(), |state| {
        state.already_repaid_principal = repaid().terms.principal_amount + 1;
    });
    let overflowing = with_terms(accepted(), |terms| {
        terms.principal_amount = u64::MAX;
        terms.interest_rate = 2 * RATE_SCALE;
    });

    for (storage, now, reason) in [
        // Before the interest start time
        (repaid(), last_repayment_time() - 1, Unwrap),
        // More principal repaid than lent
        (over_repaid, last_repayment_time(), Unwrap),
        // The interest does not fit a u64
        (overflowing, acceptance_time() + SECONDS_PER_YEAR, Assertion),
    ] {
        assert_rejects(
            &context,
            case::accrued_interest(LendingOfferStorageTuple::from(&storage), now),
            reason,
        );
    }
}

// 4. interest_due
#[simplex::unit]
fn interest_due_matches_sdk(context: TestContext<UnitMode>) {
    for (storage, now) in [
        (accepted(), acceptance_time() + SECONDS_PER_YEAR),
        // The unpaid interest of the earlier periods counts
        (repaid(), last_repayment_time()),
        (repaid(), last_repayment_time() + SECONDS_PER_YEAR),
        // The unpaid interest at the top of u64
        (
            with_state(repaid(), |state| state.unpaid_interest = u64::MAX),
            last_repayment_time(),
        ),
    ] {
        assert_amount_matches_sdk(&context, case::interest_due_reference(&storage, now));
    }
}

#[simplex::unit]
fn interest_due_rejects(context: TestContext<UnitMode>) {
    let storage = with_state(repaid(), |state| state.unpaid_interest = u64::MAX);

    for (now, reason) in [
        // Before the interest start time
        (last_repayment_time() - 1, Unwrap),
        // The unpaid and the accrued interest overflow u64
        (last_repayment_time() + SECONDS_PER_YEAR, Unwrap),
    ] {
        assert_rejects(
            &context,
            case::interest_due(LendingOfferStorageTuple::from(&storage), now),
            reason,
        );
    }
}

// 5. current_debt
#[simplex::unit]
fn current_debt_matches_sdk(context: TestContext<UnitMode>) {
    let fully_repaid = with_state(repaid(), |state| {
        state.already_repaid_principal = repaid().terms.principal_amount;
    });

    for (storage, interest_due) in [
        (repaid(), 0),
        (repaid(), 5_000),
        // Only the interest is left
        (fully_repaid, u64::MAX),
        // The debt reaches the top of u64
        (repaid(), u64::MAX - repaid().remaining_principal().unwrap()),
    ] {
        assert_amount_matches_sdk(
            &context,
            case::current_debt_reference(&storage, interest_due),
        );
    }
}

#[simplex::unit]
fn current_debt_rejects(context: TestContext<UnitMode>) {
    let over_repaid = with_state(repaid(), |state| {
        state.already_repaid_principal = repaid().terms.principal_amount + 1;
    });

    for (storage, interest_due) in [
        // The debt overflows u64
        (
            repaid(),
            u64::MAX - repaid().remaining_principal().unwrap() + 1,
        ),
        // More principal repaid than lent
        (over_repaid, 0),
    ] {
        assert_rejects(
            &context,
            case::current_debt(LendingOfferStorageTuple::from(&storage), interest_due),
            Unwrap,
        );
    }
}

// 6. debt_at
#[simplex::unit]
fn debt_at_matches_sdk(context: TestContext<UnitMode>) {
    for (storage, now) in [
        (accepted(), acceptance_time() + 30 * 24 * 60 * 60),
        (repaid(), last_repayment_time()),
        (repaid(), last_repayment_time() + SECONDS_PER_YEAR),
    ] {
        let case = case::debt_at_reference(&storage, now);
        let (interest_due, current_debt) = case.expected_debt();

        assert!(case.sdk_accepts());

        case.accepts(&context);

        for (other_interest_due, other_current_debt) in [
            (interest_due + 1, current_debt),
            (interest_due, current_debt + 1),
        ] {
            case.clone()
                .expect_debt(other_interest_due, other_current_debt)
                .rejects(&context, Assertion);
        }
    }
}

#[simplex::unit]
fn debt_at_rejects(context: TestContext<UnitMode>) {
    // The interest due fits, the debt with the principal does not
    let overflowing_debt = with_state(repaid(), |state| {
        state.unpaid_interest = u64::MAX - repaid().remaining_principal().unwrap() + 1;
    });

    for (storage, now) in [
        // Before the interest start time
        (repaid(), last_repayment_time() - 1),
        (overflowing_debt, last_repayment_time()),
    ] {
        assert_rejects(
            &context,
            case::debt_at(LendingOfferStorageTuple::from(&storage), now),
            Unwrap,
        );
    }
}
