use simplex::Rejection::Assertion;
use simplex::elements::{TestContext, UnitMode};

use lending_contracts_v2::artifacts::tests::offer::oracle::OracleProgram;
use lending_contracts_v2::artifacts::tests::offer::oracle::derived_oracle::{
    OracleArguments, OracleWitness,
};
use lending_contracts_v2::lending_offer::price_scale;

use crate::support::case::DispatchCase;

/// The functions of the test program.
#[derive(Clone, Copy)]
enum Function {
    MaxPriceDecimals = 0,
    PriceScale = 1,
}

const FUNCTIONS: u8 = 2;

#[derive(Clone, Debug)]
struct Case {
    witness: OracleWitness,
}

impl Case {
    fn new(function: Function) -> Self {
        Self {
            witness: OracleWitness {
                function_index: function as u8,
                decimals: 0,
                expected_decimals: 0,
                expected_scale: 0,
            },
        }
    }

    /// The same case under an index that selects no function.
    fn unknown_function(mut self) -> Self {
        self.witness.function_index = FUNCTIONS;
        self
    }
}

impl DispatchCase for Case {
    type Program = OracleProgram;

    /// A clone of one program per thread, which shares its compilation.
    fn program(&self) -> OracleProgram {
        thread_local! {
            static PROGRAM: OracleProgram = OracleProgram::new(OracleArguments::default());
        }

        PROGRAM.with(Clone::clone)
    }

    fn witness(&self) -> OracleWitness {
        self.witness.clone()
    }
}

// 0. max_price_decimals
fn max_price_decimals(expected_decimals: u32) -> Case {
    let mut case = Case::new(Function::MaxPriceDecimals);
    case.witness.expected_decimals = expected_decimals;

    case
}

/// The most decimals the SDK quotes a price with.
fn sdk_max_price_decimals() -> u32 {
    (0..)
        .take_while(|decimals| price_scale(*decimals).is_ok())
        .last()
        .expect("the SDK quotes a price without decimals")
}

// 1. price_scale
fn price_scale_case(decimals: u32, expected_scale: u64) -> Case {
    let mut case = Case::new(Function::PriceScale);
    case.witness.decimals = decimals;
    case.witness.expected_scale = expected_scale;

    case
}

#[simplex::unit]
fn rejects_unknown_function(context: TestContext<UnitMode>) {
    price_scale_case(0, 1)
        .unknown_function()
        .rejects(&context, Assertion);
}

// 0. max_price_decimals
#[simplex::unit]
fn max_price_decimals_matches_sdk(context: TestContext<UnitMode>) {
    let decimals = sdk_max_price_decimals();

    max_price_decimals(decimals).accepts(&context);
    max_price_decimals(decimals + 1).rejects(&context, Assertion);
}

// 1. price_scale
/// Every number of decimals the contract takes, which covers each combination of the bits of
/// `decimals`.
#[simplex::unit]
fn price_scale_matches_sdk(context: TestContext<UnitMode>) {
    for decimals in 0..=sdk_max_price_decimals() {
        let scale = price_scale(decimals).expect("the SDK quotes the price");

        price_scale_case(decimals, scale).accepts(&context);
        price_scale_case(decimals, scale + 1).rejects(&context, Assertion);
    }
}

#[simplex::unit]
fn price_scale_gives_power_of_ten(context: TestContext<UnitMode>) {
    for (decimals, scale) in [(0, 1), (8, 100_000_000), (19, 10_000_000_000_000_000_000)] {
        price_scale_case(decimals, scale).accepts(&context);
    }
}

/// `10^decimals` above 19 decimals does not fit u64.
#[simplex::unit]
fn price_scale_rejects_too_many_decimals(context: TestContext<UnitMode>) {
    for decimals in [sdk_max_price_decimals() + 1, 31, 32, u32::MAX] {
        assert!(price_scale(decimals).is_err());

        price_scale_case(decimals, 0).rejects(&context, Assertion);
    }
}
