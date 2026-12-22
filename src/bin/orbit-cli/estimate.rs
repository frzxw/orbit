//! Integer microdollars avoid floating-point rounding in budget comparisons.
use super::*;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Work {
    agents: u64,
    attempts: u64,
    uncached_input: u64,
    cached_input: u64,
    output: u64,
    input_rate: u64,
    cached_rate: u64,
    output_rate: u64,
    budget: u64,
}
pub(super) fn estimate(bytes: &[u8]) -> Result<Value> {
    let w: Work = serde_json::from_slice(bytes)
        .map_err(|_| "Expected an estimate JSON object. See docs/cli.md.")?;
    let runs = w
        .agents
        .checked_mul(w.attempts)
        .filter(|&n| n > 0)
        .ok_or("Invalid run count.")?;
    let pairs = [
        (w.uncached_input, w.input_rate),
        (w.cached_input, w.cached_rate),
        (w.output, w.output_rate),
    ];
    let total = pairs
        .into_iter()
        .try_fold(0_u128, |sum, (tokens, rate)| {
            sum.checked_add(u128::from(tokens) * u128::from(rate))
        })
        .and_then(|v| v.checked_mul(runs.into()))
        .and_then(|v| u64::try_from(v.div_ceil(1_000_000)).ok())
        .ok_or("Estimate too large.")?;
    Ok(
        json!({"runs":runs,"cost_microusd":total,"budget_microusd":w.budget,"within_budget":total<=w.budget,"executed":false}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retry_cache_and_cap() {
        let estimate=estimate(br#"{"agents":20,"attempts":2,"uncached_input":1000,"cached_input":500,"output":100,"input_rate":1000000,"cached_rate":200000,"output_rate":3000000,"budget":55000}"#).unwrap();
        assert_eq!(estimate["cost_microusd"], 56000);
        assert_eq!(estimate["within_budget"], false);
    }
}
