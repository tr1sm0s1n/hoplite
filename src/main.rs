mod core;
mod runner;
mod sample;

use crate::core::{HttpRequest, TestPlan, ThreadGroup};
use crate::runner::run_load_test;
use crate::sample::create_sample_test_plan;
use clap::{Arg, Command};
use std::collections::HashMap;

#[tokio::main]
async fn main() {
    let matches = Command::new("Hoplite")
        .version("0.0.1")
        .author("Mobin Mohanan")
        .about("A lightweight CLI for load testing")
        .subcommand(
            Command::new("run")
                .about("Run a load test")
                .arg(
                    Arg::new("threads")
                        .short('t')
                        .long("threads")
                        .value_name("NUMBER")
                        .help("Number of threads (virtual users)")
                        .default_value("1"),
                )
                .arg(
                    Arg::new("rampup")
                        .short('r')
                        .long("rampup")
                        .value_name("SECONDS")
                        .help("Ramp-up period in seconds")
                        .default_value("1"),
                )
                .arg(
                    Arg::new("loops")
                        .short('l')
                        .long("loops")
                        .value_name("NUMBER")
                        .help("Number of loops per thread")
                        .default_value("1"),
                )
                .arg(
                    Arg::new("url")
                        .short('u')
                        .long("url")
                        .value_name("URL")
                        .help("Target URL to test")
                        .required(true),
                )
                .arg(
                    Arg::new("method")
                        .short('m')
                        .long("method")
                        .value_name("METHOD")
                        .help("HTTP method")
                        .default_value("GET"),
                )
                .arg(
                    Arg::new("body")
                        .short('b')
                        .long("body")
                        .value_name("BODY")
                        .help("Request body (for POST/PUT)"),
                )
                .arg(
                    Arg::new("header")
                        .short('H')
                        .long("header")
                        .value_name("HEADER")
                        .help("HTTP header in format 'Key: Value'"),
                ),
        )
        .subcommand(Command::new("sample").about("Run a sample test plan"))
        .get_matches();

    match matches.subcommand() {
        Some(("run", sub_matches)) => {
            let threads = sub_matches
                .get_one::<u32>("threads")
                .expect("Invalid thread count");

            let ramp_up = sub_matches
                .get_one::<u64>("rampup")
                .expect("Invalid ramp-up period");

            let loops = sub_matches
                .get_one::<u32>("loops")
                .expect("Invalid loop count");

            let url = sub_matches.get_one::<String>("url").unwrap().to_string();
            let method = sub_matches.get_one::<String>("method").unwrap().to_string();
            let body = sub_matches.get_one::<String>("body").map(|s| s.to_string());

            // Parse headers
            let mut headers = HashMap::new();
            if let Some(header_values) = sub_matches.get_many::<String>("header") {
                for header in header_values {
                    if let Some((key, value)) = header.split_once(':') {
                        headers.insert(key.trim().to_string(), value.trim().to_string());
                    }
                }
            }

            let test_plan = TestPlan {
                name: "CLI Load Test".to_string(),
                thread_groups: vec![ThreadGroup {
                    name: "Main Thread Group".to_string(),
                    threads: *threads,
                    ramp_up_period: *ramp_up,
                    loop_count: *loops,
                    requests: vec![HttpRequest {
                        name: format!("{} {}", method, url),
                        method,
                        url,
                        headers,
                        body,
                        timeout: 30,
                    }],
                }],
            };

            run_load_test(test_plan).await;
        }
        Some(("sample", _)) => {
            let test_plan = create_sample_test_plan();
            run_load_test(test_plan).await;
        }
        _ => {
            println!("No subcommand provided. Use --help for usage information.");
        }
    }
}
