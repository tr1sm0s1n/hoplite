use std::collections::HashMap;

use crate::core::{HttpRequest, TestPlan, ThreadGroup};

pub fn create_sample_test_plan() -> TestPlan {
    let mut headers = HashMap::new();
    headers.insert("Content-Type".to_string(), "application/json".to_string());

    TestPlan {
        name: "Sample Load Test".to_string(),
        thread_groups: vec![ThreadGroup {
            name: "HTTP Request Group".to_string(),
            threads: 10,
            ramp_up_period: 5, // 5 seconds
            loop_count: 3,
            requests: vec![
                HttpRequest {
                    name: "GET Homepage".to_string(),
                    method: "GET".to_string(),
                    url: "https://httpbin.org/get".to_string(),
                    headers: HashMap::new(),
                    body: None,
                    timeout: 30,
                },
                HttpRequest {
                    name: "POST Data".to_string(),
                    method: "POST".to_string(),
                    url: "https://httpbin.org/post".to_string(),
                    headers: headers.clone(),
                    body: Some(r#"{"test": "data", "timestamp": "2024"}"#.to_string()),
                    timeout: 30,
                },
            ],
        }],
    }
}
