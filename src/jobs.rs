use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Instant;

pub(crate) type JobId = usize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum JobStatus {
    Running,
    Exited(i32),
    Failed,
    Killed,
}

pub(crate) struct Job {
    pub(crate) id: JobId,
    pub(crate) command: String,
    pub(crate) status: JobStatus,
    pub(crate) output: Vec<String>,
    pub(crate) started_at: Instant,
    pub(crate) finished_at: Option<Instant>,
    pub(crate) output_buffer_title: Option<String>,
    child: Option<Child>,
    rx: Option<Receiver<String>>,
}

impl Job {
    pub(crate) fn is_running(&self) -> bool {
        self.status == JobStatus::Running
    }

    pub(crate) fn elapsed_secs(&self) -> u64 {
        let end = self.finished_at.unwrap_or_else(Instant::now);
        end.duration_since(self.started_at).as_secs()
    }

    pub(crate) fn status_label(&self) -> String {
        match self.status {
            JobStatus::Running => "running".to_owned(),
            JobStatus::Exited(0) => "done (0)".to_owned(),
            JobStatus::Exited(code) => format!("exit ({code})"),
            JobStatus::Failed => "failed".to_owned(),
            JobStatus::Killed => "killed".to_owned(),
        }
    }

    pub(crate) fn kill(&mut self) -> bool {
        if let Some(child) = self.child.as_mut() {
            let _ = child.kill();
            let _ = child.wait();
            self.child = None;
            self.rx = None;
            self.status = JobStatus::Killed;
            self.finished_at = Some(Instant::now());
            self.output.push("[process terminated]".to_owned());
            true
        } else {
            false
        }
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        if let Some(child) = self.child.as_mut() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[derive(Default)]
pub(crate) struct JobManager {
    pub(crate) jobs: Vec<Job>,
    next_id: JobId,
    pub(crate) tick: usize,
}

impl JobManager {
    pub(crate) fn new() -> Self {
        Self {
            jobs: Vec::new(),
            next_id: 1,
            tick: 0,
        }
    }

    pub(crate) fn spawn(&mut self, command: &str, open_buffer_title: Option<String>) -> JobId {
        let id = self.next_id;
        self.next_id += 1;

        let (tx, rx) = mpsc::channel();
        let spawned = Command::new("sh")
            .args(["-c", command])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn();

        match spawned {
            Ok(mut child) => {
                if let Some(stdout) = child.stdout.take() {
                    let tx_out = tx.clone();
                    thread::spawn(move || {
                        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                            if tx_out.send(line).is_err() {
                                break;
                            }
                        }
                    });
                }
                if let Some(stderr) = child.stderr.take() {
                    let tx_err = tx.clone();
                    thread::spawn(move || {
                        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                            if tx_err.send(line).is_err() {
                                break;
                            }
                        }
                    });
                }
                let job = Job {
                    id,
                    command: command.to_owned(),
                    status: JobStatus::Running,
                    output: vec![format!("$ {command}")],
                    started_at: Instant::now(),
                    finished_at: None,
                    output_buffer_title: open_buffer_title,
                    child: Some(child),
                    rx: Some(rx),
                };
                self.jobs.push(job);
            }
            Err(error) => {
                let _ = tx;
                let job = Job {
                    id,
                    command: command.to_owned(),
                    status: JobStatus::Failed,
                    output: vec![format!("$ {command}"), format!("Failed to start: {error}")],
                    started_at: Instant::now(),
                    finished_at: Some(Instant::now()),
                    output_buffer_title: open_buffer_title,
                    child: None,
                    rx: None,
                };
                self.jobs.push(job);
            }
        }
        id
    }

    pub(crate) fn running_count(&self) -> usize {
        self.jobs.iter().filter(|j| j.is_running()).count()
    }

    pub(crate) fn get(&self, id: JobId) -> Option<&Job> {
        self.jobs.iter().find(|j| j.id == id)
    }

