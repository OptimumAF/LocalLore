use locallore_eval::{local_lane::dialogue, Status};
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args == ["--help"] {
        println!("{}", dialogue::USAGE);
        return ExitCode::SUCCESS;
    }
    match dialogue::cli(&args) {
        Ok(report) => {
            let failed = report
                .cases
                .iter()
                .filter(|case| case.status == Status::Failed)
                .count();
            println!(
                "{} stories={} failed={} completed={} quality_accepted=false",
                report.lane,
                report.cases.len(),
                failed,
                report.completed
            );
            ExitCode::from(u8::from(failed > 0 || !report.completed))
        }
        Err(error) => {
            eprintln!(
                "Dialogue model evaluation failed: {error}\n{}",
                dialogue::USAGE
            );
            ExitCode::from(2)
        }
    }
}
