mod agent;
mod chat;
mod domain;
mod git;
mod layout;
mod process;
mod store;
mod terminal;
mod ui;
mod workspace;

#[cfg(test)]
mod tests;

fn main() -> anyhow::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if let [flag, provider, event] = args.as_slice()
        && flag == "--agent-hook"
    {
        return agent::hooks::entry(provider, event);
    }
    ui::run(store::orbit_home()?);
    Ok(())
}
