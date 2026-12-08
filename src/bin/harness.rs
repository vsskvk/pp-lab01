use std::process::ExitCode;
use std::time::Instant;

use pp_lab::{Order, counter, litmus, spsc};

fn parse<T: std::str::FromStr>(text: &str, name: &str) -> Result<T, String> {
    text.parse()
        .map_err(|_| format!("аргумент {name}: ожидалось неотрицательное целое, получено {text:?}"))
}

fn order(text: &str) -> Result<Order, String> {
    match text {
        "relaxed" => Ok(Order::Relaxed),
        "seqcst" => Ok(Order::SeqCst),
        _ => Err(format!("ожидалось relaxed или seqcst, получено {text:?}")),
    }
}

fn run_counter(
    threads: &str,
    increments: &str,
    ordering: &str,
    cas: bool,
    bench: bool,
) -> Result<(), String> {
    let threads: usize = parse(threads, "T")?;
    let increments: u64 = parse(increments, "N")?;
    let expected = u64::try_from(threads)
        .ok()
        .and_then(|threads| threads.checked_mul(increments))
        .ok_or("произведение T и N слишком велико")?;
    let memory_order = order(ordering)?;
    let started = Instant::now();
    let total = counter::count_with_order(threads, increments, memory_order, cas)
        .map_err(|error| error.to_string())?;
    if bench {
        let seconds = started.elapsed().as_secs_f64().max(1e-9);
        let ops_per_sec = total as f64 / seconds;
        println!(r#"{{"ops":{total},"seconds":{seconds},"ops_per_sec":{ops_per_sec}}}"#);
    } else {
        println!(
            r#"{{"total":{total},"expected":{expected},"ordering":"{ordering}","cas":{cas}}}"#
        );
    }
    Ok(())
}

fn run_spsc(capacity: &str, items: &str, bench: bool) -> Result<(), String> {
    let capacity = parse(capacity, "capacity")?;
    let items = parse(items, "items")?;
    let spsc::Transfer {
        popped,
        sum,
        ordered,
        capacity,
        seconds,
    } = spsc::transfer(capacity, items).map_err(|error| error.to_string())?;

    if bench {
        let items_per_sec = popped as f64 / seconds;
        println!(r#"{{"items":{popped},"seconds":{seconds},"items_per_sec":{items_per_sec}}}"#);
    } else {
        println!(
            r#"{{"popped":{popped},"sum":{sum},"ordered":{ordered},"capacity":{capacity},"seconds":{seconds}}}"#
        );
    }
    Ok(())
}

fn run(args: &[&str]) -> Result<(), String> {
    match args {
        ["info"] => println!(r#"{{"lab":1,"language":"Rust","cache_line":64}}"#),
        ["counter", threads, increments, ordering] => {
            run_counter(threads, increments, ordering, false, false)?;
        }
        ["counter", threads, increments, ordering, "--cas"] => {
            run_counter(threads, increments, ordering, true, false)?;
        }
        ["bench-counter", threads, increments, ordering] => {
            run_counter(threads, increments, ordering, false, true)?;
        }
        ["litmus", iterations, ordering] => {
            let iterations = parse(iterations, "N")?;
            let litmus::Outcomes {
                both_zero,
                r1_only,
                r2_only,
                both_one,
            } = litmus::run(iterations, order(ordering)?).map_err(|error| error.to_string())?;
            println!(
                r#"{{"iterations":{iterations},"both_zero":{both_zero},"r1_only":{r1_only},"r2_only":{r2_only},"both_one":{both_one}}}"#
            );
        }
        ["spsc", capacity, items] => run_spsc(capacity, items, false)?,
        ["bench-spsc", capacity, items] => run_spsc(capacity, items, true)?,
        _ => {
            return Err("неизвестная команда или неверные аргументы\n\
                 Использование:\n\
                 harness info\n\
                 harness counter <T> <N> <relaxed|seqcst> [--cas]\n\
                 harness litmus <N> <relaxed|seqcst>\n\
                 harness spsc <capacity> <items>\n\
                 harness bench-counter <T> <N> <relaxed|seqcst>\n\
                 harness bench-spsc <capacity> <items>"
                .into());
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("ошибка: {error}");
            ExitCode::from(2)
        }
    }
}
