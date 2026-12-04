use std::{collections::HashMap, fs, io, path::Path, sync::atomic::Ordering};

use crate::{
    analyze::{self, DescribeEvent, Reading},
    entry::Entry,
    names::{name_of, normalized_memo, random_id},
};

use super::{Activity, DescribeRun, JobKind, Message, PendingDescribe, Store, counted};

impl Store {
    /// Files that have no memo and are not locked: what Analyze would write one for.
    pub fn undescribed_count(&self) -> usize {
        self.book
            .entries()
            .iter()
            .filter(|entry| {
                entry.is_file() && !entry.lock && normalized_memo(&entry.memo).is_empty()
            })
            .count()
    }

    /// Writes a memo for every file that has none. A memo the person wrote is never written over,
    /// and a locked file is left alone.
    pub fn describe_all(&mut self) {
        let ids: Vec<String> = self
            .book
            .entries()
            .iter()
            .filter(|entry| entry.is_file())
            .map(|entry| entry.id.clone())
            .collect();
        self.describe(&ids, false);
    }

    /// Writes a new memo for one file, whatever it had: "analyze again" is the person's own word.
    pub fn describe_again(&mut self, id: &str) {
        self.describe(&[id.to_owned()], true);
    }

    fn describe(&mut self, ids: &[String], replacing: bool) {
        if self.waiting() {
            return;
        }
        let (Some(reader), Some(analysis)) = (self.reader.clone(), &self.analysis) else {
            self.say("Describing files is not available.");
            return;
        };
        let files: Vec<Entry> = ids
            .iter()
            .filter_map(|id| self.book.entry(id))
            .filter(|entry| entry.is_file())
            .cloned()
            .collect();
        let locked = files.iter().filter(|file| file.lock).count();
        let targets: Vec<Entry> = files
            .iter()
            .filter(|file| !file.lock && (replacing || normalized_memo(&file.memo).is_empty()))
            .cloned()
            .collect();
        if targets.is_empty() {
            self.report = vec![if files.is_empty() {
                "There are no files to describe.".to_owned()
            } else if locked == files.len() {
                "The files are locked, so they are left alone. Unlock one to describe it."
                    .to_owned()
            } else {
                "Every file that is not locked has a memo already. Choose Analyze again on a file to write it a new one.".to_owned()
            }];
            self.touch();
            return;
        }
        let model = analysis.model();
        let folder = std::env::temp_dir().join(random_id("sid-describe-", 16));
        let _ = private_folder(&folder);
        let reads_images = model.reads_images;
        self.describing = DescribeRun {
            replacing,
            model: Some(model),
            folder: Some(folder.clone()),
            locked_skipped: if replacing { 0 } else { locked },
            ..DescribeRun::default()
        };
        self.report.clear();
        self.activity = Activity::Reading {
            done: 0,
            total: targets.len(),
        };
        let disk = self.disk();
        self.start(JobKind::Reading, move |outbox, cancelled| {
            let mut jobs = Vec::new();
            let mut unread = Vec::new();
            for (index, file) in targets.into_iter().enumerate() {
                if cancelled.load(Ordering::Relaxed) {
                    break;
                }
                match reader.read(
                    &disk.path(&file.path),
                    name_of(&file.path),
                    &folder,
                    reads_images,
                ) {
                    Reading::Nothing(why) => unread.push((file.path, why)),
                    reading => jobs.push(analyze::Job {
                        id: file.id,
                        path: file.path,
                        sha256: file.sha256,
                        reading,
                    }),
                }
                let _ = outbox.send(Message::Read(index + 1));
            }
            let _ = outbox.send(Message::ReadAll { jobs, unread });
        });
    }

    pub(super) fn reading_ended(
        &mut self,
        jobs: Vec<analyze::Job>,
        unread: Vec<(String, String)>,
        cancelled: bool,
    ) {
        self.job = None;
        self.activity = Activity::Idle;
        self.describing.unread = unread;
        self.touch();
        if cancelled {
            self.report = vec!["Stopped before anything was sent to the model.".to_owned()];
            return self.clean_up_describing();
        }
        let Some(model) = self.describing.model.clone().filter(|_| !jobs.is_empty()) else {
            let mut report = vec!["Nothing could be described.".to_owned()];
            report.extend(self.unread_lines());
            self.report = report;
            return self.clean_up_describing();
        };
        let (calls, tokens) = analyze::estimate(&jobs);
        if calls > analyze::ASK_ABOVE {
            self.pending_describe = Some(PendingDescribe {
                question: analyze::question(calls, tokens, &model),
                jobs,
                calls,
            });
        } else {
            self.start_describing(jobs);
        }
    }

    pub fn confirm_pending_describe(&mut self) {
        if self.is_busy() {
            return;
        }
        if let Some(waiting) = self.pending_describe.take() {
            self.start_describing(waiting.jobs);
        }
    }

