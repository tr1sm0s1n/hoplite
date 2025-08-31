use crate::core::{LoadTester, TestPlan};

pub async fn run_load_test(test_plan: TestPlan) {
    let tester = LoadTester::new();

    println!("Starting load test: {}", test_plan.name);
    println!("Test configuration:");
    for tg in &test_plan.thread_groups {
        println!(" - Thread Group: {}", tg.name);
        println!(" - Threads: {}", tg.threads);
        println!(" - Ramp-up: {}s", tg.ramp_up_period);
        println!(" - Loops: {}", tg.loop_count);
        println!(" - Requests per loop: {}", tg.requests.len());
    }
    println!();

    let results = tester.execute_test_plan(test_plan).await;
    results.print_summary();
}
