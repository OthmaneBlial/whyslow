fn main() {
    let t = std::time::Instant::now();
    let mut c = whyslow::collect::Collector::new();
    eprintln!("facts {:?}", t.elapsed());
    let snap = c.snapshot(&Default::default());
    eprintln!("total {:?}", t.elapsed());
    let causes = whyslow::rules::diagnose(&snap, &Default::default());
    println!("{}", serde_json::to_string_pretty(&causes).unwrap());
    if std::env::args().any(|a| a == "raw") {
        println!("{}", serde_json::to_string(&snap).unwrap());
    }
}
