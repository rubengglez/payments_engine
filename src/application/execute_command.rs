use crate::{
    application::process_transactions::ProcessError,
    domain::{
        client_ledger::ClientLedger, command::Command,
        ports::output::ledger_repository::LedgerRepository,
    },
};

pub fn execute_command(
    ledgers: &mut dyn LedgerRepository,
    command: Command,
) -> Result<(), ProcessError> {
    let client_id = command.client();
    let mut ledger = ledgers
        .get(client_id, command.tx())?
        .unwrap_or_else(|| ClientLedger::new(client_id));
    ledger.apply(command)?;
    ledgers.save(&ledger)?;
    Ok(())
}
