# Payments Engine

A toy payments engine. It reads a series of transactions from a CSV file, updates the client accounts, handles disputes and chargebacks, and then writes the state of every client account as CSV.

## Usage

```sh
cargo run -- transactions.csv > accounts.csv
cargo test
```

The input file is the only argument. The accounts are written to stdout. Skipped rows are reported as warnings on stderr.

## Assumptions

Some assumptions come from the exercise statement. I added the others, marked *(my assumption)*, to keep the solution simple.

- The client has a single asset account. All transactions are to and from this account.
- There are multiple clients, and transactions reference them. If a client doesn't exist, a new record is created.
  *(my assumption)* The new client starts with an account that has a zero balance and is not locked.
- Clients are represented by u16 integers. There are no names, addresses or other profile information.
- Transaction IDs are unique.
  *(my assumption)* A deposit or withdrawal that reuses an ID already stored for the same client is rejected and skipped.
- Amounts have up to four decimal places.
  *(my assumption)* A row with more than four decimal places, or with an amount that is zero or negative, is malformed and skipped. Output amounts are written with up to four decimal places.
- *(my assumption)* Amounts have no currency. They are plain numbers.
- *(my assumption)* Only deposits can be disputed. Disputes, resolves and chargebacks that reference a withdrawal are ignored.
- *(my assumption)* Available funds can go negative. If a client deposits money, withdraws it and then disputes the deposit, the full amount still moves from available to held.
- *(my assumption)* A locked account rejects new deposits and withdrawals, so no new money can come in or go out. Disputes, resolves and chargebacks of its old deposits are still processed. They only move money that is already in the account, between available and held, or remove it. A bank must still be able to finish a dispute that started before the account was frozen.
- *(my assumption)* A resolved deposit can be disputed again. A resolve means the claim was closed in the client's favour, but the client or the partner can still open a new claim later, so the deposit goes back to its normal state. A chargeback is different: it is final, so a charged-back deposit can't be disputed again.

## Approach

The engine uses in-memory stores. With maintainability in mind, I kept the infrastructure (storage and I/O) apart from the business rules in the statement. That is why I chose a hexagonal architecture. With it, we can add other databases or other ways to export the data without changing the domain rules.

### Architecture: hexagonal architecture

Today the transactions come from a CSV file, which is an ordered stream of commands. They could also come from other sources: an HTTP request, a gRPC endpoint, S3 or other systems. So reading the data is an input port: the `TransactionCollection` trait.

Writing the result is an output port: the `AccountWriter` trait. Today it writes to stdout, but it could write to another system. This keeps the presentation out of the business rules.

`main.rs` is the orchestrator. It creates the implementation of each port and calls `process_transactions`.

The `application` folder contains one use case, `execute_command`. It loads the client's ledger, applies the command to it, and saves it. The five operations (deposit, withdrawal, dispute, resolve and chargeback) are business rules, so they live in the domain.

The `domain` folder holds the ports, the `ClientLedger` aggregate, the `Account` entity and the value objects. We don't need a `Client` entity, because the only thing we store about a client is its `ClientId`.

### The `ClientLedger` aggregate

#### What it is

A `ClientLedger` holds all the data that one client needs. It contains:

- the client's `Account`: the available funds, the held funds, and whether the account is locked;
- the client's deposits and withdrawals, keyed by transaction ID and stored in a `HashMap`, so a transaction is found in O(1) time;
- the state of each deposit: normal, disputed or charged back. When a dispute is resolved, the deposit goes back to normal.

In Domain-Driven Design, this is called an *aggregate*. An aggregate is a group of objects that we always load, change and save together. All the business rules live inside it.

#### How it works

The application has only one use case, `execute_command`. It always does the same three steps:

1. **Load** the client's ledger from the repository with `get(client, tx)`. If the repository returns `None`, the client is new, and the use case creates a new, empty ledger.
2. **Apply** the command with `ledger.apply(command)`. This is the only way to change a ledger. The ledger checks all the rules. If a rule fails, the ledger doesn't change.
3. **Save** the ledger with `save(ledger)`, but only if the command succeeded.

The `LedgerRepository` port has three methods:

- `get(client, tx)` returns the client's account plus only the entry for `tx`, if it exists. It returns `None` for a new client.
- `save(ledger)` stores the account and its entries together, as one unit of work. In Postgres, this would be one SQL transaction.
- `all()` returns every account, for the output.

### Value objects

`ClientId`, `TxId`, `PositiveAmount` and `Amount` use the newtype pattern, so the compiler stops us from mixing them up. The spec calls the money column `amount`, so the domain uses the same word.

#### The `Amount` value object

