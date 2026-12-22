# Planning multi-account AI work

These scenarios are hypotheses based on public documentation. They have not been validated in user interviews.

| Who | Common decision | Orbit workflow | Remaining uncertainty |
| --- | --- | --- | --- |
| Independent developer | Which account can finish a long task? | Set a reserve in Settings → Widget accounts and use Ready only. Inspect the shortest remaining margin before opening a profile. | A percentage does not predict how many prompts a task will need. |
| Agent operator | Can twenty workers use the requested model? | Check exact model IDs with the CLI planner. Resolve missing accounts before dispatching work. | A listing does not reserve capacity. Trial access can change. |
| Engineering lead | What happens to spending when workers retry? | Run the cost estimator with one attempt and again with the maximum expected attempts. Include child agents in the count. | Tool charges and actual output sizes vary. |
| Workspace administrator | Which costs recur even if no one sends prompts? | Review active plans and renewal dates separately from metered charges. Verify shared seats against the provider invoice. | Manual subscriptions can overlap. |

## Evidence and design decisions

[Anthropic's research on multi-agent systems](https://www.anthropic.com/research/multi-agent-research-system) describes the token cost of parallel work. Orbit reports the number of distinct profiles available for a specific model before work starts. A larger worker count alone is a poor success metric.

[OpenAI's observability guide](https://developers.openai.com/api/docs/guides/agents-api/observability) distinguishes cached tokens and usage by subagents. The estimator separates cached and uncached input, output and retries. Compare actual cost per completed task against estimates before increasing concurrency.

[GitHub's budget controls](https://docs.github.com/en/billing/concepts/budgets-and-alerts) illustrate the difference between monitoring and an enforced spending limit. Orbit's reserve changes which accounts appear ready. Set spending limits with the service that bills you.

## Validation targets

Measure the time to select the correct account, wrong-profile launches, failed starts from unavailable models and variance between estimates and invoices. Collect results with consent using fictional identifiers. Orbit does not report these measurements to a server.
