use simplex::elements::TestContext;

use lending_contracts_v2::lender_principal_vault::LenderPrincipalVaultStorage;
use lending_contracts_v2::lending_offer::layout::{
    LenderThresholdLiquidationInput, LenderThresholdLiquidationOutput,
};
use lending_contracts_v2::lending_offer::{
    CollateralPrice, LendingOfferWitnessBranch, OfferType, PriceWitness,
};
use lending_contracts_v2::utils::rate::RATE_SCALE;

use crate::lending_offer::fixture::{
    ACCEPTANCE_TIME, ActiveFixture, DAY, DECIMALS, LenderThresholdLiquidation, PRICE,
    PRICE_VALIDITY, Rates, offer_branch,
};
use crate::support::oracle::Oracle;
use crate::support::{chain, expect, tamper};

/// Half a month after the acceptance, within the term.
const LIQUIDATION_TIME: u64 = ACCEPTANCE_TIME + 15 * DAY;
/// One unit of the collateral is worth 0.25 of the principal: the debt, at least half the
/// principal even after the partial repayment of `deploy_with_vault`, is above 80% of the 500_000
/// value of the collateral.
const LOW_PRICE: u64 = 250;

/// The low price, valid at `now`.
fn low_price(oracle: &Oracle, now: u64) -> PriceWitness {
    oracle.price(LOW_PRICE, DECIMALS, now + PRICE_VALIDITY)
}

fn liquidation(
    context: &TestContext,
    fixture: &ActiveFixture,
) -> anyhow::Result<LenderThresholdLiquidation> {
    fixture.lender_threshold_liquidation(
        context,
        low_price(&fixture.oracle, LIQUIDATION_TIME),
        LIQUIDATION_TIME,
    )
}

/// Broadcasts the lender threshold liquidation of `fixture` with `price` and checks what it leaves
/// on the chain: the lender NFT and the offer burned, the fees under the AssetAuth of the protocol
/// harvester, the rest of the collateral and the lender's share of the vault with the lender, and
/// the vault finalized with the protocol fee alone.
fn assert_liquidated(
    context: &TestContext,
    fixture: &ActiveFixture,
    rates: Rates,
    price: PriceWitness,
) -> anyhow::Result<()> {
    let interest_due = fixture.offer.debt_at(LIQUIDATION_TIME)?.interest_due;
    let locked_collateral = fixture.offer.get_storage().locked_collateral()?;
    // What a third-party liquidation takes for the protocol
    let collateral_fee = locked_collateral * rates.liquidation_collateral_fee / RATE_SCALE;
    let protocol_fee = interest_due * rates.protocol_fee / RATE_SCALE;

    let vault_before = fixture
        .vault
        .as_ref()
        .map(|(vault, utxo)| -> anyhow::Result<_> {
            Ok((
                vault.get_storage(),
                utxo.explicit_amount(),
                vault.available_lender_shares()?,
            ))
        })
        .transpose()?;

    let liquidation = fixture.lender_threshold_liquidation(context, price, LIQUIDATION_TIME)?;
    let txid = chain::broadcast(context, &liquidation.tx)?;
    let signer_script = chain::signer_script(context);

    for asset in [fixture.assets.lender_nft, fixture.assets.lending_offer] {
        assert!(
            chain::signer_utxo(context, asset).is_err(),
            "the lender threshold liquidation burns {asset}"
        );
    }
    chain::output_of(context, txid, &signer_script, |utxo| {
        utxo.explicit_asset() == fixture.assets.collateral
            && utxo.explicit_amount() == locked_collateral - collateral_fee
    })?;

    let harvester_script = fixture.offer.harvester_auth().get_script_pubkey();
    let harvested: Vec<_> = context
        .get_default_provider()
        .fetch_scripthash_utxos(&harvester_script)?
        .iter()
        .map(|utxo| (utxo.explicit_asset(), utxo.explicit_amount()))
        .collect();
    let fees: Vec<_> = [
        (fixture.assets.collateral, collateral_fee),
        (fixture.assets.principal, protocol_fee),
    ]
    .into_iter()
    .filter(|&(_, amount)| amount > 0)
    .collect();
    assert_eq!(harvested.len(), fees.len());
    for fee in fees {
        assert!(
            harvested.contains(&fee),
            "the harvester receives {fee:?}, got {harvested:?}"
        );
    }

    let Some((before, balance, shares)) = vault_before else {
        assert!(liquidation.vault.is_none());

        return Ok(());
    };

    chain::output_of(context, txid, &signer_script, |utxo| {
        utxo.explicit_asset() == fixture.assets.principal && utxo.explicit_amount() == shares
    })?;

    let Some(vault) = liquidation.vault else {
        // The lender's share was all the vault held
        assert_eq!(shares, balance);

        return Ok(());
    };
    let vault_utxo = chain::output_of(context, txid, &vault.get_script_pubkey(), |_| true)?;
    assert_eq!(vault_utxo.explicit_amount(), balance - shares);
    assert_eq!(
        vault.get_storage(),
        LenderPrincipalVaultStorage {
            is_finalized: true,
            withdrawn_amount: before.withdrawn_amount + shares,
            ..before
        }
    );

    Ok(())
}

