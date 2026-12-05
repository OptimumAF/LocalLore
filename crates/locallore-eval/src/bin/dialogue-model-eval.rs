use locallore_eval::{local_lane::dialogue, Status};
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args == ["--help"] {
        println!("{}", dialogue::USAGE);
        return ExitCode::SUCCESS;
    }
    // Debug Windows builds can exhaust the main thread's stack in Host turn preparation.
    let outcome = std::thread::Builder::new()
        .name("dialogue-model-eval".into())
        .stack_size(8 * 1024 * 1024)
        .spawn(move || dialogue::cli(&args))
        .map_err(|error| format!("Could not start Host evaluation: {error}"))
        .and_then(|worker| {
            worker
                .join()
                .map_err(|_| "Host evaluation panicked".to_owned())?
        });
    match outcome {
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
