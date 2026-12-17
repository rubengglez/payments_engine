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


## Architecture

Let's follow a hexagonal architecture for this exercise. 

We need to get the transactions from a CSV file, but we could get transactions from another mean: a HTTP request, gRPC endpoint, from S3 or other systems. Due to that, how to get the data should come from an `in` port. A `TransactionCollection` trait is built for this.

Regarding the output, we should also have `out` port. This is part of the presentation layer. The output could be sent to stdio or another system. To maintain the presentation out of the business rules, a `Output` trait needs to be built. (TODO: bad name, change me).

The `main.rs` file will be the orchestrator. It instances each port's implementation and calls `processTransactions`.

The `application` folder contains the business use cases: `depositMoney`, `withdrawMoney`, `disputeTransaction`, `resolveDispute` and `chargebackDispute`.

In the `domain` folder is composed by the different ports and the entities and value objects. The entities are `Account`, `Transaction` and `Dispute`. It seems that we don't need a `Client` entity since we don't need to store anything different than the `ClientId`.

Using the newtype design pattern, we need to define `ClientId`, `TransactionId` and `Money`, which should be saved as `amount_in_cents: usize` to avoid problems with decimals.
 