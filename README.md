# Payments Engine Rust Coding Test

We'd like you to implement a simple toy payments engine that reads a series of transactions from a CSV, updates client accounts, handles disputes and chargebacks, and then outputs the state of clients accounts as a CSV.

### Assumptions

The following assumptions were given by the exercise statement. I added more assumptions for the sake of simplicity.

- The client has a single asset account. All transactions are to and from this single asset account;
- There are multiple clients. Transactions reference clients. If a client doesn't exist create a new record;
    > The new client will have a new account with zero money amount and not locked.
- Clients are represented by u16 integers. No names, addresses, or complex client profile
info;
- > Don't use any currency, treat amount as a generic currency.

## Approach

This little exercise will be implemented using in-memory stores. With maintainability in mind, I decided to avoid mixing infrastructure layer (databases connections, I/O) with the business rules provided by the document. That is why I proposed a hexagonal architecture. If we want, we could extend this payments engine using different databases or different ways of exporting the data without modifying the domain invariants.

### Architecture: Hexagonal architecture

Let's follow a hexagonal architecture for this exercise. 

We need to get the transactions from a CSV file, but we could get transactions from another mean: a HTTP request, gRPC endpoint, from S3 or other systems. Due to that, how to get the data should come from an `in` port. A `TransactionCollection` trait is built for this.

Regarding the output, we should also have `out` port. This is part of the presentation layer. The output could be sent to stdio or another system. To maintain the presentation out of the business rules, a `AccountWriter` trait needs to be built.

The `main.rs` file will be the orchestrator. It instances each port's implementation and calls `processTransactions`.

The `application` folder contains the business use cases: `depositMoney`, `withdrawMoney`, `disputeTransaction`, `resolveDispute` and `chargebackDispute`.

In the `domain` folder is composed by the different ports and the entities and value objects. The entities are `Account`, `Transaction` and `Dispute`. It seems that we don't need a `Client` entity since we don't need to store anything different than the `ClientId`.

Using the newtype design pattern, we need to define `ClientId`, `TransactionId` and `Money`, which should be saved as `amount_in_cents: usize` to avoid problems with decimals.

### Dealing with Money value object

Modeling `Money` with float is problematic. Aritmetic operations with float types are prone to errors. From the beginning, I knew that I had to have a `Money` value object which was in charge of dealing with this complexity. I asked Claude code to provide me a good money value object, taking into account that we need 4 decimals. But, due to this is a recurring problem, I went to crates.io and found `rust_decimal` crate that provides what I need.

#### Why PositiveAmount value object

This object is to validate that any amount that appears in a transaction row in the csv file is positive. So, the use cases that accepts an amount knows that the amount is positive using the type system. This is an domain invariant.

### Error handler

When a transaction row can't be processed for some reason (for example, when a resolve command arrives and the tx isn't under dispute), the system prints into the standard error mechanism an error message. This is something to improve following a similar approach: new trait to define a behaviour, implementation under `infrastructure/ports/output/` and logic there to report the wrong transaction. Out of the scope for this exercise.

### Known limitation: storage errors are treated as skipped rows

`process_transactions` reports every error returned by a use case as `warning: skipped transaction` on stderr, then moves on to the next row. That includes `TransactionError::Repository`, which means a repository failed, not that the row broke a business rule.

The in-memory repositories never fail, so this doesn't happen today. With a real database behind the ports, it would. For example, if `AccountRepository::find` returned an error because the database was down:

- the row would be logged as skipped, as if it were invalid;
- later rows would be processed against state that may be incomplete;
- the program would print partial balances and exit with status 0, so the caller couldn't tell the run had failed.

`ProcessError::Repository` already exists, but it only covers the final `accounts.all()` call.

**Fix:** in `process_transactions`, match `TransactionError::Repository(e)` and return `Err(ProcessError::Repository(e))` to stop the run. Keep the skip-and-warn path for business rejections only (unknown transaction, insufficient funds, locked account, and so on).

### Testing

There are some component tests under the  `tests` folder. The aim is to test the whole payments engine.

For unit tests, I tested only one use case (deposit_money.rs) for the sake of brevity.


### Promts for AI

I provide a full detailed explanation of the design to claude, then I was adjusting it because it did things wrongly.

First prompt: 

> 

Things I asked to AI: 

 - For Money object: 
    > Make a Money struct which will be a value object. It might be i64 and should deal with 4 decimals. Be aware that aritmetics with float are prone to error. Also, the Money must be formatted as the following:  If the value to show is 0.0000, we should show 0.0. If the value is 2.000, we should how 2.0. If the value is 2.0200, we should show 2.02. This means, right zeros that doesn't add any meaning should be removed.

    Since I was not happy with the result, I asked for a simplification. But then, I came accross with rust_decimal crate.

    > Use rust_decimal crate. Implement the Money value object with that new dependency.




