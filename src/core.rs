use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};

use reqwest::{Client, Method};
use serde::{Deserialize, Serialize};
use tokio::{sync::Semaphore, time::sleep};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestPlan {
    pub name: String,
    pub thread_groups: Vec<ThreadGroup>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThreadGroup {
    pub name: String,
    pub threads: u32,
    pub ramp_up_period: u64, // seconds
    pub loop_count: u32,
    pub requests: Vec<HttpRequest>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HttpRequest {
    pub name: String,
    pub method: String,
    pub url: String,
    pub headers: HashMap<String, String>,
    pub body: Option<String>,
    pub timeout: u64, // seconds
}

#[derive(Debug, Clone)]
pub struct RequestResult {
    pub request_name: String,
    pub thread_id: u32,
    pub duration: Duration,
    pub status_code: Option<u16>,
    pub success: bool,
    pub error: Option<String>,
    pub response_size: usize,
}

#[derive(Debug)]
pub struct TestResults {
    pub results: Vec<RequestResult>,
    pub start_time: Instant,
    pub end_time: Instant,
}

impl TestResults {
    pub fn new() -> Self {
        Self {
            results: Vec::new(),
            start_time: Instant::now(),
            end_time: Instant::now(),
        }
    }

    pub fn add_result(&mut self, result: RequestResult) {
        self.results.push(result);
    }

    pub fn finish(&mut self) {
        self.end_time = Instant::now();
    }

    pub fn print_summary(&self) {
        let total_requests = self.results.len();
        let successful_requests = self.results.iter().filter(|r| r.success).count();
        let failed_requests = total_requests - successful_requests;

        let total_duration = self.end_time.duration_since(self.start_time);
        let avg_response_time = if !self.results.is_empty() {
            self.results
                .iter()
                .map(|r| r.duration.as_millis())
                .sum::<u128>()
                / total_requests as u128
        } else {
            0
        };

        let throughput = if total_duration.as_secs() > 0 {
            total_requests as f64 / total_duration.as_secs_f64()
        } else {
            0.0
        };

        // Calculate total response size
        let total_response_size: usize = self.results.iter().map(|r| r.response_size).sum();

        println!("\n=== Load Test Results ===");
        println!("Total Duration: {:.2}s", total_duration.as_secs_f64());
        println!("Total Requests: {}", total_requests);
        println!("Successful: {}", successful_requests);
        println!("Failed: {}", failed_requests);
        println!(
            "Success Rate: {:.2}%",
            (successful_requests as f64 / total_requests as f64) * 100.0
        );
        println!("Average Response Time: {}ms", avg_response_time);
        println!("Throughput: {:.2} req/sec", throughput);
        println!("Total Response Size: {} bytes", total_response_size);

        // Response time percentiles
        let mut durations: Vec<u128> = self
            .results
            .iter()
            .map(|r| r.duration.as_millis())
            .collect();
        durations.sort();

        if !durations.is_empty() {
            let p50 = durations[durations.len() * 50 / 100];
            let p90 = durations[durations.len() * 90 / 100];
            let p95 = durations[durations.len() * 95 / 100];
            let p99 = durations[durations.len() * 99 / 100];

            println!("\n=== Response Time Percentiles ===");
            println!("50th percentile: {}ms", p50);
            println!("90th percentile: {}ms", p90);
            println!("95th percentile: {}ms", p95);
            println!("99th percentile: {}ms", p99);
        }

        // Per-request breakdown
        println!("\n=== Request Breakdown ===");
        let mut request_stats = HashMap::new();
        for result in &self.results {
            let entry = request_stats
                .entry(result.request_name.clone())
                .or_insert((0, 0, 0u128));
            entry.0 += 1; // total count
            if result.success {
                entry.1 += 1;
            } // success count
            entry.2 += result.duration.as_millis(); // total duration
        }

        for (request_name, (total, success, total_duration)) in request_stats {
            let avg_duration = total_duration / total as u128;
            let success_rate = (success as f64 / total as f64) * 100.0;
            println!(
                "  {}: {} requests, {:.1}% success, {}ms avg",
                request_name, total, success_rate, avg_duration
            );
        }

        // Thread performance breakdown
        println!("\n=== Thread Performance ===");
        let mut thread_stats = HashMap::new();
        for result in &self.results {
            let entry = thread_stats.entry(result.thread_id).or_insert((0, 0));
            entry.0 += 1; // total requests
            if result.success {
                entry.1 += 1;
            } // successful requests
        }

        for (thread_id, (total, success)) in thread_stats {
            let success_rate = (success as f64 / total as f64) * 100.0;
            println!(
                "  Thread {}: {} requests, {:.1}% success",
                thread_id, total, success_rate
            );
        }

        // Status code breakdown
        println!("\n=== Status Code Distribution ===");
        let mut status_counts = HashMap::new();
        for result in &self.results {
            if let Some(status) = result.status_code {
                *status_counts.entry(status).or_insert(0) += 1;
            } else {
                *status_counts.entry(0).or_insert(0) += 1; // Connection failures
            }
        }

        for (status, count) in status_counts {
            if status == 0 {
                println!("  Connection Failed: {}", count);
            } else {
                println!("  HTTP {}: {}", status, count);
            }
        }

        // Error summary
        if failed_requests > 0 {
            println!("\n=== Error Summary ===");
            let mut error_counts = HashMap::new();
            for result in &self.results {
                if !result.success
                    && let Some(error) = &result.error {
                        *error_counts.entry(error.clone()).or_insert(0) += 1;
                    }
            }
            for (error, count) in error_counts {
                println!("  {}: {}", error, count);
            }
        }
    }
}

pub struct LoadTester {
    client: Client,
}

impl LoadTester {
    pub fn new() -> Self {
        let client = Client::builder()
            .user_agent("RustMeter/1.0")
            .build()
            .expect("Failed to create HTTP client");

        Self { client }
    }

    pub async fn execute_test_plan(&self, test_plan: TestPlan) -> TestResults {
        let mut results = TestResults::new();
        let results_arc = Arc::new(tokio::sync::Mutex::new(Vec::new()));

        println!("Starting test plan: {}", test_plan.name);

        let mut handles = Vec::new();

        for thread_group in test_plan.thread_groups {
            let handle = self
                .execute_thread_group(thread_group, results_arc.clone())
                .await;
            handles.push(handle);
        }

        // Wait for all thread groups to complete
        for handle in handles {
            handle.await.expect("Thread group failed");
        }

        // Collect all results
        let collected_results = results_arc.lock().await;
        for result in collected_results.iter() {
            results.add_result(result.clone());
        }

        results.finish();
        results
    }

    async fn execute_thread_group(
        &self,
        thread_group: ThreadGroup,
        results: Arc<tokio::sync::Mutex<Vec<RequestResult>>>,
    ) -> tokio::task::JoinHandle<()> {
        let client = self.client.clone();

        tokio::spawn(async move {
            println!(
                "Starting thread group: {} with {} threads",
                thread_group.name, thread_group.threads
            );

            let semaphore = Arc::new(Semaphore::new(thread_group.threads as usize));
            let mut thread_handles = Vec::new();

            let ramp_up_delay = if thread_group.threads > 1 {
                Duration::from_millis(
                    (thread_group.ramp_up_period * 1000) / thread_group.threads as u64,
                )
            } else {
                Duration::from_millis(0)
            };

            for thread_id in 0..thread_group.threads {
                let permit = semaphore.clone().acquire_owned().await.unwrap();
                let client_clone = client.clone();
                let requests_clone = thread_group.requests.clone();
                let results_clone = results.clone();
                let loop_count = thread_group.loop_count;

                let handle = tokio::spawn(async move {
                    // Simulate ramp-up
                    if thread_id > 0 {
                        sleep(ramp_up_delay * thread_id).await;
                    }

                    for _ in 0..loop_count {
                        for request in &requests_clone {
                            let result = execute_request(&client_clone, request, thread_id).await;
                            results_clone.lock().await.push(result);
                        }
                    }

                    drop(permit);
                });

                thread_handles.push(handle);
            }

            // Wait for all threads to complete
            for handle in thread_handles {
                handle.await.expect("Thread failed");
            }

            println!("Thread group '{}' completed", thread_group.name);
        })
    }
}

async fn execute_request(client: &Client, request: &HttpRequest, thread_id: u32) -> RequestResult {
    let start_time = Instant::now();

    let method = match request.method.to_uppercase().as_str() {
        "GET" => Method::GET,
        "POST" => Method::POST,
        "PUT" => Method::PUT,
        "DELETE" => Method::DELETE,
        "PATCH" => Method::PATCH,
        "HEAD" => Method::HEAD,
        _ => Method::GET,
    };

    let mut req_builder = client
        .request(method, &request.url)
        .timeout(Duration::from_secs(request.timeout));

    // Add headers
    for (key, value) in &request.headers {
        req_builder = req_builder.header(key, value);
    }

    // Add body if present
    if let Some(body) = &request.body {
        req_builder = req_builder.body(body.clone());
    }

    let response_result = req_builder.send().await;
    let duration = start_time.elapsed();

    match response_result {
        Ok(response) => {
            let status_code = response.status().as_u16();
            let success = response.status().is_success();

            match response.bytes().await {
                Ok(bytes) => RequestResult {
                    request_name: request.name.clone(),
                    thread_id,
                    duration,
                    status_code: Some(status_code),
                    success,
                    error: if success {
                        None
                    } else {
                        Some(format!("HTTP {}", status_code))
                    },
                    response_size: bytes.len(),
                },
                Err(e) => RequestResult {
                    request_name: request.name.clone(),
                    thread_id,
                    duration,
                    status_code: Some(status_code),
                    success: false,
                    error: Some(format!("Failed to read response: {}", e)),
                    response_size: 0,
                },
            }
        }
        Err(e) => RequestResult {
            request_name: request.name.clone(),
            thread_id,
            duration,
            status_code: None,
            success: false,
            error: Some(format!("Request failed: {}", e)),
            response_size: 0,
        },
    }
}
