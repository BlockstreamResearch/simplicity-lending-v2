use simplex::program::Program;
use simplex::provider::SimplicityNetwork;
use simplex::simplicityhl::WitnessValues;
use simplex::simplicityhl::elements::{OutPoint, Script, Txid};
use simplex::transaction::{FinalTransaction, PartialInput, PartialOutput, ProgramInput, UTXO};

const AMOUNT: u64 = 1_000;

/// A transaction whose only input spends a UTXO locked by `program`.
///
/// The template transaction of the fuzz scenarios: unit programs do not look at it, it only gives
/// them an environment to run in.
pub fn spend(
    program: &Program,
    witness: impl Into<WitnessValues>,
    network: SimplicityNetwork,
) -> FinalTransaction {
    let asset = network.policy_asset();
    let utxo = UTXO::explicit(
        OutPoint::new(Txid::from_byte_array([0xf0; 32]), 0),
        program.get_script_pubkey(&network),
        AMOUNT,
        asset,
    );

    let mut ft = FinalTransaction::new();
    ft.add_program_input(
        PartialInput::new(utxo),
        ProgramInput::new(Box::new(program.clone()), witness),
        None,
    );
    ft.add_output(PartialOutput::new(Script::from(vec![0x51]), AMOUNT, asset));

    ft
}
