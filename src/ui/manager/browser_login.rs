use super::*;
use crate::browser::{Flow, Prompt, Request};

pub(super) fn show(ui: &mut Ui, flow: &mut Flow, provider: &str, native: bool) {
    let p = ui.painter().clone();
    for event in flow.prompts.try_iter() {
        match event {
            Prompt::Link(link) if flow.link.is_none() => {
                // Native loopback flows already launch the Windows browser.
                flow.failed = (!native || flow.manual) && !profile_settings::setup_guide(&link);
                flow.link = Some(link);
            }
            Prompt::Device(code) => flow.device = Some(code),
            Prompt::Compare(code) => {
                flow.device = Some(code);
                flow.compare = true;
            }
            _ => {}
        }
    }
    text(&p, 148., 230., "Finish signing in", 23., WHITE);
    p.rect_filled(area(148., 273., 688., 182.), 18, SURFACE);
    let codex = provider == "Codex";
    let msg = if flow.failed {
        "Could not open the browser. Try again."
    } else if flow.submitted {
        "Waiting for the provider to confirm your account…"
    } else if flow.compare {
        "Check that both codes match before approving in your browser."
    } else if flow.device.is_some() {
        "Enter this code in your browser."
    } else if flow.link.is_none() {
        "Opening your browser…"
    } else if flow.manual && provider == "Antigravity" {
        "Paste the authorization code or the full callback URL from Google."
    } else if flow.manual && provider == "Claude" {
        "Paste the code shown by Claude after you approve access."
    } else {
        "Approve access in your browser. Orbit will check your account."
    };
    fit(
        &p,
        171.,
        312.,
        641.,
        msg,
        15.,
        if flow.failed { RED } else { WHITE },
    );
    if let Some(code) = &flow.device {
        text(&p, 171., 393., code, 28., MINT);
    } else if !codex && flow.manual && flow.link.is_some() && !flow.submitted {
        input(
            ui,
            area(171., 368., 472., 46.),
            "Authorization code",
            &mut flow.code,
            "Authorization code",
        );
        let ready = !flow.code.trim().is_empty() && !flow.code.trim().contains(char::is_control);
        if (button(
            ui,
            area(655., 368., 155., 46.),
            "Continue",
            if ready { MINT } else { FIELD },
            if ready { BG } else { GRAY },
        ) || ui.input(|i| i.key_pressed(Key::Enter)))
            && ready
        {
            let code = std::mem::take(&mut flow.code);
            flow.submitted = flow
                .requests
                .send(Request::Code(code.trim().to_owned()))
                .is_ok();
        }
    } else if provider == "Claude" && flow.link.is_some() && !flow.submitted {
        if button(
            ui,
            area(171., 368., 190., 44.),
            "I have a code",
            FIELD,
            MINT,
        ) {
            flow.manual = true;
        }
    } else {
        fit(
            &p,
            171.,
            392.,
            635.,
            "Return to Orbit to review the account before linking.",
            14.,
            GRAY,
        );
    }
    if let Some(link) = &flow.link
        && button(ui, area(148., 496., 196., 44.), "Open browser", FIELD, MINT)
    {
        flow.failed = !profile_settings::setup_guide(link);
    }
    if let Some(link) = &flow.link
        && button(ui, area(356., 496., 158., 44.), "Copy link", FIELD, WHITE)
    {
        ui.ctx().copy_text(link.clone());
    }
    if button(
        ui,
        area(650., 496., 186., 44.),
        "Cancel sign-in",
        FIELD,
        WHITE,
    ) || ui.input(|i| i.key_pressed(Key::Escape))
    {
        let _ = flow.requests.send(Request::Cancel);
    }
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(160));
}
