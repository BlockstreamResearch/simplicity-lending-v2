# Simplicity Lending V2

A peer-to-peer lending protocol for Liquid written in SimplicityHL and integrated with a price oracle.

## High-level mechanics

Users create borrower and lender offers with the parameters they consider fair for current market conditions. Any user can accept a pending offer and become a party to it; the offer then becomes active.

- **Borrower** repays the debt by paying the principal plus the interest accrued over time. Repayments can be partial.
- **Lender** can liquidate the borrower if the debt is not repaid before the offer term expires, and can withdraw repaid principal from the vault at any time.
- **Third-party liquidation**: if the collateral price falls so that the offer becomes undercollateralized (checked against price-oracle UTXOs), anyone can repay the full debt in exchange for all of the borrower's collateral.
- **Protocol fee**: a fixed share of the interest paid to lenders, on repayments and third-party liquidations alike; the protocol harvester withdraws it from the vaults.

## Repository structure

- **crates/contracts** — SimplicityHL contracts and their Rust bindings:
  - `LendingAccount` — user account that creates borrower and lender offers.
  - `LendingOffer` — the offer itself: acceptance, cancellation, repayments, liquidations.
  - `LenderPrincipalVault` — holds repaid principal for the lender and the protocol fee.
  - `ScriptAuth` / `AssetAuth` — helper contracts that lock UTXOs to a script or an asset.

See [crates/contracts/README.md](crates/contracts/README.md) for build and test instructions.
