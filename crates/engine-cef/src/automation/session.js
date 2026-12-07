// One API call made from inside a page of the site it goes to, so the browser sends the profile's
// own session with it, as it does for the site's own scripts. The cookies never reach Sid: this
// script only reads the site's non-secret `notion_user_id` cookie, to name the active account in a
// header the site itself sends the same way, and it answers with the response's status and text.
// The call is built and checked by `session.rs`; nothing here chooses an address.
async (spec) => {
    // The document may still be the blank page before the site's own page has loaded.
    if (location.origin !== spec.origin) {
        return {wrongOrigin: location.origin};
    }
    const controller = new AbortController();
    const timer = setTimeout(() => controller.abort(), spec.timeoutMs);
    // A page whose content security policy forbids the request says which rule did, so that the failure
    // can be told as that and not as a dropped connection.
    let blocked = null;
    const watch = (event) => {
        blocked = event.violatedDirective;
    };
    document.addEventListener('securitypolicyviolation', watch);
    try {
        const headers = {'content-type': 'application/json'};
        const user = document.cookie.match(/(?:^|;\s*)notion_user_id=([^;]+)/);
        if (user) {
            headers['x-notion-active-user-header'] = decodeURIComponent(user[1]);
        }
        const response = await fetch(spec.path, {
            method: 'POST',
            credentials: 'same-origin',
            cache: 'no-store',
            headers,
            body: spec.body,
            signal: controller.signal,
        });
        const text = await response.text();
        return {
            status: response.status,
            ok: response.ok,
            text: text.slice(0, spec.limit),
            cut: text.length > spec.limit,
        };
    } catch (error) {
        // The violation is reported as a task of its own, after the request has failed.
        await new Promise((done) => setTimeout(done, 0));
        return {failed: String((error && error.message) || error), blocked};
    } finally {
        clearTimeout(timer);
        document.removeEventListener('securitypolicyviolation', watch);
    }
}