    /// Drops the description that waits for a yes. Does nothing when none does.
    pub fn cancel_pending_describe(&mut self) {
        if self.pending_describe.take().is_some() {
            self.report = vec!["Not sent. Nothing was described.".to_owned()];
            self.clean_up_describing();
            self.touch();
        }
    }

    fn start_describing(&mut self, jobs: Vec<analyze::Job>) {
        let (Some(model), Some(analysis)) = (&self.describing.model, &self.analysis) else {
            return;
        };
        let client = analysis.client(model);
        self.describing.paths = jobs
            .iter()
            .map(|job| (job.id.clone(), job.path.clone()))
            .collect();
        self.describing.total = jobs.len();
        let client = match client {
            Ok(client) => client,
            Err(why) => {
                self.describing.error = Some(why);
                return self.describe_ended(false);
            }
        };
        self.activity = Activity::Describing {
            done: 0,
            total: jobs.len(),
        };
        self.start(JobKind::Describing, move |outbox, cancelled| {
            analyze::describe_all(&*client, &jobs, analyze::PARALLEL, cancelled, &|event| {
                let _ = outbox.send(Message::Describe(event));
            });
            let _ = outbox.send(Message::Ended);
        });
    }

    pub(super) fn describe_events(&mut self, events: Vec<DescribeEvent>) {
        if events.is_empty() {
            return;
        }
        let mut memos = HashMap::new();
        let run = &mut self.describing;
        for event in events {
            match event {
                DescribeEvent::Start { files, .. } => run.total = files,
                DescribeEvent::Memo { id, memo } => {
                    memos.insert(id, memo);
                    run.seen += 1;
                }
                DescribeEvent::Failed { id, error } => {
                    run.seen += 1;
                    let path = run.paths.get(&id).cloned().unwrap_or(id);
                    run.failures.push((path, error));
                }
                done @ DescribeEvent::Done { .. } => run.finished = Some(done),
                DescribeEvent::Error(message) => run.error = Some(message),
            }
        }
        if !memos.is_empty() {
            if self.describing.replacing {
                for (id, memo) in &memos {
                    self.book.replace_memo(id, memo);
                }
                self.describing.applied += memos.len();
            } else {
                self.describing.applied += self.book.fill_empty_memos(&memos);
            }
            self.changed(true);
        }
        self.activity = Activity::Describing {
            done: self.describing.seen,
            total: self.describing.total,
        };
        self.touch();
    }

    pub(super) fn describe_ended(&mut self, cancelled: bool) {
        self.job = None;
        self.activity = Activity::Idle;
        self.flush();
        let run = &self.describing;
        let mut lines = Vec::new();
        let mut notice = None;
        if let Some(message) = &run.error {
            notice = Some(message.clone());
        } else if cancelled {
            lines.push(format!(
                "Stopped. {} written before that.",
                counted(run.applied, "memo")
            ));
        } else if let Some(DescribeEvent::Done {
            count,
            failed,
            calls,
            seconds,
            cost,
            ..
        }) = &run.finished
        {
            let mut line = format!("Described {}", counted(*count, "file"));
            if *failed > 0 {
                line.push_str(&format!(", {failed} failed"));
            }
            line.push_str(&format!(
                " in {}, {} s",
                counted(*calls, "call"),
                seconds.round() as u64
            ));
            if *cost > 0.0 {
                line.push_str(&format!(", ${cost:.4}"));
            }
            lines.push(line + ".");
            if run.applied < *count {
                lines.push(format!(
                    "{} memos were not kept because the file has one now or is locked.",
                    count - run.applied
                ));
            }
        } else {
            notice = Some("The describing stopped unexpectedly.".to_owned());
        }
        lines.extend(
            run.failures
                .iter()
                .take(5)
                .map(|(path, why)| format!("{path} \u{2014} {why}")),
        );
        if run.failures.len() > 5 {
            lines.push(format!("and {} more failed", run.failures.len() - 5));
        }
        lines.extend(self.unread_lines());
        match self.describing.locked_skipped {
            0 => {}
            1 => lines.push("1 locked file was left alone.".to_owned()),
            n => lines.push(format!("{n} locked files were left alone.")),
        }
        self.report = lines;
        if let Some(notice) = notice {
            self.say(notice);
        }
        self.clean_up_describing();
        self.touch();
    }

    /// The files that could not be read, for the report.
    fn unread_lines(&self) -> Vec<String> {
        let unread = &self.describing.unread;
        let mut lines: Vec<String> = unread
            .iter()
            .take(5)
            .map(|(path, why)| format!("{path} \u{2014} {why}"))
            .collect();
        if unread.len() > 5 {
            lines.push(format!("and {} more could not be read", unread.len() - 5));
        }
        lines
    }

    pub(super) fn clean_up_describing(&mut self) {
        if let Some(folder) = &self.describing.folder {
            let _ = fs::remove_dir_all(folder);
        }
        self.describing = DescribeRun::default();
    }
}

/// A folder of the person's own: what is read of their files passes through it.
fn private_folder(path: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt as _;
        builder.mode(0o700);
    }
    builder.create(path)
}
