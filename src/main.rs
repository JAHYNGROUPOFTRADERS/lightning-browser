//! LIGHTNING Browser entrypoint.
//!
//! Run with `--features gui` once `libgtk-3-dev` and `libwebkit2gtk-4.1-dev`
//! are installed to launch the full GTK3 + WebKit2GTK 4.1 desktop browser.

use anyhow::Result;

fn main() -> Result<()> {
    #[cfg(feature = "gui")]
    {
        let cfg = lightning_browser::config::Config::load_from(
            &lightning_browser::config::Config::default_path(),
        )?;
        if cfg.disable_gpu_compositing {
            // Safe Intel Sandy Bridge compatibility mode.
            std::env::set_var("WEBKIT_DISABLE_COMPOSITING_MODE", "1");
        }
        lightning_browser::app::run(cfg)?;
    }

    #[cfg(not(feature = "gui"))]
    {
        use lightning_browser::config::Config;
        use lightning_browser::performance::memory::{sample_self_tree, SystemMemory};
        use lightning_browser::privacy::allowlist::Allowlist;
        use lightning_browser::privacy::blocker::PrivacyBlocker;

        let cfg = Config::load_from(&Config::default_path())?;
        let mem = sample_self_tree();
        let sys = SystemMemory::read();
        let blocker = PrivacyBlocker::new(
            cfg.adblock_enabled,
            cfg.block_third_party_trackers,
            Allowlist::from_domains(&cfg.allowlist),
        );

        println!(
            "LIGHTNING Browser v{} (core diagnostics mode)",
            env!("CARGO_PKG_VERSION")
        );
        println!("Tagline: Less RAM. Less Noise. More Web.");
        println!(
            "Mode: {} (max {} live WebView(s))",
            cfg.operating_mode.display_name(),
            cfg.operating_mode.max_live_webviews()
        );
        println!(
            "Search: {} | Theme: {}",
            cfg.search_provider.display_name(),
            cfg.theme.display_name()
        );
        println!(
            "Privacy rules loaded: {} (enabled: {})",
            blocker.rule_count(),
            blocker.is_enabled()
        );
        println!(
            "Core process PSS: {:.2} MiB | RSS: {:.2} MiB",
            mem.main_pss_mib(),
            mem.total_rss_mib()
        );
        if let Some(s) = sys {
            println!("System RAM available: {} MiB", s.available_mib());
        }
        println!();
        println!("To build the full desktop browser GUI:");
        println!("  1. sudo apt install libgtk-3-dev libwebkit2gtk-4.1-dev");
        println!("  2. cargo run --release --features gui");
    }

    Ok(())
}
