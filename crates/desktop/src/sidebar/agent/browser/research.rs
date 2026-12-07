use sid_harness::observe::ReadPage;
use time::format_description::well_known::Rfc3339;

use super::*;

const READ_TIMEOUT: Duration = Duration::from_secs(12);

impl TabBrowser {
    pub(super) fn read_pages(&mut self, urls: &[String]) -> Result<String, String> {
        if !self.tabs {
            return Err("Background reading is unavailable in this run.".into());
        }
        let addresses = urls
            .iter()
            .map(|url| {
                web_address(url)
                    .filter(|address| address != NEW_TAB)
                    .ok_or_else(|| {
                        "Background reading requires HTTP or HTTPS addresses.".to_owned()
                    })
            })
            .collect::<Result<Vec<_>, _>>()?;
        self.call(|reply| Event::OpenResearch(addresses.clone(), reply))?;
        let pages = thread::scope(|scope| {
            let browser = &*self;
            let reads: Vec<_> = addresses
                .iter()
                .enumerate()
                .map(|(index, address)| scope.spawn(move || browser.read_page(index, address)))
                .collect();
            reads
                .into_iter()
                .zip(&addresses)
                .map(|(read, address)| {
                    read.join().unwrap_or_else(|_| ReadPage {
                        asked: address.clone(),
                        note: "The browser could not read this page.".into(),
                        ..Default::default()
                    })
                })
                .collect::<Vec<_>>()
        });
        self.event(Event::CloseResearch);
        self.check()?;
        let count = pages.iter().filter(|page| page.was_read()).count();
        self.pages_read.extend(pages);
        if count == 0 {
            Err("None of the requested pages could be read in the background.".into())
        } else {
            Ok(format!(
                "Read {count} of {} pages. The current tab stayed open.",
                urls.len()
            ))
        }
    }

    fn read_page(&self, index: usize, address: &str) -> ReadPage {
        let started = Instant::now();
        let page = |request| self.call(|reply| Event::ResearchPage(index, request, reply));
        let inspect = || -> Result<ReadPage, String> {
            let frame = page(PageRequest::Frame)?;
            let id = frame
                .pointer("/frameTree/frame/id")
                .and_then(Value::as_str)
                .ok_or("The document has no main frame yet.")?;
            let world = page(PageRequest::World(id.to_owned()))?["executionContextId"]
                .as_i64()
                .ok_or("The document is not ready to read.")?;
            let value = page(PageRequest::Snapshot(world))?;
            let snapshot: Observation = serde_json::from_value(value["result"]["value"].clone())
                .map_err(|_| "The document is not ready to read.")?;
            if web_address(&snapshot.url).is_none()
                || snapshot.load.as_ref().is_some_and(|load| !load.drawn)
                || snapshot
                    .page
                    .as_ref()
                    .is_none_or(|page| page.nodes.is_empty())
            {
                return Err("The page did not show readable content.".into());
            }
            let measured = page(PageRequest::Measure(world))?;
            if measured
                .pointer("/result/value/url")
                .and_then(Value::as_str)
                != Some(&snapshot.url)
            {
                return Err("The address changed while the page was being read.".into());
            }
            Ok(ReadPage {
                asked: address.to_owned(),
                url: snapshot.url,
                title: snapshot.title,
                page: snapshot.page,
                note: time::OffsetDateTime::now_utc()
                    .format(&Rfc3339)
                    .map_or_else(|_| String::new(), |now| format!("Observed at {now}.")),
                ..Default::default()
            })
        };
        loop {
            match inspect() {
                Ok(page) => return page,
                Err(error)
                    if started.elapsed() >= READ_TIMEOUT
                        || self.wait(Duration::from_millis(220)).is_err() =>
                {
                    return ReadPage {
                        asked: address.to_owned(),
                        note: error,
                        ..Default::default()
                    };
                }
                Err(_) => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn background_reads_start_together_and_keep_the_active_document() {
        let (send, events) = mpsc::channel();
        let worker = thread::spawn(move || {
            let mut browser =
                TabBrowser::new(send, Arc::new(AtomicBool::new(false))).with_tabs(true);
            browser.observation =
                Some(("https://writer.example/draft".into(), Viewport::default()));
            let result = browser.read_pages(&[
                "https://first.example/".into(),
                "https://second.example/".into(),
            ]);
            (result, browser.pages_read, browser.observation)
        });
        let wait = || events.recv_timeout(Duration::from_secs(3)).unwrap();
        let Event::OpenResearch(urls, opened) = wait() else {
            panic!("the browser must open the batch first")
        };
        assert_eq!(urls.len(), 2);
        opened.send(Ok(json!({}))).unwrap();

        let mut pending = Vec::new();
        for _ in 0..2 {
            let Event::ResearchPage(index, PageRequest::Frame, reply) = wait() else {
                panic!("both reads must start before either finishes")
            };
            pending.push((index, reply));
        }
        assert_ne!(pending[0].0, pending[1].0);
        for (_, reply) in pending {
            reply
                .send(Ok(json!({"frameTree":{"frame":{"id":"main"}}})))
                .unwrap();
        }
        loop {
            match wait() {
                Event::ResearchPage(index, request, reply) => {
                    let url = &urls[index];
                    let response = match request {
                        PageRequest::World(_) => json!({"executionContextId":1}),
                        PageRequest::Snapshot(_) => json!({"result":{"value":{
                            "screenshot":"","url":url,"title":url,"load":{"drawn":true},
                            "viewport":Viewport::default(),
                            "page":{"nodes":[{"id":1,"role":"heading","name":url,"depth":0,"x":0,"y":0,"w":10,"h":10}]}
                        }}}),
                        PageRequest::Measure(_) => json!({"result":{"value":{"url":url}}}),
                        _ => panic!("research must only issue document reads"),
                    };
                    reply.send(Ok(response)).unwrap();
                }
                Event::CloseResearch => break,
                _ => panic!("research must not switch the active tab"),
            }
        }
        let (result, pages, active) = worker.join().unwrap();
        assert!(result.unwrap().contains("Read 2 of 2"));
        assert_eq!(
            pages.iter().map(|page| &page.url).collect::<Vec<_>>(),
            urls.iter().collect::<Vec<_>>()
        );
        assert_eq!(active.unwrap().0, "https://writer.example/draft");
    }
}
