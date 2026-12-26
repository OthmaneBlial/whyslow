use whyslow::{
    collect::Collector,
    config::Config,
    demo, report,
    score::Diagnosis,
    style::{Style, When},
};
fn main() {
    let snap = if std::env::args().any(|a| a == "demo") { demo::tired() } else { Collector::new().snapshot(&Default::default()) };
    let d = Diagnosis::new(snap, &Config::default());
    let st = Style::detect(false, When::Always);
    print!("{}", report::render(&d, &st, std::env::args().any(|a| a == "roast")));
}
