//! US web list prices in cents per billing cycle. See docs/plans.md.
//! Never infer a seat, trial or model entitlement from a generic tier.
const OPENAI: &[&str] = &[
    "Plus",
    "Pro 100",
    "Business Standard",
    "Business Premium",
    "Pro 200",
    "Pro 500",
    "Enterprise",
    "Free",
    "Go",
    "Business Trial",
    "Edu",
    "Codex usage",
];
const GOOGLE: &[&str] = &[
    "Free",
    "Google AI Plus",
    "Google AI Pro",
    "Google AI Pro Trial",
    "Google AI Ultra 5x",
    "Google AI Ultra 20x",
    "Workspace",
    "Gemini Enterprise",
    "Pay as you go",
];
pub const MONITORED: &[&str] = &[
    "Codex",
    "Claude",
    "Antigravity",
    "Grok Build",
    "GitHub Copilot",
    "OpenCode",
    "OpenRouter",
    "Z.ai",
    "Kimi",
    "ElevenLabs",
    "Mistral Vibe",
    "Factory",
    "Cline",
    "Kilo Code",
    "Ollama",
    "Amp",
    "Muse Code",
];
/// Providers with billing presets but no direct quota connection.
pub const BILLING: &[&str] = &["Gemini", "ChatGPT", "Kiro", "Perplexity", "v0"];
/// Additional subscription suggestions, separate from the coding shortcuts.
pub const MORE_BILLING: &[&str] = &[
    "Higgsfield",
    "InstaBox",
    "Figma",
    "Notion",
    "Canva",
    "Runway",
    "Adobe Firefly",
    "Midjourney",
    "Suno",
    "Lovable",
    "Replit",
    "JetBrains AI",
    "Devin",
    "Bolt",
    "Augment Code",
    "Hugging Face",
    "MiniMax",
    "Poe",
    "Qwen Code",
    "DeepSeek",
    "LM Studio",
    "Manus",
    "OpenAI API",
    "Anthropic API",
    "Google AI Studio",
    "xAI API",
    "Groq",
    "Replicate",
];
pub const CATALOG: &[(&str, &[&str])] = &[
    ("Codex", OPENAI),
    (
        "Claude",
        &[
            "Free",
            "Pro",
            "Max 5x",
            "Max 20x",
            "Team Standard",
            "Team Premium",
            "Enterprise",
            "API",
        ],
    ),
    ("Antigravity", GOOGLE),
    ("ChatGPT", OPENAI),
    (
        "Grok Build",
        &[
            "Free",
            "Plus",
            "Premium",
            "Super",
            "Ultra",
            "Team",
            "Pro",
            "Pro+",
            "Teams",
            "Teams Premium",
            "Enterprise",
        ],
    ),
    (
        "GitHub Copilot",
        &["Free", "Pro", "Pro+", "Max", "Business", "Enterprise"],
    ),
    (
        "Perplexity",
        &["Free", "Pro", "Max", "Enterprise Pro", "Enterprise Max"],
    ),
    ("Gemini", GOOGLE),
    ("Mistral Vibe", &["Free", "Pro", "Team", "Enterprise"]),
    ("Windsurf", &["Free", "Pro", "Max", "Teams", "Enterprise"]),
    ("Replit", &["Starter", "Core", "Pro", "Enterprise"]),
    ("Lovable", &["Free", "Pro", "Business", "Enterprise"]),
    (
        "v0",
        &["Free", "Premium", "Plus", "Team", "Business", "Enterprise"],
    ),
    ("Midjourney", &["Basic", "Standard", "Pro", "Mega"]),
    (
        "ElevenLabs",
        &[
            "Free",
            "Starter",
            "Creator",
            "Pro",
            "Scale",
            "Business",
            "Enterprise",
        ],
    ),
    ("OpenRouter", &["Pay as you go", "Enterprise"]),
    ("OpenAI API", &["Pay as you go", "Enterprise"]),
    ("Anthropic API", &["Pay as you go", "Enterprise"]),
    ("Google AI Studio", &["Free", "Pay as you go"]),
    ("OpenCode", &["Go", "Go Plus", "Zen", "Custom"]),
    ("Pi", &["Custom"]),
    ("Muse Code", &["Custom"]),
    ("Hermes Agent", &["Custom"]),
    (
        "Kilo Code",
        &[
            "Kilo Pass Starter",
            "Kilo Pass Pro",
            "Kilo Pass Expert",
            "Custom",
        ],
    ),
    ("Kiro", &["Free", "Pro", "Pro+", "Pro Max", "Power"]),
    ("Qwen Code", &["Custom"]),
    (
        "Factory",
        &[
            "Free",
            "Pro",
            "Plus",
            "Max",
            "Teams",
            "Business",
            "Enterprise",
        ],
    ),
    ("Cline", &["Custom"]),
    ("Continue", &["Custom"]),
    ("Amp", &["Custom"]),
    (
        "Ollama",
        &["Pay as you go", "Pro", "Max", "Team", "Enterprise"],
    ),
    ("Hugging Face", &["Free", "Pro", "Team", "Enterprise"]),
    ("DeepSeek", &["Pay as you go", "Custom"]),
    (
        "Kimi",
        &[
            "Go",
            "Plus",
            "Pro",
            "Max",
            "Ultra",
            "Andante",
            "Moderato",
            "Allegretto",
            "Allegro",
        ],
    ),
    ("MiniMax", &["Plus", "Max", "Ultra"]),
    ("Z.ai", &["Lite", "Pro", "Max"]),
    ("Alibaba Cloud Model Studio", &["Custom"]),
    ("Amazon Bedrock", &["Custom"]),
    ("Azure OpenAI", &["Custom"]),
    ("Google Vertex AI", &["Custom"]),
    ("Together AI", &["Custom"]),
    ("Groq", &["Free", "Developer", "Custom"]),
    ("Cohere", &["Custom"]),
    ("Replicate", &["Pay as you go", "Custom"]),
    ("Fireworks AI", &["Custom"]),
    ("xAI API", &["Pay as you go", "Custom"]),
    ("Poe", &["Free", "Daily points", "Monthly points"]),
    ("Manus", &["Free", "Pro 4000", "Pro 8000", "Team", "Custom"]),
    (
        "Higgsfield",
        &["Free", "Starter", "Plus", "Ultra", "Enterprise"],
    ),
    (
        "InstaBox",
        &["Free", "Pro", "Builder", "Team", "Enterprise"],
    ),
    ("Notion", &["Free", "Plus", "Business", "Enterprise"]),
    (
        "Figma",
        &[
            "Starter",
            "Professional Full",
            "Professional Dev",
            "Professional Collab",
            "Organization Full",
            "Organization Dev",
            "Organization Collab",
            "Enterprise Full",
            "Enterprise Dev",
            "Enterprise Collab",
        ],
    ),
    (
        "Adobe Firefly",
        &["Free", "Standard", "Pro", "Pro Plus", "Premium"],
    ),
    ("Runway", &["Free", "Standard", "Pro", "Max", "Enterprise"]),
    ("Suno", &["Free", "Pro", "Premier", "Platinum"]),
    ("Bolt", &["Free", "Pro", "Teams", "Enterprise"]),
    ("Devin", &["Free", "Pro", "Max", "Teams", "Enterprise"]),
    ("Tabnine", &["Custom"]),
    ("Augment Code", &["Standard", "Business", "Enterprise"]),
    ("JetBrains AI", &["Free", "Pro", "Ultimate", "Enterprise"]),
    ("Sourcegraph", &["Custom"]),
    ("Blackbox AI", &["Custom"]),
    ("LM Studio", &["Custom"]),
    ("Nous Portal", &["Custom"]),
    ("Canva", &["Free", "Pro", "Business", "Enterprise"]),
];
/// Provider part of an account label "Provider identity"; the identity has no spaces.
#[allow(dead_code)]
pub fn provider_of(name: &str) -> &str {
    MONITORED
        .iter()
        .find(|p| {
            name.strip_prefix(**p)
                .is_some_and(|rest| rest.starts_with(' '))
        })
        .copied()
        .or_else(|| name.split_once(' ').map(|(provider, _)| provider))
        .unwrap_or(name)
}

