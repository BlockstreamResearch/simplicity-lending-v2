use simplex::Rejection::{Assertion, Unwrap};
use simplex::elements::{TestContext, UnitMode};

use lending_contracts_v2::lender_principal_vault::{
    LenderPrincipalVaultStorage, LenderPrincipalVaultStorageTuple,
};

use crate::support::case::DispatchCase;
use crate::vault::samples::{distinct, each_field_changed, fresh, saturated};

use super::case::{self, Case};

/// The program accepts the SDK's storage after the transition, and rejects it with any field
/// changed.
#[track_caller]
fn assert_transition_matches_sdk(context: &TestContext<UnitMode>, case: Case) {
    assert!(case.sdk_accepts());

    case.accepts(context);

    for other in each_field_changed(&LenderPrincipalVaultStorage::from(case.expected_storage())) {
        case.clone()
            .expect_storage(other)
            .rejects(context, Assertion);
    }
}

/// The SDK fails on the transition, and the program rejects it on the overflow.
#[track_caller]
fn assert_transition_overflows(context: &TestContext<UnitMode>, case: Case) {
    assert!(!case.sdk_accepts());

    case.rejects(context, Unwrap);
}

#[simplex::unit]
fn rejects_unknown_function(context: TestContext<UnitMode>) {
    case::getters(&distinct())
        .unknown_function()
        .rejects(&context, Assertion);
}

// 0. storage_hash
#[simplex::unit]
fn storage_hash_matches_sdk(context: TestContext<UnitMode>) {
    for storage in [fresh(), distinct(), saturated()] {
        let mut other = storage.storage_hash();
        other[0] ^= 1;

        case::storage_hash_reference(&storage).accepts(&context);
        case::storage_hash_reference(&storage)
            .expect_hash(other)
            .rejects(&context, Assertion);
    }
}

#[simplex::unit]
fn storage_hash_covers_every_field(context: TestContext<UnitMode>) {
    let storage = distinct();

    for other in each_field_changed(&storage) {
        case::storage_hash_reference(&storage)
            .with_storage(other)
            .rejects(&context, Assertion);
    }
}

// 1. assert_storage_with_current
/// The SDK's storage slots give the script the program checks the claimed storage against.
#[simplex::unit]
fn current_storage_matches_sdk_slots(context: TestContext<UnitMode>) {
    for storage in [fresh(), distinct(), saturated()] {
        case::current_storage(&storage).accepts(&context);

        for other in each_field_changed(&storage) {
            case::current_storage(&storage)
                .with_storage(other)
                .rejects(&context, Assertion);
        }
    }
}

// 2. getters
#[simplex::unit]
fn getters_return_their_fields(context: TestContext<UnitMode>) {
    case::getters(&distinct()).accepts(&context);
}

// 3. with_supply
#[simplex::unit]
fn with_supply_matches_sdk(context: TestContext<UnitMode>) {
    for (storage, amount_to_supply, fee_to_supply, finalize) in [
        (fresh(), 1_000, 100, false),
        (fresh(), 1_000, 0, true),
        // The flag follows `finalize`, whatever it was
        (distinct(), 5, 3, false),
        (distinct(), 0, 0, true),
        // The totals reach the top of u64
        (
            LenderPrincipalVaultStorage {
                supplied_amount: u64::MAX - 1,
                supplied_fee: u64::MAX - 1,
                ..distinct()
            },
            1,
            1,
            false,
        ),
    ] {
        assert_transition_matches_sdk(
            &context,
            case::with_supply_reference(&storage, amount_to_supply, fee_to_supply, finalize),
        );
    }
}

#[simplex::unit]
fn with_supply_rejects_overflow(context: TestContext<UnitMode>) {
    let storage = LenderPrincipalVaultStorageTuple::from(&LenderPrincipalVaultStorage {
        supplied_amount: u64::MAX,
        supplied_fee: u64::MAX,
        ..fresh()
    });

    assert_transition_overflows(&context, case::with_supply(storage, 1, 0, false));
    assert_transition_overflows(&context, case::with_supply(storage, 0, 1, false));
}

// 4. with_lender_withdrawal
#[simplex::unit]
fn with_lender_withdrawal_matches_sdk(context: TestContext<UnitMode>) {
    for (storage, amount_to_withdraw, finalize) in [
        (fresh(), 0, false),
        (distinct(), 7, false),
        (distinct(), 7, true),
        (
            LenderPrincipalVaultStorage {
                withdrawn_amount: u64::MAX - 1,
                ..fresh()
            },
            1,
            true,
        ),
    ] {
        assert_transition_matches_sdk(
            &context,
            case::with_lender_withdrawal_reference(&storage, amount_to_withdraw, finalize),
        );
    }
}

#[simplex::unit]
fn with_lender_withdrawal_rejects_overflow(context: TestContext<UnitMode>) {
    let storage = LenderPrincipalVaultStorageTuple::from(&LenderPrincipalVaultStorage {
        withdrawn_amount: u64::MAX,
        ..fresh()
    });

    assert_transition_overflows(&context, case::with_lender_withdrawal(storage, 1, true));
}

// 5. with_protocol_fee_withdrawal
#[simplex::unit]
fn with_protocol_fee_withdrawal_matches_sdk(context: TestContext<UnitMode>) {
    for (storage, protocol_fee_to_withdraw) in [
        (fresh(), 0),
        // Keeps the vault finalized
        (distinct(), 9),
        (
            LenderPrincipalVaultStorage {
                withdrawn_protocol_fee: u64::MAX - 1,
                ..fresh()
            },
            1,
        ),
    ] {
        assert_transition_matches_sdk(
            &context,
            case::with_protocol_fee_withdrawal_reference(&storage, protocol_fee_to_withdraw),
        );
    }
}

#[simplex::unit]
fn with_protocol_fee_withdrawal_rejects_overflow(context: TestContext<UnitMode>) {
    let storage = LenderPrincipalVaultStorageTuple::from(&LenderPrincipalVaultStorage {
        withdrawn_protocol_fee: u64::MAX,
        ..fresh()
    });

    assert_transition_overflows(&context, case::with_protocol_fee_withdrawal(storage, 1));
}
