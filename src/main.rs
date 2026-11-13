use xylarblox::{core::App, json, platform};
fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let result = run(&args);
    if let Err(e) = result {
        eprintln!("XylarBlox: {e}");
        std::process::exit(1);
    }
}
fn run(args: &[String]) -> xylarblox::Result<()> {
    if args.iter().any(|s| s == "--help" || s == "-h") {
        println!(
            "XylarBlox {}\n\nUsage: xylarblox [--diagnostics | --validate-flags FILE | --benchmark FILE | --runtime-check | --client-check | --runtime-inventory]\n\nEnvironment: XYLARBLOX_DATA_DIR overrides application storage.\nUse cargo run --release for the native desktop application.",
            env!("CARGO_PKG_VERSION")
        );
        return Ok(());
    }
    if args.first().is_some_and(|s| s == "--runtime-check") {
        println!(
            "{}",
            xylarblox::runtime::releases::latest()?.value().stringify()
        );
        return Ok(());
    }
    if args.first().is_some_and(|s| s == "--client-check") {
        let target = xylarblox::client::Target::current().unwrap_or(xylarblox::client::Target::Mac);
        println!("{}", xylarblox::client::latest(target)?.value().stringify());
        return Ok(());
    }
    if args.first().is_some_and(|s| s == "--runtime-inventory") {
        let dir = platform::data_dir();
        let status = if cfg!(target_os = "linux") {
            xylarblox::runtime::managed::inventory(&dir)
        } else {
            xylarblox::client::status(&dir)
        };
        println!("{}", status.stringify());
        return Ok(());
    }
    if args.first().is_some_and(|s| s == "--diagnostics") {
        println!(
            "{}",
            xylarblox::diagnostics::report(&platform::data_dir()).stringify()
        );
        return Ok(());
    }
    if args.first().is_some_and(|s| s == "--validate-flags") {
        let p = args.get(1).ok_or("Supply a JSON file")?;
        let s = xylarblox::core::storage::read_limited(std::path::Path::new(p), 1024 * 1024)?;
        xylarblox::fastflags::validate(&json::parse(&s)?)?;
        println!("FastFlags validated against XylarBlox's conservative subset.");
        return Ok(());
    }
    if args.first().is_some_and(|s| s == "--benchmark") {
        let p = args.get(1).ok_or("Supply a frame-time CSV")?;
        let s = xylarblox::core::storage::read_limited(std::path::Path::new(p), 16 * 1024 * 1024)?;
        let data = xylarblox::performance::benchmark::parse_csv(&s)?;
        println!(
            "{}",
            xylarblox::performance::benchmark::stats(&data)?
                .value()
                .stringify()
        );
        return Ok(());
    }
    if !args.is_empty() {
        return Err("Unknown argument. Use --help.".into());
    }
    let dir = platform::data_dir();
    let _lock = xylarblox::core::storage::lock_directory(&dir)?;
    let app = App::new(dir)?;
    #[cfg(feature = "desktop")]
    {
        xylarblox::ui::run(app)
    }
    #[cfg(not(feature = "desktop"))]
    {
        let _ = app;
        Err("Built without desktop support. Rebuild with default features.".into())
    }
}
