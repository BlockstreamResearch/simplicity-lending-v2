use simplex::Rejection;
use simplex::elements::{Elements, TestContext, UnitMode};
use simplex::fuzz::FuzzProgramTrait;
use simplex::program::ProgramSchema;

/// The witness of the program a case runs on.
pub type WitnessOf<C> = <<C as DispatchCase>::Program as ProgramSchema>::Witness;

/// One call of a test program: the program, holding whatever storage the call reads, and the
/// witness that selects the function and carries its arguments and expected result.
pub trait DispatchCase: Clone + 'static {
    type Program: FuzzProgramTrait<Elements>;

    fn program(&self) -> Self::Program;

    fn witness(&self) -> WitnessOf<Self>;

    #[track_caller]
    fn accepts(&self, context: &TestContext<UnitMode>) {
        context.accepts(self.program(), self.witness());
    }

    #[track_caller]
    fn rejects(&self, context: &TestContext<UnitMode>, reason: Rejection) {
        context.rejects_with(self.program(), self.witness(), reason);
    }
}
