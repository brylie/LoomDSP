//! The `kudelma-app` program. Everything it does is in the `kudelma_app` library.

fn main() {
    if let Err(error) = kudelma_app::run() {
        eprintln!("kudelma-app: {error}");
        std::process::exit(1);
    }
}
