//! Lightweight in-page media / music control JavaScript helpers.
//! Works on YouTube, YouTube Music, SoundCloud, podcasts, and any HTML5
//! `<video>` or `<audio>` element with zero extra background processes.

/// Toggles Play / Pause on the primary active media element.
pub fn toggle_play_pause_js() -> &'static str {
    r#"(function() {
  const m = document.querySelector('video, audio');
  if (!m) return;
  if (m.paused) { m.play(); } else { m.pause(); }
})();"#
}

/// Toggles Mute / Unmute on all media elements in the page.
pub fn toggle_mute_js() -> &'static str {
    r#"(function() {
  const els = document.querySelectorAll('video, audio');
  if (!els.length) return;
  const next = !els[0].muted;
  els.forEach(e => { e.muted = next; });
})();"#
}

/// Seeks backward or forward by `seconds` (negative = rewind).
pub fn seek_relative_js(seconds: i32) -> String {
    format!(
        r#"(function() {{
  const m = document.querySelector('video, audio');
  if (!m) return;
  m.currentTime = Math.max(0, (m.currentTime || 0) + ({seconds}));
}})();"#
    )
}

/// Adjusts playback speed (`0.5` .. `3.0`).
pub fn set_speed_js(rate: f64) -> String {
    let clamped = rate.clamp(0.5, 3.0);
    format!(
        r#"(function() {{
  document.querySelectorAll('video, audio').forEach(e => {{ e.playbackRate = {clamped}; }});
}})();"#
    )
}

/// Triggers Picture-in-Picture if supported by the current page's video element.
pub fn toggle_pip_js() -> &'static str {
    r#"(function() {
  const v = document.querySelector('video');
  if (!v || !document.pictureInPictureEnabled) return;
  if (document.pictureInPictureElement) { document.exitPictureInPicture(); }
  else { v.requestPictureInPicture().catch(() => {}); }
})();"#
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_valid_media_control_scripts() {
        assert!(toggle_play_pause_js().contains("m.paused"));
        assert!(toggle_mute_js().contains("e.muted"));
        assert!(seek_relative_js(-10).contains("-10"));
        assert!(set_speed_js(9.0).contains("3;"));
        assert!(toggle_pip_js().contains("requestPictureInPicture"));
    }
}
