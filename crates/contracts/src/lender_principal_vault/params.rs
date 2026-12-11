use simplex::simplicityhl::elements::AssetId;

use crate::artifacts::contracts::vault::lender_principal_vault::derived_lender_principal_vault::LenderPrincipalVaultArguments;
use crate::lender_principal_vault::LenderPrincipalVaultError;
use crate::utils::rate::RATE_SCALE;

/// The parameters every vault of a protocol deployment shares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LenderPrincipalVaultParameters {
    pub principal_asset_id: AssetId,
    pub protocol_harvester_asset_id: AssetId,
    pub protocol_fee_rate: u64,
    pub min_vault_balance: u64,
}

impl LenderPrincipalVaultParameters {
    /// Checks what the contract leaves to the deployment: a protocol fee rate above 100% takes
    /// more than the interest, so the protocol fee eats into the lender's principal, and the vault
    /// fails once the fee exceeds all that was supplied.
    ///
    /// # Errors
    /// Returns [`LenderPrincipalVaultError::ProtocolFeeRateAboveScale`] if the protocol fee rate
    /// is above [`RATE_SCALE`].
    pub fn check(&self) -> Result<(), LenderPrincipalVaultError> {
        if self.protocol_fee_rate > RATE_SCALE {
            return Err(LenderPrincipalVaultError::ProtocolFeeRateAboveScale {
                value: self.protocol_fee_rate,
                max: RATE_SCALE,
            });
        }

        Ok(())
    }

    #[must_use]
    pub fn build_arguments(&self) -> LenderPrincipalVaultArguments {
        LenderPrincipalVaultArguments {
            principal_asset_id: self.principal_asset_id.to_byte_array(),
            protocol_harvester_asset_id: self.protocol_harvester_asset_id.to_byte_array(),
            protocol_fee_rate: self.protocol_fee_rate,
            min_vault_balance: self.min_vault_balance,
        }
    }
}