pub fn canonical(provider: &str) -> &str {
    let p = provider.trim();
    if p.eq_ignore_ascii_case("Notion AI") {
        return "Notion";
    }
    if ["Grok", "Cursor", "Grok Build"]
        .iter()
        .any(|name| name.eq_ignore_ascii_case(p))
    {
        "Grok Build"
    } else {
        p
    }
}

pub fn usd(provider: &str, plan: &str, annual: bool) -> Option<u64> {
    let &(name, plans) = CATALOG
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(canonical(provider)))?;
    let &tier = plans.iter().find(|v| v.eq_ignore_ascii_case(plan.trim()))?;
    // A legacy invoice can have different terms even when a plan name matches.
    if provider.trim().eq_ignore_ascii_case("Cursor") && annual {
        return None;
    }
    if tier == "Free"
        || (name, tier) == ("Figma", "Starter")
        || (name, tier) == ("Replit", "Starter")
    {
        return Some(0);
    }
    // Explicit annual invoices, never a multiple of the monthly cost.
    let rates = match (name, tier) {
        ("Claude" | "Perplexity", "Pro") => Some((2000, 20000)),
        ("Perplexity", "Max") => Some((20000, 200000)),
        ("JetBrains AI", "Pro") => Some((1000, 10000)),
        ("JetBrains AI", "Ultimate") => Some((3000, 30000)),
        ("Ollama", "Pro") => Some((2000, 20000)),
        ("Claude", "Team Standard") => Some((2500, 24000)),
        ("Claude", "Team Premium") => Some((12500, 120000)),
        ("Runway", "Max") => Some((9500, 91200)),
        ("Replit", "Core") => Some((2000, 21600)),
        ("Replit", "Pro") => Some((10000, 108000)),
        ("Kilo Code", "Kilo Pass Pro") => Some((4900, 58800)),
        ("Runway", "Standard") => Some((1500, 14400)),
        ("Runway", "Pro") => Some((3500, 33600)),
        ("Notion", "Plus") => Some((1200, 12000)),
        ("Notion", "Business") => Some((2400, 24000)),
        ("Suno", "Pro") => Some((1000, 9600)),
        ("Suno", "Premier") => Some((3000, 28800)),
        ("Suno", "Platinum") => Some((12000, 120000)),
        ("Midjourney", "Basic") => Some((1000, 9600)),
        ("Midjourney", "Standard") => Some((3000, 28800)),
        ("Midjourney", "Pro") => Some((6000, 57600)),
        ("Midjourney", "Mega") => Some((12000, 115200)),
        ("ElevenLabs", "Starter") => Some((600, 6000)),
        ("ElevenLabs", "Creator") => Some((2200, 22000)),
        ("ElevenLabs", "Pro") => Some((9900, 99000)),
        ("ElevenLabs", "Scale") => Some((29900, 299000)),
        ("ElevenLabs", "Business") => Some((99000, 990000)),
        ("Grok Build", "Plus") => Some((800, 8000)),
        ("Grok Build", "Premium") => Some((3000, 30000)),
        ("Grok Build", "Super") => Some((10000, 100000)),
        ("Grok Build", "Ultra") => Some((20000, 200000)),
        ("Codex" | "ChatGPT", "Business Standard") => Some((2500, 24000)),
        ("Codex" | "ChatGPT", "Business Premium") => Some((12500, 120000)),
        _ => None,
    };
    if let Some((month, year)) = rates {
        return Some(if annual { year } else { month });
    }
    if annual {
        return match (name, tier) {
            ("Figma", "Professional Full") => Some(19200),
            ("Figma", "Professional Dev") => Some(14400),
            ("Figma", "Professional Collab") => Some(3600),
            ("Figma", "Organization Full") => Some(66000),
            ("Figma", "Organization Dev") => Some(30000),
            ("Figma", "Organization Collab" | "Enterprise Collab") => Some(6000),
            ("Figma", "Enterprise Full") => Some(108000),
            ("Figma", "Enterprise Dev") => Some(42000),
            _ => None,
        };
    }
    Some(match (name, tier) {
        ("Hugging Face", "Team") | ("Manus", "Pro 4000" | "Team") | ("v0", "Premium") => 2000,
        ("Manus", "Pro 8000") => 4000,
        ("v0", "Plus") => 3000,
        ("Kilo Code", "Kilo Pass Starter") => 1900,
        ("Kilo Code", "Kilo Pass Expert") => 19900,
        ("Z.ai", "Lite") => 1800,
        ("Z.ai", "Pro") => 8000,
        ("Z.ai", "Max") => 16800,
        ("Devin" | "Windsurf" | "Factory", "Pro")
        | ("Augment Code", "Standard")
        | ("MiniMax", "Plus") => 2000,
        ("Devin" | "Windsurf" | "Factory", "Max") => 20000,
        ("Devin" | "Windsurf", "Teams") => 8000,
        ("Factory", "Plus") | ("Augment Code", "Business") | ("Ollama", "Max") => 10000,
        ("Ollama", "Team") => 50000,
        ("Hugging Face", "Pro") => 900,
        ("MiniMax", "Max") => 5000,
        ("MiniMax", "Ultra") => 12000,
        ("Bolt" | "Lovable", "Pro") => 2500,
        ("Bolt", "Teams") => 3000,
        ("Lovable", "Business") => 5000,
        ("Figma", "Professional Full") => 2000,
        ("Figma", "Professional Dev") => 1500,
        ("Figma", "Professional Collab") => 500,
        ("Higgsfield", "Starter") => 1900,
        ("Higgsfield", "Plus") => 5900,
        ("InstaBox", "Pro") => 2000,
        ("InstaBox", "Builder") => 10000,
        ("InstaBox", "Team") => 50000,
        ("Canva", "Pro") => 1800,
        ("Canva", "Business") => 2500,
        ("Adobe Firefly", "Standard") => 999,
        ("Adobe Firefly", "Pro") => 1999,
        ("Adobe Firefly", "Pro Plus") => 4999,
        ("Adobe Firefly", "Premium") => 19999,
        ("GitHub Copilot", "Business") => 1900,
        ("GitHub Copilot", "Enterprise") => 3900,
        ("OpenCode", "Go") => 1000,
        ("OpenCode", "Go Plus") => 4000,
        ("Mistral Vibe", "Pro") => 1499,
        ("Mistral Vibe", "Team") => 2499,
        ("v0", "Business") => 10000,
        ("Kiro", "Pro") => 2000,
        ("Kiro", "Pro+") => 4000,
        ("Kiro", "Pro Max") => 10000,
        ("Kiro", "Power") => 20000,
        ("Codex" | "ChatGPT", "Go") => 800,
        ("Codex" | "ChatGPT", "Plus") | ("Grok Build", "Pro") => 2000,
        ("Codex" | "ChatGPT", "Pro 100") | ("Claude", "Max 5x") | ("GitHub Copilot", "Max") => {
            10000
        }
        ("Codex" | "ChatGPT", "Pro 200") | ("Claude", "Max 20x") => 20000,
        ("Codex" | "ChatGPT", "Pro 500") => 50000,
        ("Gemini" | "Antigravity", "Google AI Plus") => 499,
        ("Gemini" | "Antigravity", "Google AI Pro") => 1999,
        ("Gemini" | "Antigravity", "Google AI Ultra 5x") => 9999,
        ("Gemini" | "Antigravity", "Google AI Ultra 20x") => 19999,
        ("Grok Build", "Pro+") => 6000,
        ("Grok Build", "Teams Premium") => 12000,
        ("GitHub Copilot", "Pro") => 1000,
        ("GitHub Copilot", "Pro+") => 3900,
        _ => return None,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn provider_of_never_includes_the_identity() {
        assert_eq!(provider_of("Claude a@b.c Work"), "Claude");
        assert_eq!(provider_of("Grok Build a@b.c"), "Grok Build");
        assert_eq!(provider_of("Codex a@b.c"), "Codex");
    }

    #[test]
    fn curated_catalog() {
        let mut seen = std::collections::HashSet::new();
        assert_eq!(usd("Suno", "Platinum", true), Some(120000));
        assert_eq!(usd("Suno", "Pro", false), Some(1000));
        assert!(MONITORED.contains(&"Grok Build"));
        assert_eq!(canonical(" cursor "), "Grok Build");
        assert_eq!(canonical("Grok"), "Grok Build");
        assert_eq!(usd("Grok Build", "Premium", false), Some(3000));
        assert_eq!(usd("Grok Build", "Premium", true), Some(30000));
        assert_eq!(usd("Cursor", "Pro", false), Some(2000));
        assert_eq!(usd("Cursor", "Ultra", true), None);
        assert_eq!(MONITORED.len() + BILLING.len(), 22);
        assert!(BILLING.contains(&"Kiro"));
        assert!(MONITORED.contains(&"Mistral Vibe"));
        assert!(BILLING.contains(&"v0"));
        for name in MONITORED.iter().chain(BILLING).chain(MORE_BILLING) {
            assert!(seen.insert(*name));
            assert!(CATALOG.iter().any(|(n, _)| n == name));
        }
        assert_eq!(usd("Kiro", "Pro Max", false), Some(10000));
        assert_eq!(usd("Kiro", "Pro Max", true), None);
    }
    #[test]
    fn creative_and_workspace_prices() {
        assert_eq!(usd("Notion AI", "Plus", true), Some(12000));
        assert_eq!(usd("Figma", "Professional Full", true), Some(19200));
        assert_eq!(usd("Figma", "Organization Dev", false), None);
        assert_eq!(usd("Higgsfield", "Ultra", false), None);
        assert_eq!(usd("Higgsfield", "Starter", false), Some(1900));
        assert_eq!(usd("instabox", "Pro", false), Some(2000));
        assert_eq!(usd("InstaBox", "Builder", true), None);
    }
    #[test]
    fn priced_presets_are_selectable() {
        for (name, plan, month, year) in [
            ("Manus", "Pro 8000", 4000, None),
            ("Kilo Code", "Kilo Pass Starter", 1900, None),
            ("Claude", "Team Premium", 12500, Some(120000)),
            ("Runway", "Max", 9500, Some(91200)),
            ("v0", "Plus", 3000, None),
            ("Replit", "Core", 2000, Some(21600)),
            ("Z.ai", "Max", 16800, None),
            ("Hugging Face", "Team", 2000, None),
        ] {
            assert_eq!(usd(name, plan, false), Some(month), "{name}");
            assert_eq!(usd(name, plan, true), year, "{name}");
        }
        assert_eq!(usd("Manus", "Pro", false), None);
    }
    #[test]
    fn no_guesses() {
        assert_eq!(usd("Codex", "Business", false), None);
        assert_eq!(usd("Claude", "Pro", true), Some(20000));
        assert_eq!(usd("Midjourney", "Basic", true), Some(9600));
        assert_eq!(usd("ElevenLabs", "Starter", false), Some(600));
        assert_eq!(usd("OpenCode", "Go Plus", false), Some(4000));
        assert_eq!(usd("Perplexity", "Max", true), Some(200000));
        assert_eq!(usd("Antigravity", "Google AI Pro Trial", false), None);
        assert_eq!(usd("Codex", "Business Premium", true), Some(120000));
        assert_eq!(usd("codex", "plus", false), Some(2000));
    }
}
