use super::{controls::*, esc};

pub(super) fn trigger(key: &str, title: &str, value: &str, fallback: &str) -> String {
    format!(
        r#"<button class="model-choice" type="button" data-model-key="{key}" data-model-title="{title}" data-model-value="{value}" data-model-default="{fallback}"><span>{label}</span>{}</button>"#,
        icon("chevron-down", 13),
        key = esc(key),
        title = esc(title),
        value = esc(value),
        fallback = esc(fallback),
        label = esc(if value.is_empty() { fallback } else { value }),
    )
}

pub(super) fn dialog(data: &[crate::model_catalog::Model]) -> String {
    let catalog = serde_json::to_string(data)
        .unwrap_or_else(|_| "[]".into())
        .replace('<', "\\u003c");
    let refresh = action("agent-model-catalog", "agent");
    format!(
        r#"<script type="application/json" id="model-catalog">{catalog}</script>
<dialog class="sheet model-picker" id="model-picker" aria-labelledby="model-picker-title">
<h2 id="model-picker-title">Choose a model</h2>
<div class="model-search"><input class="field" id="model-query" placeholder="Search models or enter an ID" autocomplete="off" aria-label="Search models" autofocus>
<form method="post" action="{refresh}" target="model-refresh-result" id="model-refresh"><!--sid-form-token--><button class="button">Refresh</button></form></div>
<iframe title="Model catalog refresh" name="model-refresh-result" hidden></iframe>
<div class="model-tools"><label><input type="checkbox" id="model-images"> Reads images</label><span id="model-count" class="detail" aria-live="polite"></span></div>
<p id="model-status" role="status" hidden></p>
<div class="model-options" id="model-options"></div>
<div id="model-info" class="model-info" hidden></div>
<form method="post" id="model-save" class="sheet-actions"><!--sid-form-token--><input type="hidden" name="value">
<button class="button" type="button" data-close-sheet>Cancel</button><button class="button primary" id="model-keep">Done</button></form>
</dialog>"#,
    )
}
