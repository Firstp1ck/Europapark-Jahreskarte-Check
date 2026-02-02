//! Binary entry point: load config, init logging, run the availability loop.

use europapark_jahreskarte_check::{Config, checker, run};

#[tokio::main]
async fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let config = match Config::load() {
        Ok(c) => c,
        Err(e) => {
            log::error!("Configuration error: {e}");
            std::process::exit(1);
        }
    };

    let client = match checker::build_client() {
        Ok(c) => c,
        Err(e) => {
            log::error!("Failed to build HTTP client: {e}");
            std::process::exit(1);
        }
    };

    run(&config, client).await;
}