#[simplex::test]
fn unlocks_when_lender_liquidates_below_threshold(context: TestContext) -> anyhow::Result<()> {
    for offer_type in OfferType::ALL {
        let fixture = ActiveFixture::deploy(&context, offer_type)?;
        let price = low_price(&fixture.oracle, LIQUIDATION_TIME);

        assert_liquidated(&context, &fixture, Rates::default(), price)?;
    }

    Ok(())
}

/// The lender also takes its share of what the borrower repaid so far.
#[simplex::test]
fn unlocks_when_lender_liquidates_with_vault(context: TestContext) -> anyhow::Result<()> {
    for offer_type in OfferType::ALL {
        let fixture = ActiveFixture::deploy_with_vault(&context, offer_type, 100_000)?;
        let price = low_price(&fixture.oracle, LIQUIDATION_TIME);

        assert_liquidated(&context, &fixture, Rates::default(), price)?;
    }

    Ok(())
}

/// Without a protocol fee the protocol harvester takes the liquidation fee alone, and the vault
/// closes with the lender's share.
#[simplex::test]
fn unlocks_without_protocol_fee(context: TestContext) -> anyhow::Result<()> {
    let rates = Rates {
        protocol_fee: 0,
        ..Rates::default()
    };
    let fixture = ActiveFixture::deploy_with_rates(&context, OfferType::Borrower, rates)?
        .with_vault(&context, 0)?;
    let price = low_price(&fixture.oracle, LIQUIDATION_TIME);

    assert_liquidated(&context, &fixture, rates, price)
}

/// Without a liquidation fee the lender takes all the collateral.
#[simplex::test]
fn unlocks_without_liquidation_fee(context: TestContext) -> anyhow::Result<()> {
    let rates = Rates {
        liquidation_collateral_fee: 0,
        ..Rates::default()
    };
    let fixture = ActiveFixture::deploy_with_rates(&context, OfferType::Borrower, rates)?;
    let price = low_price(&fixture.oracle, LIQUIDATION_TIME);

    assert_liquidated(&context, &fixture, rates, price)
}

/// The lender liquidates from the price at which the debt reaches the liquidation share of the
/// collateral value down.
#[simplex::test]
fn unlocks_at_highest_liquidatable_price(context: TestContext) -> anyhow::Result<()> {
    let fixture = ActiveFixture::deploy(&context, OfferType::Borrower)?;

    let is_liquidatable = |price| -> anyhow::Result<bool> {
        Ok(fixture.offer.is_liquidatable(
            LIQUIDATION_TIME,
            CollateralPrice::with_decimals(price, DECIMALS)?,
        )?)
    };
    let mut highest = PRICE;
    while !is_liquidatable(highest)? {
        highest -= 1;
    }

    let valid_until = LIQUIDATION_TIME + PRICE_VALIDITY;

    let healthy = fixture.lender_threshold_liquidation(
        &context,
        fixture.oracle.price(highest + 1, DECIMALS, valid_until),
        LIQUIDATION_TIME,
    )?;
    expect::rejects(
        &context,
        &healthy.tx,
        LenderThresholdLiquidation::OFFER_INPUT,
    );

    let price = fixture.oracle.price(highest, DECIMALS, valid_until);
    assert_liquidated(&context, &fixture, Rates::default(), price)
}

