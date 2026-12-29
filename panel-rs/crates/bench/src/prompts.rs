//! Fixed prompt suites so every quant / GPU / ctx measurement is comparable.

use anyhow::Result;

pub struct Prompt {
    pub id: String,
    pub text: String,
}

/// Base prose used to build deterministic short/long prompts.
const BASE: &str = "\
Modern inference stacks split the workload between a host CPU and one or more \
accelerators. Weights are stored in quantized blocks, activations are computed in \
floating point, and the memory controller streams expert matrices into the compute \
units on demand. A mixture-of-experts layer routes each token to a small subset of \
experts selected by a learned gate, so the arithmetic cost scales with the active \
parameter count while the memory footprint scales with the total parameter count. \
State-space layers compress long range context into a recurrent state, avoiding the \
quadratic attention cost and keeping the cache small even at very long contexts. \
Attention layers still handle precise recall, and hybrid architectures interleave \
both kinds of block layer by layer. When the model does not fit in device memory, \
the scheduler offloads whole layers or only the expert tensors to system memory and \
streams them across the bus for each forward pass. Prefill is compute bound and \
benefits strongly from the accelerator, while decode is memory bandwith bound and \
tracks the speed of whichever memory tier holds the active weights. Benchmarks must \
therefore report the offload split, the context size, the quantization, and the \
measured tokens per second for both prompt processing and generation. ";

pub fn suite(name: &str) -> Result<Vec<Prompt>> {
    match name {
        "short" => Ok(vec![Prompt {
            id: "short-01".into(),
            text: build_short(),
        }]),
        "long" => Ok(vec![Prompt {
            id: "long-01".into(),
            text: build_long(90_000),
        }]),
        "standard" => Ok(vec![
            Prompt {
                id: "short-01".into(),
                text: build_short(),
            },
            Prompt {
                id: "long-01".into(),
                text: build_long(90_000),
            },
        ]),
        "quality" => Ok(quality()),
        other => anyhow::bail!(
            "unknown suite '{other}' (use: short | long | standard | quality)"
        ),
    }
}

/// ~1K-token prompt: a short context block followed by an instruction.
fn build_short() -> String {
    let mut s = String::new();
    s.push_str("Read the following background text carefully.\n\n");
    for _ in 0..2 {
        s.push_str(BASE);
    }
    s.push_str(
        "\n\nTask: Using only the text above, write a clear 6-bullet summary of how \
         offloading, quantization, and context size affect inference speed.\n",
    );
    s
}

/// ~25K-token prompt (target chars) built from numbered, varied sections.
fn build_long(target_chars: usize) -> String {
    let mut s = String::new();
    let mut i = 0usize;
    while s.len() < target_chars {
        i += 1;
        s.push_str(&format!(
            "## Section {i}: note {}\n{}\n\n",
            i * 17 % 97,
            BASE
        ));
    }
    s.push_str(
        "\n\nTask: The document above contains numbered sections. Report the number of \
         the last section and list the section numbers that are multiples of ten, \
         then give a 3-sentence summary of the document's main subject. Be concise.\n",
    );
    s
}

/// 20 fixed prompts, greedy-decoded, for the quant quality battery
/// (`agreement` compares their outputs against the reference quant run).
fn quality() -> Vec<Prompt> {
    let items: &[(&str, &str)] = &[
        ("q01-code-fib", "Write a Python function that computes the nth Fibonacci number iteratively. Output code only."),
        ("q02-code-regex", "Write a regular expression that matches an ISO-8601 date in the form YYYY-MM-DD. Output only the regex."),
        ("q03-code-js", "Write a JavaScript function that debounces another function by a given delay in milliseconds. Output code only."),
        ("q04-code-rust", "Write a Rust function that returns the second largest element of a slice of i32, or None if there are fewer than two distinct values. Output code only."),
        ("q05-code-sql", "Write a SQL query that returns the 5 most recent rows from a table named orders with columns id, customer_id, created_at, ordered by created_at descending. Output SQL only."),
        ("q06-math-fact", "What is 17 factorial? Give the exact integer."),
        ("q07-math-arith", "Compute 1337 * 4242 + 271828. Give the exact integer."),
        ("q08-math-primes", "List all prime numbers between 200 and 260, comma separated."),
        ("q09-math-mod", "What is 7^100 mod 13? Answer with a single integer."),
        ("q10-algo-quicksort", "Explain quicksort in exactly three sentences."),
        ("q11-debug-keyerror", "The Python code `d = {}; print(d['x'])` raises KeyError. Explain the bug and give the corrected line in one sentence."),
        ("q12-format-csv", "Convert this JSON array to CSV with a header row: [{\"name\":\"a\",\"age\":1},{\"name\":\"b\",\"age\":2}]. Output only the CSV."),
        ("q13-format-reverse", "Reverse the string 'llmnpu-bench-2026' character by character. Output only the result."),
        ("q14-format-palindrome", "Is 'racecar' a palindrome? Answer yes or no, then give the reversed string."),
        ("q15-nl-summary", "Summarize in one sentence: The mitochondria are membrane-bound organelles found in most eukaryotic cells; they generate most of the cell's supply of ATP through oxidative phosphorylation."),
        ("q16-nl-sentiment", "Classify the sentiment of this review as positive, negative, or neutral: 'The install took forever but the panel finally works flawlessly.' Answer with one word."),
        ("q17-reason-ball", "A bat and a ball cost $1.10 in total. The bat costs $1.00 more than the ball. How much does the ball cost? Answer with just the amount."),
        ("q18-reason-widgets", "If it takes 5 machines 5 minutes to make 5 widgets, how long would it take 100 machines to make 100 widgets? Answer with just the time."),
        ("q19-know-capital", "What is the capital of Australia? Answer with just the city."),
        ("q20-format-json", "Output a JSON object with keys 'name' and 'count' where name is 'bench' and count is 42. Output only the JSON."),
    ];
    items
        .iter()
        .map(|(id, text)| Prompt {
            id: (*id).to_string(),
            text: (*text).to_string(),
        })
        .collect()
}
