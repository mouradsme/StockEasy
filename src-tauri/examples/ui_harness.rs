use serde_json::{json, Value};
use std::io::{self, BufRead, Write};
use stockeasy_lib::state::State;

fn main() {
    let state = State::memory().expect("test database");
    for line in io::stdin().lock().lines() {
        let line = line.expect("test input");
        let request: Value = serde_json::from_str(&line).expect("test JSON");
        let command = request["command"].as_str().expect("test command");
        let result = state.execute(command, request["payload"].clone());
        let response = match result {
            Ok(value) => json!({"id":request["id"],"result":value}),
            Err(error) => json!({"id":request["id"],"error":error}),
        };
        println!("{}", response);
        io::stdout().flush().expect("test output");
    }
}