    pub(crate) fn get_mut(&mut self, id: JobId) -> Option<&mut Job> {
        self.jobs.iter_mut().find(|j| j.id == id)
    }

    pub(crate) fn clear_finished(&mut self) {
        self.jobs.retain(|j| j.is_running());
    }

    /// Polls all running jobs for new output and completion.
    /// Returns `(updated_job_ids, newly_finished_messages)`.
    pub(crate) fn poll(&mut self) -> (Vec<JobId>, Vec<String>) {
        if self.running_count() > 0 {
            self.tick = self.tick.wrapping_add(1);
        }
        let mut updated = Vec::new();
        let mut notices = Vec::new();

        for job in &mut self.jobs {
            if !job.is_running() {
                continue;
            }
            let mut got_output = false;
            if let Some(rx) = &job.rx {
                while let Ok(line) = rx.try_recv() {
                    job.output.push(line);
                    if job.output.len() > 2000 {
                        job.output.remove(0);
                    }
                    got_output = true;
                }
            }

            if let Some(child) = job.child.as_mut() {
                match child.try_wait() {
                    Ok(Some(status)) => {
                        // Drain any remaining buffered lines from stdout/stderr threads.
                        if let Some(rx) = &job.rx {
                            while let Ok(line) = rx.try_recv() {
                                job.output.push(line);
                            }
                        }
                        let code = status.code();
                        job.status = code.map_or(JobStatus::Failed, JobStatus::Exited);
                        job.finished_at = Some(Instant::now());
                        job.child = None;
                        job.rx = None;
                        let summary = match job.status {
                            JobStatus::Exited(0) => {
                                format!("✓ Job #{} finished: {}", job.id, job.command)
                            }
                            JobStatus::Exited(c) => {
                                format!("✗ Job #{} exited ({c}): {}", job.id, job.command)
                            }
                            _ => format!("✗ Job #{} failed: {}", job.id, job.command),
                        };
                        notices.push(summary);
                        got_output = true;
                    }
                    Ok(None) => {}
                    Err(_) => {
                        job.status = JobStatus::Failed;
                        job.finished_at = Some(Instant::now());
                        job.child = None;
                        job.rx = None;
                        got_output = true;
                    }
                }
            }

            if got_output {
                updated.push(job.id);
            }
        }
        (updated, notices)
    }

    pub(crate) fn statusline_badge(&self) -> Option<(String, bool)> {
        let running: Vec<&Job> = self.jobs.iter().filter(|j| j.is_running()).collect();
        if running.is_empty() {
            return None;
        }
        const SPINNER: &[&str] = &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
        let glyph = SPINNER[self.tick % SPINNER.len()];
        let label = if running.len() == 1 {
            let cmd: String = running[0].command.chars().take(18).collect();
            format!("{glyph} {cmd}")
        } else {
            format!("{glyph} {} bg", running.len())
        };
        Some((label, true))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn runs_shell_command_and_collects_output() {
        let mut mgr = JobManager::new();
        let id = mgr.spawn("echo hello_dvim", None);
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            let _ = mgr.poll();
            if !mgr.get(id).unwrap().is_running() {
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        let job = mgr.get(id).unwrap();
        assert_eq!(job.status, JobStatus::Exited(0));
        assert!(job.output.iter().any(|l| l.contains("hello_dvim")));
        assert_eq!(mgr.running_count(), 0);
    }

    #[test]
    fn background_server_shows_in_statusline_and_can_be_killed() {
        let mut mgr = JobManager::new();
        let id = mgr.spawn("sleep 30", None);
        assert_eq!(mgr.running_count(), 1);
        let (badge, running) = mgr.statusline_badge().unwrap();
        assert!(running);
        assert!(badge.contains("sleep 30"));
        assert!(mgr.get_mut(id).unwrap().kill());
        assert_eq!(mgr.running_count(), 0);
        assert!(mgr.statusline_badge().is_none());
    }
}
