import Foundation

/// How reader view looks: one stylesheet, driven by three switches on the page's `html` element (`data-rd-theme`,
/// `data-rd-font`) and one variable (`--rd-size`), which `ReaderScript` sets from the person's choices.
enum ReaderStyle {
    static let css = #"""
    html.sid-reader-on { --rd-bg:#ffffff; --rd-ink:#1c1c1e; --rd-muted:#6c6c72; --rd-link:#0a5bd6; --rd-line:rgba(0,0,0,.12); --rd-quote:#f2f2f5; --rd-size:19px; }
    html.sid-reader-on[data-rd-theme=sepia] { --rd-bg:#f4ecd8; --rd-ink:#3b3128; --rd-muted:#8a7a64; --rd-link:#8a4b12; --rd-line:rgba(59,49,40,.18); --rd-quote:#ebe0c6; }
    html.sid-reader-on[data-rd-theme=dark] { --rd-bg:#141416; --rd-ink:#e7e7ea; --rd-muted:#9a9aa3; --rd-link:#8fb4ff; --rd-line:rgba(255,255,255,.14); --rd-quote:#1e1e22; }
    @media (prefers-color-scheme: dark) {
      html.sid-reader-on[data-rd-theme=auto] { --rd-bg:#141416; --rd-ink:#e7e7ea; --rd-muted:#9a9aa3; --rd-link:#8fb4ff; --rd-line:rgba(255,255,255,.14); --rd-quote:#1e1e22; }
    }
    html.sid-reader-on { background:var(--rd-bg) !important; overflow:auto !important; height:auto !important; position:static !important; }
    html.sid-reader-on > body { display:none !important; }
    #sid-reader-root { display:block; box-sizing:border-box; min-height:100vh; padding:36px 22px 190px; background:var(--rd-bg); color:var(--rd-ink);
      -webkit-text-size-adjust:none; text-size-adjust:none; font:var(--rd-size)/1.62 -apple-system, "SF Pro Text", system-ui, sans-serif;
      overflow-wrap:anywhere; -webkit-touch-callout:default; }
    html.sid-reader-on[data-rd-font=serif] #sid-reader-root { font-family:ui-serif, "New York", Georgia, "Times New Roman", serif; }
    #sid-reader-root .rd { max-width:40rem; margin:0 auto; }
    #sid-reader-root .rd-site { font:650 .68em/1 -apple-system, system-ui, sans-serif; letter-spacing:.07em; text-transform:uppercase; color:var(--rd-muted); margin:0 0 14px; }
    #sid-reader-root h1 { font-size:1.75em; line-height:1.18; margin:0 0 12px; font-weight:760; letter-spacing:-.012em; color:var(--rd-ink); }
    #sid-reader-root .rd-meta { color:var(--rd-muted); font:500 .78em/1.4 -apple-system, system-ui, sans-serif; margin:0 0 24px; }
    #sid-reader-root .rd-lead { width:100%; height:auto; border-radius:14px; margin:0 0 22px; display:block; }
    #sid-reader-root .rd-body p, #sid-reader-root .rd-body ul, #sid-reader-root .rd-body ol, #sid-reader-root .rd-body blockquote,
    #sid-reader-root .rd-body pre, #sid-reader-root .rd-body figure, #sid-reader-root .rd-body table { margin:0 0 1.1em; }
    #sid-reader-root .rd-body h2, #sid-reader-root .rd-body h3, #sid-reader-root .rd-body h4 { line-height:1.25; margin:1.6em 0 .5em; font-weight:700; color:var(--rd-ink); }
    #sid-reader-root .rd-body h2 { font-size:1.35em; }
    #sid-reader-root .rd-body h3 { font-size:1.15em; }
    #sid-reader-root .rd-body a { color:var(--rd-link); text-decoration:underline; text-decoration-thickness:.06em; text-underline-offset:.16em; }
    #sid-reader-root .rd-body img { max-width:100%; height:auto; border-radius:12px; display:block; margin:1.2em auto; }
    #sid-reader-root .rd-body figcaption { color:var(--rd-muted); font-size:.8em; text-align:center; margin-top:-.6em; }
    #sid-reader-root .rd-body blockquote { margin-left:0; padding:.2em 1em; border-left:3px solid var(--rd-line); color:var(--rd-muted); }
    #sid-reader-root .rd-body pre, #sid-reader-root .rd-body code { font:.85em ui-monospace, "SF Mono", Menlo, monospace; background:var(--rd-quote); border-radius:6px; }
    #sid-reader-root .rd-body pre { padding:12px 14px; overflow-x:auto; white-space:pre-wrap; }
    #sid-reader-root .rd-body code { padding:.1em .35em; }
    #sid-reader-root .rd-body table { width:100%; border-collapse:collapse; font-size:.9em; display:block; overflow-x:auto; }
    #sid-reader-root .rd-body td, #sid-reader-root .rd-body th { border:1px solid var(--rd-line); padding:6px 8px; }
    #sid-reader-root .rd-body hr { border:0; border-top:1px solid var(--rd-line); margin:2em 0; }
    [data-sid-reading] { background:rgba(255,214,10,.30) !important; border-radius:6px; box-shadow:0 0 0 5px rgba(255,214,10,.30) !important; }
    """#
}
