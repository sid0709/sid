import test from 'node:test';
import assert from 'node:assert/strict';
import vm from 'node:vm';
import {readFile} from 'node:fs/promises';

const source = await readFile(new URL('./next_frame.js', import.meta.url),'utf8');
for (const ticking of [true,false]) {
    test(ticking ? 'snapshot follows a live animation frame' : 'a stalled page gives a timed diagnostic snapshot', async () => {
        let count = 0;
        const next = vm.runInNewContext('('+source+')',{
            document:{visibilityState:'visible',hasFocus:()=>true}, performance, setTimeout, clearTimeout,
            requestAnimationFrame:callback=>ticking ? setTimeout(callback,1) : 0,
            cancelAnimationFrame:clearTimeout,
        });
        const result = await next(()=>({revision:++count}));
        assert.equal(count,1);
        assert.equal(result.frame.visible,true);
        assert.equal(result.frame.focused,true);
        assert.equal(result.frame.timedOut,!ticking);
        assert.equal(result.frame.rafMs === null,!ticking);
    });
}
