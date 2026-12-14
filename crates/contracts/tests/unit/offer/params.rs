use simplex::simplicityhl::elements::AssetId;

use lending_contracts_v2::lender_principal_vault::{
    LenderPrincipalVaultError, LenderPrincipalVaultParameters,
};
use lending_contracts_v2::lending_offer::{LendingOfferError, LendingOfferParameters};
use lending_contracts_v2::utils::rate::RATE_SCALE;

fn parameters(
    protocol_fee_rate: u64,
    liquidation_collateral_fee_rate: u64,
) -> LendingOfferParameters {
    LendingOfferParameters {
        vault_parameters: LenderPrincipalVaultParameters {
            principal_asset_id: AssetId::from_byte_array([0x11; 32]),
            protocol_harvester_asset_id: AssetId::from_byte_array([0x22; 32]),
            protocol_fee_rate,
            min_vault_balance: 1,
        },
        collateral_asset_id: AssetId::from_byte_array([0x33; 32]),
        tick_utxo_asset_id: AssetId::from_byte_array([0x44; 32]),
        verifier_utxo_asset_id: AssetId::from_byte_array([0x55; 32]),
        price_feed_id: 1,
        liquidation_collateral_fee_rate,
    }
}

#[test]
fn accepts_rates_up_to_scale() {
    for (protocol_fee_rate, liquidation_collateral_fee_rate) in
        [(0, 0), (10_000, 5_000), (RATE_SCALE, RATE_SCALE)]
    {
        let parameters = parameters(protocol_fee_rate, liquidation_collateral_fee_rate);

        assert_eq!(parameters.check(), Ok(()));
        assert_eq!(parameters.vault_parameters.check(), Ok(()));
    }
}

#[test]
fn rejects_protocol_fee_rate_above_scale() {
    let parameters = parameters(RATE_SCALE + 1, 0);

    assert!(matches!(
        parameters.check(),
        Err(LendingOfferError::RateAboveScale { value, .. }) if value == RATE_SCALE + 1
    ));
    assert!(matches!(
        parameters.vault_parameters.check(),
        Err(LenderPrincipalVaultError::ProtocolFeeRateAboveScale { value, .. })
            if value == RATE_SCALE + 1
    ));
}

#[test]
fn rejects_liquidation_collateral_fee_rate_above_scale() {
    let parameters = parameters(0, RATE_SCALE + 1);

    assert!(matches!(
        parameters.check(),
        Err(LendingOfferError::RateAboveScale { value, .. }) if value == RATE_SCALE + 1
    ));
    assert_eq!(parameters.vault_parameters.check(), Ok(()));
}
