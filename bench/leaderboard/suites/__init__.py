"""The benchmarks whose tasks are a request and whose data is open (or gated) to download.

Each is a pair of functions: `load(data)` gives the tasks and how many the whole set has, and
`judge(task, trace, folder, data, model, ask)` gives at least `{"score": 0..1}`."""

from suites import browsecomp, gaia, mind2web, odysseys, webvoyager

SUITES = {
    "odysseys": (odysseys.load, odysseys.judge),
    "odysseys2": (odysseys.load_v2, odysseys.judge_v2),
    "webvoyager": (webvoyager.load, webvoyager.judge),
    "browsecomp": (browsecomp.load, browsecomp.judge),
    "gaia": (gaia.load, gaia.judge),
    "mind2web": (mind2web.load, mind2web.judge),
}
