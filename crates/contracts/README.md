# Simplicity Lending Contracts V2

SimplicityHL contracts and covenant logic for the Simplicity Lending V2 protocol.

## Installation

To use the `contracts` crate, the [`simplex`](https://github.com/BlockstreamResearch/smplx) development framework must be installed:

```bash
curl -L https://smplx.simplicity-lang.org | bash
simplexup
```

## Setup

To build the contracts and update artifacts use the following commands:

```bash
cd crates/contracts
simplex install
simplex build
```

## Tests

```bash
simplex test                      # contract tests (spins up a local regtest) and unit tests
simplex test --target contracts   # only contract tests
simplex test --unit               # only unit tests of the contract libraries, no node
simplex test --fuzz               # fuzz tests
simplex test --no-simplex         # plain Rust tests of the SDK
```
