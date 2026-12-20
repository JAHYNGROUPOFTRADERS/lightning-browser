//! Brave-inspired Speedreader mode: lightweight JavaScript snippet that strips
//! distracting chrome/sidebars/overlays and applies calm readable typography.

/// Generates a minimal, zero-dependency JavaScript toggle for Reader Mode.
pub fn speedreader_toggle_script(dark: bool) -> String {
    let (bg, fg, border) = if dark {
        ("#181a1f", "#e6edf3", "#30363d")
    } else {
        ("#fafaf8", "#1f2328", "#d0d7de")
    };
    format!(
        r#"(function() {{
  const id = 'lightning-speedreader-style';
  const existing = document.getElementById(id);
  if (existing) {{
    existing.remove();
    return;
  }}
  const s = document.createElement('style');
  s.id = id;
  s.textContent = `
    html, body {{
      background: {bg} !important;
      color: {fg} !important;
      font-family: Georgia, serif !important;
      font-size: 18px !important;
      line-height: 1.65 !important;
      max-width: 72ch !important;
      margin: 0 auto !important;
      padding: 20px 18px !important;
    }}
    aside, nav, footer, [role="banner"], [role="complementary"],
    .ad, .ads, .advert, .advertisement, .cookie-banner, .popup, .newsletter {{
      display: none !important;
    }}
    img, video, pre, code {{
      max-width: 100% !important;
      height: auto !important;
      border-color: {border} !important;
    }}
    a {{ color: #4da3ff !important; }}
  `;
  document.head.appendChild(s);
}})();"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_light_and_dark_speedreader_scripts() {
        let light = speedreader_toggle_script(false);
        let dark = speedreader_toggle_script(true);
        assert!(light.contains("#fafaf8"));
        assert!(dark.contains("#181a1f"));
        assert!(dark.contains("lightning-speedreader-style"));
    }
}
