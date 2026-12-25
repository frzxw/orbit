//! Embedded provider artwork. See THIRD_PARTY_NOTICES.md.
macro_rules! icon {
    ($name:literal) => {
        include_bytes!(concat!("../../assets/icons/", $name, ".png")).as_slice()
    };
}
pub(super) const MARKS: &[(&str, &[u8])] = &[
    ("Codex", icon!("openai")),
    ("Claude", icon!("claude-color")),
    ("Antigravity", icon!("antigravity-color")),
    ("ChatGPT", icon!("openai")),
    ("Grok Build", icon!("cursor")),
    ("GitHub Copilot", icon!("githubcopilot")),
    ("Perplexity", icon!("perplexity-color")),
    ("Gemini", icon!("gemini-color")),
    ("Mistral Vibe", icon!("mistral-color")),
    ("Windsurf", icon!("windsurf")),
    ("Replit", icon!("replit-color")),
    ("Lovable", icon!("lovable-color")),
    ("v0", icon!("v0")),
    ("Midjourney", icon!("midjourney")),
    ("ElevenLabs", icon!("elevenlabs")),
    ("OpenRouter", icon!("openrouter-color")),
    ("OpenAI API", icon!("openai")),
    ("Anthropic API", icon!("anthropic")),
    ("Google AI Studio", icon!("google-color")),
    ("OpenCode", icon!("opencode")),
    ("Kiro", icon!("kiro-color")),
    ("Qwen Code", icon!("qwen-color")),
    ("Factory", icon!("factory")),
    ("Cline", icon!("cline")),
    ("Continue", icon!("continue")),
    ("Amp", icon!("amp-color")),
    ("Ollama", icon!("ollama")),
    ("Hugging Face", icon!("huggingface-color")),
    ("DeepSeek", icon!("deepseek-color")),
    ("Kimi", icon!("kimi-color")),
    ("MiniMax", icon!("minimax-color")),
    ("Z.ai", icon!("zai")),
    ("Alibaba Cloud Model Studio", icon!("alibabacloud-color")),
    ("Amazon Bedrock", icon!("bedrock-color")),
    ("Azure OpenAI", icon!("azureai-color")),
    ("Google Vertex AI", icon!("vertexai-color")),
    ("Together AI", icon!("together-color")),
    ("Groq", icon!("groq")),
    ("Cohere", icon!("cohere-color")),
    ("Replicate", icon!("replicate")),
    ("Fireworks AI", icon!("fireworks-color")),
    ("xAI API", icon!("xai")),
    ("Poe", icon!("poe-color")),
    ("Manus", icon!("manus")),
    ("Higgsfield", icon!("higgsfield")),
    ("InstaBox", icon!("instabox")),
    ("Notion", icon!("notion")),
    ("Figma", icon!("figma-color")),
    ("Adobe Firefly", icon!("adobefirefly-color")),
    ("Runway", icon!("runway")),
    ("Suno", icon!("suno")),
    ("Bolt", icon!("bolt-new_dark")),
    ("Devin", icon!("devin-color")),
    ("Tabnine", icon!("tabnine")),
    ("Augment Code", icon!("augment")),
    ("JetBrains AI", icon!("jetbrains")),
    ("Sourcegraph", icon!("sourcegraph")),
    ("Blackbox AI", icon!("blackbox")),
    ("LM Studio", icon!("lmstudio")),
    ("Nous Portal", icon!("nousresearch")),
    ("Pi", icon!("pi")),
    ("Muse Code", icon!("muse-color")),
    ("Hermes Agent", icon!("hermesagent")),
    ("Kilo Code", icon!("kilocode")),
    ("Canva", icon!("canva")),
];

pub(crate) fn bytes(provider: &str) -> Option<(&'static str, &'static [u8])> {
    let provider = crate::catalog::canonical(provider.trim());
    MARKS
        .iter()
        .copied()
        .find(|(key, _)| key.eq_ignore_ascii_case(provider))
}