// Lender NFT

/// Another NFT than the lender's is burned in its place.
#[simplex::test]
fn rejects_without_lender_nft(context: TestContext) -> anyhow::Result<()> {
    let fixture = ActiveFixture::deploy(&context, OfferType::Borrower)?;
    let other_nft = fixture.assets.harvester;

    let mut liquidation = liquidation(&context, &fixture)?;

    tamper::input_utxo(
        &mut liquidation.tx,
        LenderThresholdLiquidation::input(LenderThresholdLiquidationInput::LenderNft),
        chain::signer_utxo(&context, other_nft)?,
    );
    tamper::output(
        &mut liquidation.tx,
        LenderThresholdLiquidation::output(LenderThresholdLiquidationOutput::LenderNft),
        |output| output.asset = other_nft,
    );

    expect::rejects(
        &context,
        &liquidation.tx,
        LenderThresholdLiquidation::OFFER_INPUT,
    );

    Ok(())
}

// Price and Tick

#[simplex::test]
fn rejects_expired_price(context: TestContext) -> anyhow::Result<()> {
    let fixture = ActiveFixture::deploy(&context, OfferType::Borrower)?;

    let liquidation = fixture.lender_threshold_liquidation(
        &context,
        fixture.oracle.price(LOW_PRICE, DECIMALS, LIQUIDATION_TIME),
        LIQUIDATION_TIME,
    )?;

    expect::rejects(
        &context,
        &liquidation.tx,
        LenderThresholdLiquidation::OFFER_INPUT,
    );

    Ok(())
}

/// The protocol fee is that of an earlier time than the Tick tells, short of the interest accrued
/// since.
#[simplex::test]
fn rejects_fee_of_earlier_time(context: TestContext) -> anyhow::Result<()> {
    let fixture = ActiveFixture::deploy(&context, OfferType::Borrower)?;
    let later = LIQUIDATION_TIME + DAY;
    assert!(
        fixture.offer.lender_threshold_liquidation_fees(later)?
            != fixture
                .offer
                .lender_threshold_liquidation_fees(LIQUIDATION_TIME)?
    );

    let mut liquidation = liquidation(&context, &fixture)?;

    tamper::input_utxo(
        &mut liquidation.tx,
        LenderThresholdLiquidation::input(LenderThresholdLiquidationInput::Tick),
        fixture.oracle.tick(&context, later)?,
    );
    tamper::output(
        &mut liquidation.tx,
        LenderThresholdLiquidation::output(LenderThresholdLiquidationOutput::Tick),
        |output| output.amount = later,
    );

    expect::rejects(
        &context,
        &liquidation.tx,
        LenderThresholdLiquidation::OFFER_INPUT,
    );

    Ok(())
}

// Burns

#[simplex::test]
fn rejects_lender_nft_not_burned(context: TestContext) -> anyhow::Result<()> {
    rejects_output_kept(&context, LenderThresholdLiquidationOutput::LenderNft)
}

#[simplex::test]
fn rejects_offer_not_burned(context: TestContext) -> anyhow::Result<()> {
    rejects_output_kept(&context, LenderThresholdLiquidationOutput::Offer)
}

#[simplex::test]
fn rejects_tick_not_burned(context: TestContext) -> anyhow::Result<()> {
    rejects_output_kept(&context, LenderThresholdLiquidationOutput::Tick)
}

#[simplex::test]
fn rejects_verifier_not_burned(context: TestContext) -> anyhow::Result<()> {
    rejects_output_kept(&context, LenderThresholdLiquidationOutput::Verifier)
}

/// `output` goes to the signer instead of where the liquidation puts it.
fn rejects_output_kept(
    context: &TestContext,
    output: LenderThresholdLiquidationOutput,
) -> anyhow::Result<()> {
    let fixture = ActiveFixture::deploy(context, OfferType::Borrower)?;
    let mut liquidation = liquidation(context, &fixture)?;

    tamper::output(
        &mut liquidation.tx,
        LenderThresholdLiquidation::output(output),
        |output| output.script_pubkey = chain::signer_script(context),
    );

    expect::rejects(
        context,
        &liquidation.tx,
        LenderThresholdLiquidation::OFFER_INPUT,
    );

    Ok(())
}

// Vault

