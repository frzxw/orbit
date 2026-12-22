# Plan catalog and model access

Orbit keeps provider names, plan suggestions and billing estimates in [the catalog](../src/catalog.rs). It also accepts custom providers and plans. Selectors are editable shortcuts. A listed tier may be unavailable in your country or organization.

## Provider selection

The first page keeps 12 coding and chat suggestions together. The second page covers design, collaboration, media, app development and hosting. The third page covers coding agents, chat and inference. The fourth includes agent tools and metered APIs. We compared the integration lists in [OpenBot](https://github.com/openbot-hub/openbot/blob/main/docs/architecture/providers.md), [Orca](https://github.com/stablyai/orca), [T3 Code](https://github.com/pingdotgg/t3code) and [Vibe Kanban](https://vibekanban.com/docs/settings). Search also includes services outside these four pages.

Check [Manus tiers](https://help.manus.im/en/articles/11711111-what-is-the-current-membership-pricing-for-manus), [Kilo Pass credits](https://kilo.ai/pricing/kilo-pass/) and [Groq billing](https://console.groq.com/docs/billing-faqs) against your invoice. Enter the amount for your billing period and update it when usage changes. Orbit does not import metered charges automatically.

We used the [Stack Overflow 2026 developer survey](https://survey.stackoverflow.co/2026/ai/data) for coding assistants and the [a16z consumer AI report](https://a16z.com/100-gen-ai-apps-7/) for chat and creative services. These sources measure different things, including reported use, traffic and spending. The picker is an editorial selection, not a global ranking. Grok Build includes the Cursor alias. Saved providers and manually typed names still work. Only verified quota connections appear in the widget.

## Price sources

Reviewed on 23 December 2026. Estimates use US web pricing for one user before tax and exclude credits, extra usage, promotions and negotiated discounts. Annual entries are the full invoice for a year. Blank prices need a statement or a provider quote. Currency conversion uses [ECB daily reference rates](https://www.ecb.europa.eu/stats/eurofxref/eurofxref-daily.xml). Orbit calculates the cross rate through EUR and rounds the result to two decimals. A saved discount applies only to its own record. The price picker can reuse previous amounts for the same plan, currency and cycle.

| Provider | Public reference | Interpretation |
| --- | --- | --- |
| ChatGPT and Codex | [Individual plans](https://openai.com/chatgpt/pricing/), [Pro tiers](https://help.openai.com/en/articles/9793128-about-chatgpt-pro-tiers), [Business seats](https://help.openai.com/en/articles/8792536-managing-billing-and-seats-in-chatgpt-business) | Standard and Premium have different monthly and annual rates. A generic Business response does not establish the seat. A single subscription can cover both products. Record it once. |
| [Kilo Pass](https://kilo.ai/pricing/kilo-pass/) and [Manus](https://help.manus.im/en/articles/11711111-what-is-the-current-membership-pricing-for-manus) | Membership tiers | Choose the credit allowance. The Manus Team estimate covers one seat. |
| [Replit](https://replit.com/pricing), [Windsurf](https://windsurf.com/pricing) and [v0](https://v0.app/docs/pricing) | Web subscriptions | Annual estimates use the annual rate. Windsurf and Devin can share a bill. Avoid entering both. |
| Claude | [Pro](https://claude.com/pricing), [Max](https://support.claude.com/en/articles/11049741-what-is-the-max-plan) | Team Standard and Premium estimates cover one seat. Max 5x and 20x are different monthly tiers. API charges are separate. |
| Google AI | [Google One plans](https://one.google.com/about/google-ai-plans/) | Plus, Pro and Ultra variants are separate. Trials have no assumed renewal price or guaranteed model access. |
| Cursor | [Plan comparison](https://prod.cursor.com/help/account-and-billing/pricing) | Monthly prices apply to the selected tier. Check region and included usage. |
| Grok Build | [X subscription](https://docs.x.ai/x-subscription/pricing) | Individual monthly and annual prices. Existing Cursor and SuperGrok subscriptions may have different terms. |
| Kiro | [Individual plans](https://kiro.dev/pricing/) | Free, Pro, Pro+, Pro Max and Power use monthly list prices. |
| GitHub Copilot | [Individual plans](https://github.com/features/copilot/plans) | [Business and Enterprise](https://docs.github.com/en/copilot/concepts/billing-and-usage/organizations-and-enterprises/seats-and-billing-cycles) use per-seat rates. |
| Perplexity | [Pro](https://www.perplexity.ai/hub), [Max](https://www.perplexity.ai/help-center/en/articles/11680686-perplexity-max) | Annual billing depends on the purchase channel. |
| Midjourney | [Plan comparison](https://docs.midjourney.com/hc/en-us/articles/27870484040333-Comparing-Midjourney-Plans) | Annual prices use the discounted yearly invoice. |
| [JetBrains AI](https://www.jetbrains.com/store/ai/) and [Ollama](https://ollama.com/pricing) | [JetBrains monthly limits](https://www.jetbrains.com/help/ai-assistant/licensing-and-subscriptions.html) | Individual annual prices are full invoices. Ollama usage charges are separate. |
| [Devin](https://devin.ai/pricing), [Factory](https://factory.ai/pricing) and [Augment Code](https://www.augmentcode.com/pricing) | Provider pricing pages | Devin Teams and Augment prices apply to the team. Enter the Factory Teams invoice including seats. |
| [Bolt](https://bolt.new/pricing) and [Lovable](https://lovable.dev/pricing) | Provider pricing pages | Starting monthly allowances. Bolt Teams uses one paid seat. |
| [Hugging Face](https://huggingface.co/pricing) and [MiniMax](https://platform.minimax.io/subscribe/token-plan) | Provider pricing pages | Monthly membership and token plan estimates exclude additional compute. |
| [Kimi](https://www.kimi.com/en/help/membership/membership-pricing), [Z.ai](https://zcode.z.ai/pricing.html), [Poe](https://help.poe.com/hc/en-us/articles/19945140063636-Poe-Purchases-FAQs) and [OpenRouter](https://openrouter.ai/pricing) | Provider pricing pages | Enter the actual invoice for regional plans, promotions, points or variable usage. Kimi includes legacy renewal options. |
| Higgsfield | [Plan guide](https://higgsfield.ai/blog/higgsfield-pricing-explained) | Starter and Plus have monthly estimates. Enter the actual Ultra price for your credit allowance. |
| InstaBox | [Pricing](https://instabox.sh/pricing) | Monthly base fees exclude metered compute and storage. Use the invoice for total expenses. |
| Figma | [Seat prices](https://www.figma.com/pricing/) | Choose Full, Dev or Collab for one seat. Annual totals use twelve months of the annual rate. |
| Notion | [Plans](https://www.notion.com/pricing) | Per member. Older Notion AI records remain searchable. |
| Canva | [Plans](https://www.canva.com/pricing/) | Monthly US estimates for one user. |
| Runway | [Plans](https://runwayml.com/pricing) | Standard, Pro and Max have distinct annual rates. |
| Adobe Firefly | [Plans](https://www.adobe.com/products/firefly/plans.html) | Individual monthly plans with no temporary discounts. |
| Suno | [Plans](https://suno.com/pricing) | Pro, Premier and Platinum have separate monthly and annual prices. |
| ElevenLabs | [Subscription pricing](https://elevenlabs.io/pricing) | Recurring prices exclude first-month promotions. |
| OpenCode | [Go and Go Plus](https://opencode.ai/go) | Monthly individual prices before tax. |
| Mistral Vibe | [Vibe pricing](https://mistral.ai/pricing/) | Pro and Team monthly prices before tax. |
| v0 | [Business](https://v0.app/pricing) | Monthly price per user. |

Use `orbit-cli catalog` to read the bundled snapshot. Unknown rates are JSON null. When changing a rate, verify the seller page and update the review date, cycle and unit tests. Check your invoice before saving. The catalog does not update over the network.

## Where model information comes from

Google documents [Antigravity authentication](https://antigravity.google/docs/install/) and [model selection](https://antigravity.google/docs/cheatsheet/). Ask each signed-in CLI for its list. A model listing cannot prove a request will succeed or that quota remains. A trial may report fewer models. The Codex cache can be stale. A Claude profile uses [the Claude Code configuration directory](https://code.claude.com/docs/en/env-vars). Use the provider's model selector to verify access when discovery is unavailable.

## Product opportunities

- **Shared subscription warnings.** ChatGPT and Codex can share limits, as can multiple tools on the same Google plan. Flag potential duplicate spending while allowing separate workspaces.
- **Trial renewal reminders.** Track the end of a promotion separately from the recurring invoice. Require a confirmed post-trial price before forecasting the first full charge.
- **Account readiness.** Show the last successful identity check, model discovery time and quota reset as separate signals. An administrator can disable a model without changing the subscription label.
- **Agent scheduling.** Add expiring reservations for concurrent local tools and distinguish missing access, missing credentials and temporary limits. Never rotate accounts automatically after a provider refusal.

These opportunities are proposals for future releases.
