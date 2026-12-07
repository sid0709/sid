import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {test} from 'node:test';
import {runInNewContext} from 'node:vm';

const script = readFileSync(new URL('./session.js', import.meta.url), 'utf8');

const spec = {
    origin: 'https://app.notion.com',
    path: '/api/v3/getSpaces',
    body: '{}',
    timeoutMs: 1000,
    limit: 1000,
};

// A document as the script uses it: its cookie string and the events it hears.
function page(cookie, listeners = {}) {
    return {
        cookie,
        addEventListener: (name, listener) => {
            listeners[name] = listener;
        },
        removeEventListener: (name) => {
            delete listeners[name];
        },
        listeners,
    };
}

async function run(sandbox, call = spec) {
    // The Rust side builds `(<script>)(<spec>)`; this is the same expression.
    const answer = await runInNewContext(`(${script})(${JSON.stringify(call)})`, {
        AbortController,
        setTimeout,
        clearTimeout,
        decodeURIComponent,
        String,
        ...sandbox,
    });
    // The answer is made in the script's own realm: compare it as data.
    return JSON.parse(JSON.stringify(answer));
}

test('a page that is not of the site yet is told apart and nothing is fetched', async () => {
    let fetched = false;
    const answer = await run({
        location: {origin: 'about:blank'},
        document: page(''),
        fetch: () => {
            fetched = true;
        },
    });
    assert.deepEqual(answer, {wrongOrigin: 'about:blank'});
    assert.equal(fetched, false);
});

test('the call goes to the sites own path with its session, naming the active account', async () => {
    let seen;
    const answer = await run({
        location: {origin: spec.origin},
        document: page('a=1; notion_user_id=user%2D1; token_v2=secret'),
        fetch: async (path, init) => {
            seen = {path, init};
            return {status: 200, ok: true, text: async () => '{"ok":true}'};
        },
    });
    assert.equal(seen.path, '/api/v3/getSpaces');
    assert.equal(seen.init.method, 'POST');
    assert.equal(seen.init.credentials, 'same-origin');
    assert.equal(seen.init.body, '{}');
    assert.equal(seen.init.headers['x-notion-active-user-header'], 'user-1');
    // Nothing of the cookies comes back, only the status and the text.
    assert.deepEqual(answer, {status: 200, ok: true, text: '{"ok":true}', cut: false});
    assert.ok(!JSON.stringify(answer).includes('secret'));
});

test('a long answer is cut at the limit and says so', async () => {
    const answer = await run({
        location: {origin: spec.origin},
        document: page(''),
        fetch: async () => ({status: 200, ok: true, text: async () => 'x'.repeat(25)}),
    }, {...spec, limit: 10});
    assert.equal(answer.text.length, 10);
    assert.equal(answer.cut, true);
});

test('a failed request is an answer, not an exception', async () => {
    const answer = await run({
        location: {origin: spec.origin},
        document: page(''),
        fetch: async () => {
            throw new Error('network down');
        },
    });
    assert.deepEqual(answer, {failed: 'network down', blocked: null});
});

test('a signed-out answer keeps its status so the caller can say so', async () => {
    const answer = await run({
        location: {origin: spec.origin},
        document: page(''),
        fetch: async () => ({status: 401, ok: false, text: async () => '{"name":"UnauthorizedError"}'}),
    });
    assert.equal(answer.status, 401);
    assert.equal(answer.ok, false);
});

test('a request the pages content security policy forbids is told as that, and the listener is gone', async () => {
    const document = page('');
    const answer = await run({
        location: {origin: spec.origin},
        document,
        fetch: async () => {
            // The browser reports the violation as a task of its own, after the rejection.
            setTimeout(() => document.listeners.securitypolicyviolation({violatedDirective: 'connect-src'}), 0);
            throw new TypeError('Failed to fetch');
        },
    });
    assert.deepEqual(answer, {failed: 'Failed to fetch', blocked: 'connect-src'});
    assert.deepEqual(Object.keys(document.listeners), [], 'nothing is left listening on the page');
});