/// The offer has a vault, and the witness claims it has none.
#[simplex::test]
fn rejects_vault_hidden(context: TestContext) -> anyhow::Result<()> {
    rejects_current_vault(&context, |_| None)
}

/// The witness names a vault state other than the one the spent vault holds.
#[simplex::test]
fn rejects_vault_of_other_state(context: TestContext) -> anyhow::Result<()> {
    rejects_current_vault(&context, |vault| {
        Some(LenderPrincipalVaultStorage {
            supplied_fee: vault.supplied_fee + 1,
            ..vault
        })
    })
}

/// The witness names the vault of the offer, but the transaction leaves the vault unspent and
/// pays the lender nothing from it.
#[simplex::test]
fn rejects_vault_not_spent(context: TestContext) -> anyhow::Result<()> {
    let mut fixture = ActiveFixture::deploy_with_vault(&context, OfferType::Borrower, 0)?;
    let current_vault = fixture.current_vault();

    // A liquidation built as if the offer had no vault
    fixture.vault = None;
    let mut liquidation = liquidation(&context, &fixture)?;

    offer_branch(
        &mut liquidation.tx,
        LenderThresholdLiquidation::OFFER_INPUT,
        &fixture.offer,
        LendingOfferWitnessBranch::LenderThresholdLiquidation {
            price: low_price(&fixture.oracle, LIQUIDATION_TIME),
            current_vault,
        },
    );

    expect::rejects(
        &context,
        &liquidation.tx,
        LenderThresholdLiquidation::OFFER_INPUT,
    );

    Ok(())
}

/// A valid liquidation of an offer with a vault, whose offer witness names the vault state
/// `current_vault` picks from the real one.
fn rejects_current_vault(
    context: &TestContext,
    current_vault: impl FnOnce(LenderPrincipalVaultStorage) -> Option<LenderPrincipalVaultStorage>,
) -> anyhow::Result<()> {
    let fixture = ActiveFixture::deploy_with_vault(context, OfferType::Borrower, 0)?;
    let vault = fixture.current_vault().expect("the offer has a vault");

    let mut liquidation = liquidation(context, &fixture)?;

    offer_branch(
        &mut liquidation.tx,
        LenderThresholdLiquidation::OFFER_INPUT,
        &fixture.offer,
        LendingOfferWitnessBranch::LenderThresholdLiquidation {
            price: low_price(&fixture.oracle, LIQUIDATION_TIME),
            current_vault: current_vault(vault),
        },
    );

    expect::rejects(
        context,
        &liquidation.tx,
        LenderThresholdLiquidation::OFFER_INPUT,
    );

    Ok(())
}

// Fees

#[simplex::test]
fn rejects_short_protocol_collateral(context: TestContext) -> anyhow::Result<()> {
    rejects_short_fee(
        &context,
        LenderThresholdLiquidationOutput::ProtocolCollateral,
    )
}

#[simplex::test]
fn rejects_short_protocol_principal(context: TestContext) -> anyhow::Result<()> {
    rejects_short_fee(
        &context,
        LenderThresholdLiquidationOutput::ProtocolPrincipal,
    )
}

#[simplex::test]
fn rejects_protocol_collateral_not_to_harvester(context: TestContext) -> anyhow::Result<()> {
    rejects_output_kept(
        &context,
        LenderThresholdLiquidationOutput::ProtocolCollateral,
    )
}

#[simplex::test]
fn rejects_protocol_principal_not_to_harvester(context: TestContext) -> anyhow::Result<()> {
    rejects_output_kept(
        &context,
        LenderThresholdLiquidationOutput::ProtocolPrincipal,
    )
}

/// The protocol harvester receives 1 less than the fee at `output`.
fn rejects_short_fee(
    context: &TestContext,
    output: LenderThresholdLiquidationOutput,
) -> anyhow::Result<()> {
    let fixture = ActiveFixture::deploy(context, OfferType::Borrower)?;
    let mut liquidation = liquidation(context, &fixture)?;

    tamper::shorten_output(
        &mut liquidation.tx,
        LenderThresholdLiquidation::output(output),
        chain::signer_script(context),
    );

    expect::rejects(
        context,
        &liquidation.tx,
        LenderThresholdLiquidation::OFFER_INPUT,
    );

    Ok(())
}
