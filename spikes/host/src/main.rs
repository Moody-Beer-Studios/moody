//! Throwaway: can Moody host a plug-in in a helper process? See README.md.

mod bench;
mod demo;
mod helper;
mod ports;
mod remote;
mod shm;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rest = args.get(1..).unwrap_or(&[]);
    match args.first().map(String::as_str) {
        Some("helper") => helper::run(),
        Some("hop") => bench::hop(&bench::Opts::parse(rest)),
        Some("check") => bench::check(&bench::Opts::parse(rest)),
        Some("crash") => bench::crash(&bench::Opts::parse(rest)),
        Some("demo") => demo::run(&demo::Opts::parse(rest)),
        Some("mem") => bench::mem(&bench::Opts::parse(rest)),
        Some("info") => bench::info(&bench::Opts::parse(rest)),
        _ => eprintln!("usage: moody-host-spike hop|check|crash BUNDLE [--block 64,128] [--secs 10] [--instances N]"),
    }
}