Modelling money with floats is a problem, because float arithmetic gives rounding errors. From the start, I knew I needed an `Amount` value object to deal with this. Money is a common problem, so I looked on crates.io and found the `rust_decimal` crate, which gives exact decimal arithmetic.

The `Amount` value object deals with overflow using `checked_*` methods. Overflow should be rare, but the code handles it anyway.

#### The `PositiveAmount` value object

`PositiveAmount` checks that every amount in a transaction row is greater than zero. A deposit or withdrawal command takes a `PositiveAmount`, so the type system guarantees that the amount is positive.

### Errors

Each layer has its own errors, and none of them leaks a library or I/O type into the domain:

- **Domain:** `AmountError` (parsing and positivity), `AccountError` (locked, insufficient funds, overflow) and `ClientLedgerError`, which wraps `AccountError` and adds the dispute and transaction rules.
- **Ports:** `TransactionReadError`, `RepositoryError` and `AccountWriterError`. Each one lives next to its port and carries a message, so adapters turn their own errors (`csv::Error`, `io::Error`, a database error) into it.
- **Application:** `ProcessError` collects all of the above. `execute_command` and `process_transactions` return it.
- **Infrastructure:** `CsvTransactionCollectionError` is returned when the input file can't be opened. `main.rs` reports it and exits with status 1.

`process_transactions` decides what to do with each error:

- **A rejected command** (`ProcessError::Rejected`) **or a malformed row** is turned into a `SkippedRow` and sent to the `SkippedRowReporter` port, and processing continues. The spec says to ignore these as partner-side errors. In `main.rs`, the `StderrSkippedRowReporter` adapter prints each one as `warning: skipped transaction: …` on stderr. The unit tests use a reporter that records the rows, so they can check which rows were skipped and why.
- **A read, storage or write failure** stops the run. `main.rs` prints it and exits with status 1, without printing partial balances. I chose this on purpose: printing wrong balances is worse than printing nothing.

### Efficiency

- **Input is streamed.** The CSV reader returns one row at a time, and each row is processed before the next one is read. The file is never loaded into memory in full.
- **Memory grows with the number of stored transactions.** The in-memory repository keeps every deposit and withdrawal, because a later dispute can refer to any of them. Transaction IDs are u32 values, so in the worst case this means about 4 billion entries. A real service would keep them in a database, which the `LedgerRepository` port allows without changing the domain.
- **Clients are independent.** Each command touches the ledger of one client only. With many concurrent streams, the work could be split by client ID, with each client's commands kept in their original order.

### Trade-offs

#### The repository port is synchronous

`LedgerRepository` uses plain `fn`, not `async fn`. That's the right choice for a CLI that reads one file. Most database crates, such as `sqlx` and `tokio-postgres`, are async. Moving to one of them would mean changing the port, which lives in the domain, and that breaks the goal of swapping infrastructure without touching the domain. This is a good trade-off for now. In a real service, I would make the port async from the start.

#### A ledger loads only the entry its command refers to

Every command refers to exactly one transaction, so `get(client, tx)` loads the client's account plus only the entry for `tx`. That one entry is enough for every rule. For a deposit or withdrawal, if the entry exists, the ID is a duplicate. For a dispute, resolve or chargeback, the entry is the deposit to act on. Loading a client's whole history could mean a lot of rows, so loading one entry keeps each command cheap.

## Testing

The end-to-end tests in the `tests` folder run the whole engine on the CSV files in `tests/fixtures` and compare the output with the expected CSV.

The use case and the error handling are tested in `src/application/process_transactions.rs`, against the in-memory repository and small test doubles for the input, the output, the skipped-row reporter and a failing repository. Each of these tests checks both the final balances and the rows that were skipped.

The business rules are unit tested in `src/domain/client_ledger.rs` and `src/domain/account.rs`. The in-memory repository's partial loading is tested in its own module.

## Use of AI

Before any change, I drew a diagram with paper and pencil (I am an "old man", and using a piece of paper helps me think) to get a clear picture of the parts my solution needed: which part talks to which, and how the data flows. Then I gave Claude a full, detailed explanation of the design. The result was not what I wanted, so I moved a lot of code around until I had the architecture and data flow I wanted.

I wrote several unit tests in `process_transactions.rs` and `client_ledger.rs` myself, and asked the AI to add more cases.

I used AI to generate:

- the code that reads the CSV file (`CsvTransactionCollection`);
- the end-to-end tests in the `tests` folder.

I also used AI to:

- debug and fix bugs in the `Amount` value object. For example, `rust_decimal` rounds a result that is too large instead of failing, so a deposit could be accepted without changing the balance. Now `Amount` reports this as an overflow;
- format the output, so the accounts are written in the expected CSV format;
- improve this README :)
