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



