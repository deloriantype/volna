#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    #[cfg(target_os = "windows")]
    if std::env::var_os("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").is_none() {
        std::env::set_var(
            "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
            "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,Translate,SpareRendererForSitePerProcess,BackForwardCache,AudioServiceOutOfProcess --enable-features=MemorySaverModeAvailable --renderer-process-limit=1 --disk-cache-size=52428800 --media-cache-size=26214400 --js-flags=--max-old-space-size=512 --disable-background-networking --disable-component-update --disable-default-apps",
        );
    }
    volna_lib::run()
}
