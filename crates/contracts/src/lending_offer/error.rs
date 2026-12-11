#[derive(thiserror::Error, Debug, Clone, Copy, PartialEq, Eq)]
pub enum LendingOfferError {
    #[error("The offer accounting does not fit in u64")]
    AccountingOverflow,

    #[error("The time {now} is before the interest start time {start}")]
    TimeBeforeInterestStart { now: u64, start: u64 },

    #[error("A price with {decimals} decimals has no scale that fits in u64")]
    PriceDecimalsTooLarge { decimals: u32 },

    #[error("The {term} of the offer must be above 0")]
    ZeroTerm { term: &'static str },

    #[error("The offer duration {duration} is above the maximum {max}")]
    OfferDurationTooLong { duration: u64, max: u64 },

    #[error("The debt over the whole offer term does not fit in u64")]
    FullTermDebtOverflow,

    #[error("A partial repayment of {amount} must be above 0 and below the debt of {current_debt}")]
    RepaymentOutOfRange { amount: u64, current_debt: u64 },

    #[error("Unlocking {amount} of the collateral must leave some of the {locked} locked")]
    UnlockOutOfRange { amount: u64, locked: u64 },

    #[error("The {rate} {value} is above 100% ({max})")]
    RateAboveScale {
        rate: &'static str,
        value: u64,
        max: u64,
    },
}
