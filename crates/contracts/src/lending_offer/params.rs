use simplex::simplicityhl::elements::AssetId;

use crate::artifacts::contracts::offer::lending_offer::derived_lending_offer::LendingOfferArguments;
use crate::artifacts::contracts::vault::lender_principal_vault::LenderPrincipalVaultProgram;
use crate::asset_auth::AssetAuth;
use crate::lender_principal_vault::LenderPrincipalVaultParameters;
use crate::lending_offer::LendingOfferError;
use crate::script_auth::ScriptAuth;
use crate::utils::rate::RATE_SCALE;

/// The parameters every offer of a protocol deployment shares.
///
/// The principal asset, the protocol harvester and the protocol fee rate come from
/// `vault_parameters`, so the offer and its vault always agree on them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LendingOfferParameters {
    pub vault_parameters: LenderPrincipalVaultParameters,
    pub collateral_asset_id: AssetId,
    pub tick_utxo_asset_id: AssetId,
    pub verifier_utxo_asset_id: AssetId,
    pub price_feed_id: u32,
    pub liquidation_collateral_fee_rate: u64,
}

impl LendingOfferParameters {
    /// Checks the rates the contracts leave to the deployment. A protocol fee rate above 100%
    /// takes more than the interest, eating into the lender's principal, and a liquidation
    /// collateral fee rate above 100% takes more than the collateral, so no undercollateralized
    /// offer can be liquidated.
    ///
    /// # Errors
    /// Returns [`LendingOfferError::RateAboveScale`] if a rate is above [`RATE_SCALE`].
    pub fn check(&self) -> Result<(), LendingOfferError> {
        let rates = [
            ("protocol fee rate", self.vault_parameters.protocol_fee_rate),
            (
                "liquidation collateral fee rate",
                self.liquidation_collateral_fee_rate,
            ),
        ];

        for (rate, value) in rates {
            if value > RATE_SCALE {
                return Err(LendingOfferError::RateAboveScale {
                    rate,
                    value,
                    max: RATE_SCALE,
                });
            }
        }

        Ok(())
    }

    #[must_use]
    pub fn principal_asset_id(&self) -> AssetId {
        self.vault_parameters.principal_asset_id
    }

    #[must_use]
    pub fn protocol_harvester_asset_id(&self) -> AssetId {
        self.vault_parameters.protocol_harvester_asset_id
    }

    /// The tapleaf hash of the vault program with `vault_parameters`.
    #[must_use]
    pub fn vault_tapleaf_hash(&self) -> [u8; 32] {
        LenderPrincipalVaultProgram::new(self.vault_parameters.build_arguments()).get_tapleaf_hash()
    }

    #[must_use]
    pub fn build_arguments(&self) -> LendingOfferArguments {
        LendingOfferArguments {
            collateral_asset_id: self.collateral_asset_id.to_byte_array(),
            principal_asset_id: self.principal_asset_id().to_byte_array(),
            tick_utxo_asset_id: self.tick_utxo_asset_id.to_byte_array(),
            verifier_utxo_asset_id: self.verifier_utxo_asset_id.to_byte_array(),
            price_feed_id: self.price_feed_id,
            script_auth_tapleaf_hash: ScriptAuth::tapleaf_hash(),
            asset_auth_tapleaf_hash: AssetAuth::tapleaf_hash(),
            lender_principal_vault_tapleaf_hash: self.vault_tapleaf_hash(),
            liquidation_collateral_fee_rate: self.liquidation_collateral_fee_rate,
            protocol_harvester_asset_id: self.protocol_harvester_asset_id().to_byte_array(),
            protocol_fee_rate: self.vault_parameters.protocol_fee_rate,
        }
    }
}
